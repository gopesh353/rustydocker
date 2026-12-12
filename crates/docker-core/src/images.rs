//! Image listing/actions. OWNER: worker W4 (list/remove/prune/layers/inspect).
//!
//! The signatures below are part of the frozen internal contract: `client.rs`
//! dispatches to them. Replace the bodies, keep the signatures.

use bollard::Docker;
use bollard::models::{
    ImageDeleteResponseItem, ImagePruneResponse, ImageSummary as ApiImageSummary,
};
use bollard::query_parameters::{
    ListImagesOptionsBuilder, PruneImagesOptionsBuilder, RemoveImageOptions,
};

use crate::error::DockerError;
use crate::types::{ImageLayer, ImageSummary};

pub(crate) async fn list(docker: &Docker) -> Result<Vec<ImageSummary>, DockerError> {
    let options = ListImagesOptionsBuilder::new().all(true).build();
    let items = docker
        .list_images(Some(options))
        .await
        .map_err(DockerError::api)?;
    Ok(sorted(items.into_iter().map(map_summary).collect()))
}

pub(crate) async fn remove(docker: &Docker, id: &str) -> Result<String, DockerError> {
    remove_with_options(docker, id, None).await
}

pub(crate) async fn remove_reviewed(docker: &Docker, id: &str) -> Result<String, DockerError> {
    remove_with_options(
        docker,
        id,
        Some(RemoveImageOptions {
            noprune: true,
            ..Default::default()
        }),
    )
    .await
}

async fn remove_with_options(
    docker: &Docker,
    id: &str,
    options: Option<RemoveImageOptions>,
) -> Result<String, DockerError> {
    let items = docker
        .remove_image(id, options, None)
        .await
        .map_err(|err| {
            let text = err.to_string();
            if text.contains("image is being used by") || text.contains("must be forced") {
                DockerError::Api(format!("cannot remove image {id}: it is in use ({text})"))
            } else {
                DockerError::api(err)
            }
        })?;
    Ok(remove_message(id, &items))
}

pub(crate) async fn prune(docker: &Docker) -> Result<String, DockerError> {
    let options = PruneImagesOptionsBuilder::new().build();
    let response = docker
        .prune_images(Some(options))
        .await
        .map_err(DockerError::api)?;
    Ok(prune_message(&response))
}

pub(crate) async fn inspect(docker: &Docker, id: &str) -> Result<String, DockerError> {
    let detail = docker.inspect_image(id).await.map_err(DockerError::api)?;
    to_pretty_json(&detail)
}

pub(crate) async fn layers(docker: &Docker, id: &str) -> Result<Vec<ImageLayer>, DockerError> {
    let history = docker.image_history(id).await.map_err(DockerError::api)?;
    Ok(history.into_iter().map(map_layer).collect())
}

fn map_summary(item: ApiImageSummary) -> ImageSummary {
    let mut tags: Vec<String> = item
        .repo_tags
        .into_iter()
        .filter(|tag| !tag.is_empty() && tag != "<none>:<none>")
        .collect();
    tags.sort();

    ImageSummary {
        id: item.id,
        tags,
        // `-1` means "not calculated by the daemon".
        size: item.size.max(0),
        created: item.created.max(0),
        containers: item.containers.max(0),
    }
}

fn map_layer(item: bollard::models::ImageHistoryResponseItem) -> ImageLayer {
    ImageLayer {
        id: item.id,
        created: item.created.max(0),
        created_by: item.created_by,
        size: item.size.max(0),
        comment: item.comment,
    }
}

/// Newest first, ties broken by display name so refreshes are stable.
fn sorted(mut images: Vec<ImageSummary>) -> Vec<ImageSummary> {
    images.sort_by(|a, b| {
        b.created
            .cmp(&a.created)
            .then_with(|| a.display_name().cmp(b.display_name()))
    });
    images
}

fn remove_message(id: &str, items: &[ImageDeleteResponseItem]) -> String {
    let untagged: Vec<&str> = items
        .iter()
        .filter_map(|item| item.untagged.as_deref())
        .collect();
    let deleted = items.iter().filter(|item| item.deleted.is_some()).count();
    match (untagged.is_empty(), deleted) {
        (false, 0) => format!("removed {}", untagged.join(", ")),
        (false, count) => format!("removed {} and {count} layer(s)", untagged.join(", ")),
        (true, 0) => format!("removed image {}", short_id(id)),
        (true, count) => format!("removed image {} ({count} layer(s))", short_id(id)),
    }
}

