//! Network listing/actions. OWNER: worker W4.

use bollard::Docker;

use crate::error::DockerError;
use crate::types::NetworkSummary;

pub(crate) async fn list(_docker: &Docker) -> Result<Vec<NetworkSummary>, DockerError> {
    // Phase 1, worker W4.
    Ok(Vec::new())
}

pub(crate) async fn remove(_docker: &Docker, _id: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("network remove (W4)"))
}

pub(crate) async fn prune(_docker: &Docker) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("network prune (W4)"))
}

pub(crate) async fn inspect(_docker: &Docker, _id: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("network inspect (W4)"))
}
