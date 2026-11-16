//! Container listing and lifecycle actions.
//!
//! OWNER: worker W1. Phase 0 implements [`list`]; the action bodies are stubs
//! with frozen signatures that `client.rs` dispatches to.

use bollard::Docker;
use bollard::query_parameters::ListContainersOptionsBuilder;

use crate::command::ContainerAction;
use crate::error::DockerError;
use crate::types::{ContainerState, ContainerSummary, PortBinding};

pub(crate) async fn list(docker: &Docker) -> Result<Vec<ContainerSummary>, DockerError> {
    let options = ListContainersOptionsBuilder::new().all(true).build();
    let items = docker
        .list_containers(Some(options))
        .await
        .map_err(DockerError::api)?;
    Ok(items.into_iter().map(map_summary).collect())
}

pub(crate) async fn action(
    _docker: &Docker,
    _id: &str,
    _action: ContainerAction,
) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("container actions (W1)"))
}

pub(crate) async fn inspect(_docker: &Docker, _id: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("container inspect (W1)"))
}

pub(crate) async fn prune(_docker: &Docker) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("container prune (W1)"))
}

fn map_summary(item: bollard::models::ContainerSummary) -> ContainerSummary {
    let labels = item.labels.unwrap_or_default();
    let compose_project = labels
        .get("com.docker.compose.project")
        .cloned()
        .filter(|s| !s.is_empty());
    let compose_service = labels
        .get("com.docker.compose.service")
        .cloned()
        .filter(|s| !s.is_empty());

    let name = item
        .names
        .unwrap_or_default()
        .first()
        .map(|name| name.trim_start_matches('/').to_owned())
        .unwrap_or_default();

    let state = item
        .state
        .map(|state| ContainerState::from_api(&format!("{state:?}")))
        .unwrap_or(ContainerState::Unknown);

    let ports = item
        .ports
        .unwrap_or_default()
        .into_iter()
        .map(|port| PortBinding {
            host_ip: port.ip.filter(|ip| !ip.is_empty()),
            host_port: port.public_port,
            container_port: port.private_port,
            protocol: port
                .typ
                .map(|typ| format!("{typ:?}").to_ascii_lowercase())
                .unwrap_or_else(|| "tcp".to_owned()),
        })
        .collect();

    ContainerSummary {
        id: item.id.unwrap_or_default(),
        name,
        image: item.image.unwrap_or_default(),
        state,
        status: item.status.unwrap_or_default(),
        created: item.created.unwrap_or_default(),
        ports,
        labels: labels.into_iter().collect(),
        compose_project,
        compose_service,
    }
}