fn prune_message(response: &ImagePruneResponse) -> String {
    let count = response.images_deleted.as_ref().map(Vec::len).unwrap_or(0);
    let mut message = if count == 0 {
        "no dangling images to prune".to_owned()
    } else {
        format!("pruned {count} dangling image(s)")
    };
    if let Some(bytes) = response.space_reclaimed {
        message.push_str(&format!(", reclaimed {}", human_size(bytes)));
    }
    message
}

fn short_id(id: &str) -> &str {
    let id = id.trim_start_matches("sha256:");
    let mut end = id.len().min(12);
    while end > 0 && !id.is_char_boundary(end) {
        end -= 1;
    }
    &id[..end]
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

    fn api_image(
        id: &str,
        tags: &[&str],
        created: i64,
        size: i64,
        containers: i64,
    ) -> ApiImageSummary {
        ApiImageSummary {
            id: id.to_owned(),
            repo_tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
            size,
            created,
            containers,
            ..Default::default()
        }
    }

    fn summary(id: &str, tags: &[&str], created: i64) -> ImageSummary {
        map_summary(api_image(id, tags, created, 100, 0))
    }

    #[test]
    fn maps_tags_and_drops_none_placeholders() {
        let tagged = map_summary(api_image(
            "sha256:abc",
            &["alpine:latest", "alpine:3.20"],
            10,
            2_048,
            3,
        ));
        assert_eq!(tagged.id, "sha256:abc");
        assert_eq!(tagged.tags, vec!["alpine:3.20", "alpine:latest"]);
        assert_eq!(tagged.size, 2_048);
        assert_eq!(tagged.created, 10);
        assert_eq!(tagged.containers, 3);
        assert!(!tagged.is_dangling());

        let untagged = map_summary(api_image("<sha256:x>", &["<none>:<none>"], 0, -1, -1));
        assert!(untagged.tags.is_empty());
        assert!(untagged.is_dangling());
        assert_eq!(untagged.display_name(), "<none>");
        assert_eq!(untagged.size, 0, "negative sizes are clamped");
        assert_eq!(untagged.containers, 0, "`-1` container counts are clamped");
    }

    #[test]
    fn sorts_newest_first_with_stable_ties() {
        let images = sorted(vec![
            summary("a", &["alpine:latest"], 100),
            summary("b", &["zulu:latest"], 300),
            summary("c", &["curl:latest"], 100),
        ]);
        let order: Vec<&str> = images.iter().map(|image| image.id.as_str()).collect();
        assert_eq!(order, vec!["b", "a", "c"]);
    }

    #[test]
    fn reports_removed_tags_and_layers() {
        let tag_only = vec![ImageDeleteResponseItem {
            untagged: Some("rustydocker-test-w4:latest".to_owned()),
            deleted: None,
        }];
        assert_eq!(
            remove_message("sha256:abc", &tag_only),
            "removed rustydocker-test-w4:latest"
        );

        let both = vec![
            ImageDeleteResponseItem {
                untagged: Some("scratch:latest".to_owned()),
                deleted: None,
            },
            ImageDeleteResponseItem {
                untagged: None,
                deleted: Some("sha256:dead".to_owned()),
            },
        ];
        assert_eq!(
            remove_message("sha256:abc", &both),
            "removed scratch:latest and 1 layer(s)"
        );

        let empty: Vec<ImageDeleteResponseItem> = Vec::new();
        assert_eq!(
            remove_message("sha256:0123456789abcdef", &empty),
            "removed image 0123456789ab"
        );
    }

    #[test]
    fn prune_message_includes_reclaimed_space() {
        let none = ImagePruneResponse::default();
        assert_eq!(prune_message(&none), "no dangling images to prune");

        let some = ImagePruneResponse {
            images_deleted: Some(vec![ImageDeleteResponseItem::default()]),
            space_reclaimed: Some(5 * 1024 * 1024),
        };
        assert_eq!(
            prune_message(&some),
            "pruned 1 dangling image(s), reclaimed 5.0 MB"
        );
    }

    #[test]
    fn maps_layer_history() {
        let layer = map_layer(bollard::models::ImageHistoryResponseItem {
            id: "sha256:layer".to_owned(),
            created: 1_700_000_000,
            created_by: "/bin/sh -c #(nop) ADD file:abc in / ".to_owned(),
            size: 42,
            comment: "buildkit.dockerfile.v0".to_owned(),
            ..Default::default()
        });
        assert_eq!(layer.id, "sha256:layer");
        assert_eq!(layer.created, 1_700_000_000);
        assert_eq!(layer.size, 42);
        assert!(layer.created_by.starts_with("/bin/sh"));
        assert_eq!(layer.comment, "buildkit.dockerfile.v0");
    }
}
