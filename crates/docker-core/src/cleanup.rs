//! Review individual Docker resources before removing them.

use std::collections::HashSet;

use bollard::Docker;
use bollard::query_parameters::{
    ListContainersOptionsBuilder, ListImagesOptionsBuilder, ListNetworksOptions, ListVolumesOptions,
};

use crate::{CleanupItem, ContainerAction, DockerError, PruneKind};
use crate::{containers, images, networks, volumes};

pub(crate) async fn candidates(
    docker: &Docker,
    kind: PruneKind,
) -> Result<Vec<CleanupItem>, DockerError> {
    let options = ListContainersOptionsBuilder::new().all(true).build();
    let containers = docker
        .list_containers(Some(options))
        .await
        .map_err(DockerError::api)?;
    let mut items = match kind {
        PruneKind::Containers => containers
            .into_iter()
            .filter(|container| {
                container
                    .state
                    .is_some_and(|state| matches!(state.as_ref(), "created" | "exited" | "dead"))
            })
            .filter_map(|container| {
                let id = container.id?;
                let name = container.names?.into_iter().next()?;
                Some(item(id, name.trim_start_matches('/').into()))
            })
            .collect::<Vec<_>>(),
        PruneKind::Images => {
            let referenced: HashSet<_> = containers
                .iter()
                .filter_map(|c| c.image_id.as_deref())
                .collect();
            let options = ListImagesOptionsBuilder::new()
                .filters(&[("dangling", vec!["true"])].into_iter().collect())
                .build();
            docker
                .list_images(Some(options))
                .await
                .map_err(DockerError::api)?
                .into_iter()
                .filter(|image| !referenced.contains(image.id.as_str()))
                .map(|image| {
                    let short: String = image
                        .id
                        .trim_start_matches("sha256:")
                        .chars()
                        .take(12)
                        .collect();
                    item(image.id, format!("Untagged image {short}"))
                })
                .collect()
        }
        PruneKind::Volumes => {
            let referenced: HashSet<_> = containers
                .iter()
                .flat_map(|c| c.mounts.iter().flatten())
                .filter_map(|mount| mount.name.as_deref())
                .collect();
            docker
                .list_volumes(None::<ListVolumesOptions>)
                .await
                .map_err(DockerError::api)?
                .volumes
                .unwrap_or_default()
                .into_iter()
                .filter(|volume| {
                    volume.driver == "local" && !referenced.contains(volume.name.as_str())
                })
                .filter_map(|volume| {
                    Some(CleanupItem {
                        id: volume.name.clone(),
                        name: volume.name,
                        // Volumes are addressed by name. Compare the creation time again at confirmation.
                        created: Some(volume.created_at?.to_string()),
                    })
                })
                .collect()
        }
        PruneKind::Networks => {
            let referenced: HashSet<_> = containers
                .iter()
                .filter_map(|c| c.network_settings.as_ref()?.networks.as_ref())
                .flat_map(|endpoints| endpoints.values())
                .filter_map(|endpoint| endpoint.network_id.as_deref())
                .collect();
            docker
                .list_networks(None::<ListNetworksOptions>)
                .await
                .map_err(DockerError::api)?
                .into_iter()
                .filter_map(|network| {
                    let id = network.id?;
                    let name = network.name?;
                    (network.scope.as_deref() == Some("local")
                        && !matches!(name.as_str(), "bridge" | "host" | "none")
                        && !referenced.contains(id.as_str()))
                    .then(|| item(id, name))
                })
                .collect()
        }
        PruneKind::All => {
            return Err(DockerError::Unsupported(
                "review each resource type separately",
            ));
        }
    };
    items.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(items)
}

fn item(id: String, name: String) -> CleanupItem {
    CleanupItem {
        id,
        name,
        created: None,
    }
}

pub(crate) async fn remove_reviewed(
    docker: &Docker,
    kind: PruneKind,
    items: Vec<CleanupItem>,
) -> Result<String, DockerError> {
    let mut eligible: HashSet<_> = candidates(docker, kind).await?.into_iter().collect();
    let (mut removed, mut skipped) = (0, 0);
    let mut failures = Vec::new();
    for item in items {
        if !eligible.remove(&item) {
            skipped += 1;
            continue;
        }
        // Non-forced deletes let Docker reject resources that have become in use.
        let result = match kind {
            PruneKind::Containers => {
                containers::action(docker, &item.id, ContainerAction::Remove).await
            }
            PruneKind::Images => images::remove_reviewed(docker, &item.id).await,
            PruneKind::Volumes => volumes::remove(docker, &item.id).await,
            PruneKind::Networks => networks::remove(docker, &item.id).await,
            PruneKind::All => unreachable!("candidates rejects bulk cleanup across resource types"),
        };
        match result {
            Ok(_) => removed += 1,
            Err(error) => failures.push(format!("{}: {error}", item.name)),
        }
    }
    let mut summary = format!("Removed {removed} reviewed items.");
    if skipped > 0 {
        summary.push_str(&format!(" Skipped {skipped} items that changed."));
    }
    if let Some(first) = failures.first() {
        return Err(DockerError::Other(format!(
            "{summary} Could not remove {} items. {first}",
            failures.len()
        )));
    }
    Ok(summary)
}
