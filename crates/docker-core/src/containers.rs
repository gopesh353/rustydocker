//! Container listing and lifecycle actions.
//!
//! OWNER: worker W1. Phase 0 implements [`list`]; the action bodies are stubs
//! with frozen signatures that `client.rs` dispatches to.

use bollard::Docker;
use bollard::query_parameters::{
    KillContainerOptions, ListContainersOptionsBuilder, PruneContainersOptionsBuilder,
    RemoveContainerOptions, RestartContainerOptions, StartContainerOptions, StopContainerOptions,
};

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
    docker: &Docker,
    id: &str,
    action: ContainerAction,
) -> Result<String, DockerError> {
    let api = |err| DockerError::api(err);
    match action {
        ContainerAction::Start => docker
            .start_container(id, None::<StartContainerOptions>)
            .await
            .map_err(api)?,
        ContainerAction::Stop => docker
            .stop_container(id, None::<StopContainerOptions>)
            .await
            .map_err(api)?,
        ContainerAction::Restart => docker
            .restart_container(id, None::<RestartContainerOptions>)
            .await
            .map_err(api)?,
        ContainerAction::Pause => docker.pause_container(id).await.map_err(api)?,
        ContainerAction::Unpause => docker.unpause_container(id).await.map_err(api)?,
        ContainerAction::Kill => docker
            .kill_container(id, None::<KillContainerOptions>)
            .await
            .map_err(api)?,
        ContainerAction::Remove => docker
            .remove_container(
                id,
                Some(RemoveContainerOptions {
                    force: false,
                    ..Default::default()
                }),
            )
            .await
            .map_err(api)?,
    }
    Ok(format!("{} {}", action.verb(), short_id(id)))
}

pub(crate) async fn inspect(docker: &Docker, id: &str) -> Result<String, DockerError> {
    let detail = docker
        .inspect_container(id, None)
        .await
        .map_err(DockerError::api)?;
    serde_json::to_string_pretty(&detail)
        .map_err(|err| DockerError::Other(format!("cannot render JSON: {err}")))
}

pub(crate) async fn prune(docker: &Docker) -> Result<String, DockerError> {
    let response = docker
        .prune_containers(Some(PruneContainersOptionsBuilder::new().build()))
        .await
        .map_err(DockerError::api)?;
    let removed = response.containers_deleted.unwrap_or_default().len();
    let reclaimed = response.space_reclaimed.unwrap_or(0).max(0);
    Ok(match (removed, reclaimed) {
        (0, _) => "no stopped containers to prune".to_owned(),
        (count, 0) => format!("pruned {count} stopped container(s)"),
        (count, bytes) => format!(
            "pruned {count} stopped container(s), reclaimed {:.1} MB",
            bytes as f64 / 1_000_000.0
        ),
    })
}

fn short_id(id: &str) -> &str {
    let mut end = id.len().min(12);
    while end > 0 && !id.is_char_boundary(end) {
        end -= 1;
    }
    &id[..end]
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
