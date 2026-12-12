//! A first-run container bound to a Docker-assigned loopback port.

use std::collections::HashMap;

use bollard::Docker;
use bollard::errors::Error::DockerResponseServerError;
use bollard::models::{ContainerCreateBody, ContainerInspectResponse, HostConfig, PortBinding};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, CreateImageOptionsBuilder, InspectContainerOptions,
    StartContainerOptions,
};
use futures_util::TryStreamExt as _;

use crate::client::EventSink;
use crate::{DockerError, Event};

const NAME: &str = "rustydocker-example";
const IMAGE: &str = "docker.io/docker/welcome-to-docker:latest";
const WEB_PORT: &str = "80/tcp";
pub(crate) const LABEL: &str = "io.rustydocker.example";

pub(crate) async fn run(docker: &Docker, sink: &EventSink) -> Result<String, DockerError> {
    let progress = |message| sink.send(Event::ExampleProgress(message));
    progress("Checking for the example container…");
    let id = match find(docker).await? {
        Some(container) => owned_id(container)?,
        None => {
            match docker.inspect_image(IMAGE).await {
                Ok(_) => {}
                Err(DockerResponseServerError {
                    status_code: 404, ..
                }) => {
                    progress("Downloading the example image…");
                    let options = CreateImageOptionsBuilder::new().from_image(IMAGE).build();
                    docker
                        .create_image(Some(options), None, None)
                        .try_for_each(|_| async { Ok(()) })
                        .await
                        .map_err(DockerError::api)?;
                }
                Err(error) => return Err(DockerError::api(error)),
            }
            progress("Creating the example container…");
            let options = CreateContainerOptionsBuilder::new().name(NAME).build();
            let body = ContainerCreateBody {
                image: Some(IMAGE.into()),
                labels: Some(HashMap::from([(LABEL.into(), "true".into())])),
                exposed_ports: Some(vec![WEB_PORT.into()]),
                host_config: Some(HostConfig {
                    port_bindings: Some(HashMap::from([(
                        WEB_PORT.into(),
                        Some(vec![PortBinding {
                            host_ip: Some("127.0.0.1".into()),
                            host_port: Some("0".into()),
                        }]),
                    )])),
                    ..Default::default()
                }),
                ..Default::default()
            };
            match docker.create_container(Some(options), body).await {
                Ok(created) => created.id,
                Err(DockerResponseServerError {
                    status_code: 409, ..
                }) => {
                    let existing = find(docker).await?.ok_or_else(|| {
                        DockerError::Other("The example container name changed. Try again.".into())
                    })?;
                    owned_id(existing)?
                }
                Err(error) => return Err(DockerError::api(error)),
            }
        }
    };
    progress("Starting the example container…");
    match docker
        .start_container(&id, None::<StartContainerOptions>)
        .await
    {
        Ok(())
        | Err(DockerResponseServerError {
            status_code: 304, ..
        }) => Ok(id),
        Err(error) => Err(DockerError::api(error)),
    }
}

async fn find(docker: &Docker) -> Result<Option<ContainerInspectResponse>, DockerError> {
    match docker
        .inspect_container(NAME, None::<InspectContainerOptions>)
        .await
    {
        Ok(container) => Ok(Some(container)),
        Err(DockerResponseServerError {
            status_code: 404, ..
        }) => Ok(None),
        Err(error) => Err(DockerError::api(error)),
    }
}

fn owned_id(container: ContainerInspectResponse) -> Result<String, DockerError> {
    let owned = container
        .config
        .and_then(|config| config.labels)
        .is_some_and(|labels| labels.get(LABEL).is_some_and(|value| value == "true"));
    if !owned {
        return Err(DockerError::Other(format!(
            "The name {NAME} is already used by another container."
        )));
    }
    container
        .id
        .ok_or_else(|| DockerError::Other("Docker did not return the example container ID.".into()))
}
