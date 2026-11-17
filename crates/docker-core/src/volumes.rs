//! Volume listing/actions. OWNER: worker W4.
//!
//! `list_volumes` does not report usage data on all daemons; `usage_data` is
//! mapped when present and left `None` otherwise.

use bollard::Docker;
use bollard::models::{Volume, VolumePruneResponse};
use bollard::query_parameters::{
    ListVolumesOptions, PruneVolumesOptionsBuilder, RemoveVolumeOptions,
};

use crate::error::DockerError;
use crate::types::VolumeSummary;

pub(crate) async fn list(docker: &Docker) -> Result<Vec<VolumeSummary>, DockerError> {
    let response = docker
        .list_volumes(None::<ListVolumesOptions>)
        .await
        .map_err(DockerError::api)?;
    let mut volumes: Vec<VolumeSummary> = response
        .volumes
        .unwrap_or_default()
        .into_iter()
        .map(map_volume)
        .collect();
    volumes.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(volumes)
}

pub(crate) async fn remove(docker: &Docker, name: &str) -> Result<String, DockerError> {
    // Never force: an in-use volume must fail loudly instead of detaching.
    docker
        .remove_volume(name, None::<RemoveVolumeOptions>)
        .await
        .map_err(|err| {
            let text = err.to_string();
            if text.contains("volume is in use") || text.contains("in use") {
                DockerError::Api(format!(
                    "cannot remove volume {name}: it is in use by a container ({text})"
                ))
            } else {
                DockerError::api(err)
            }
        })?;
    Ok(format!("removed volume {name}"))
}

pub(crate) async fn prune(docker: &Docker) -> Result<String, DockerError> {
    let options = PruneVolumesOptionsBuilder::new().build();
    let response = docker
        .prune_volumes(Some(options))
        .await
        .map_err(DockerError::api)?;
    Ok(prune_message(&response))
}

pub(crate) async fn inspect(docker: &Docker, name: &str) -> Result<String, DockerError> {
    let detail = docker
        .inspect_volume(name)
        .await
        .map_err(DockerError::api)?;
    to_pretty_json(&detail)
}

fn map_volume(item: Volume) -> VolumeSummary {
    let (ref_count, size) = match item.usage_data {
        // `-1` means the daemon did not calculate the value.
        Some(usage) => (
            (usage.ref_count >= 0).then_some(usage.ref_count),
            (usage.size >= 0).then_some(usage.size),
        ),
        None => (None, None),
    };

    VolumeSummary {
        name: item.name,
        driver: item.driver,
        mountpoint: item.mountpoint,
        scope: item
            .scope
            .map(|scope| scope.to_string())
            .filter(|scope| !scope.is_empty()),
        created: item.created_at.map(|created| created.to_string()),
        ref_count,
        size,
    }
}

fn prune_message(response: &VolumePruneResponse) -> String {
    let count = response.volumes_deleted.as_ref().map(Vec::len).unwrap_or(0);
    let mut message = if count == 0 {
        "no unused volumes to prune".to_owned()
    } else {
        format!("pruned {count} unused volume(s)")
    };
    if let Some(bytes) = response.space_reclaimed {
        message.push_str(&format!(", reclaimed {}", human_size(bytes)));
    }
    message
}

fn human_size(bytes: i64) -> String {
    let mut value = bytes.max(0) as f64;
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn to_pretty_json<T: serde::Serialize>(value: &T) -> Result<String, DockerError> {
    serde_json::to_string_pretty(value)
        .map_err(|err| DockerError::Other(format!("cannot render JSON: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bollard::models::{VolumeScopeEnum, VolumeUsageData};

    fn api_volume(name: &str) -> Volume {
        Volume {
            name: name.to_owned(),
            driver: "local".to_owned(),
            mountpoint: format!("/var/lib/docker/volumes/{name}/_data"),
            labels: Default::default(),
            options: Default::default(),
            ..Default::default()
        }
    }

    #[test]
    fn maps_core_fields() {
        let volume = map_volume(api_volume("data"));
        assert_eq!(volume.name, "data");
        assert_eq!(volume.driver, "local");
        assert_eq!(volume.mountpoint, "/var/lib/docker/volumes/data/_data");
        assert_eq!(volume.scope, None);
        assert_eq!(volume.created, None);
        assert_eq!(volume.ref_count, None);
        assert_eq!(volume.size, None);
    }

    #[test]
    fn maps_scope_and_usage_data() {
        let mut api = api_volume("cache");
        api.scope = Some(VolumeScopeEnum::LOCAL);
        api.created_at = Some("2024-01-02T03:04:05Z".to_owned());
        api.usage_data = Some(VolumeUsageData {
            ref_count: 2,
            size: 4096,
        });

        let volume = map_volume(api);
        assert_eq!(volume.scope.as_deref(), Some("local"));
        assert_eq!(volume.created.as_deref(), Some("2024-01-02T03:04:05Z"));
        assert_eq!(volume.ref_count, Some(2));
        assert_eq!(volume.size, Some(4096));
    }

    #[test]
    fn unavailable_usage_data_becomes_none() {
        let mut api = api_volume("unknown");
        api.usage_data = Some(VolumeUsageData {
            ref_count: -1,
            size: -1,
        });
        let volume = map_volume(api);
        assert_eq!(volume.ref_count, None);
        assert_eq!(volume.size, None);
    }

    #[test]
    fn prune_message_mentions_reclaimed_space() {
        assert_eq!(
            prune_message(&VolumePruneResponse::default()),
            "no unused volumes to prune"
        );
        assert_eq!(
            prune_message(&VolumePruneResponse {
                volumes_deleted: Some(vec!["a".to_owned(), "b".to_owned()]),
                space_reclaimed: Some(2 * 1024),
            }),
            "pruned 2 unused volume(s), reclaimed 2.0 KB"
        );
    }
}
