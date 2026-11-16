//! Image listing/actions. OWNER: worker W4 (list/remove/prune/layers/inspect).
//!
//! The signatures below are part of the frozen internal contract: `client.rs`
//! dispatches to them. Replace the bodies, keep the signatures.

use bollard::Docker;

use crate::error::DockerError;
use crate::types::{ImageLayer, ImageSummary};

pub(crate) async fn list(_docker: &Docker) -> Result<Vec<ImageSummary>, DockerError> {
    // Phase 1, worker W4.
    Ok(Vec::new())
}

pub(crate) async fn remove(_docker: &Docker, _id: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("image remove (W4)"))
}

pub(crate) async fn prune(_docker: &Docker) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("image prune (W4)"))
}

pub(crate) async fn inspect(_docker: &Docker, _id: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("image inspect (W4)"))
}

pub(crate) async fn layers(_docker: &Docker, _id: &str) -> Result<Vec<ImageLayer>, DockerError> {
    Err(DockerError::Unsupported("image layers (W4)"))
}
