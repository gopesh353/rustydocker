//! Volume listing/actions. OWNER: worker W4.

use bollard::Docker;

use crate::error::DockerError;
use crate::types::VolumeSummary;

pub(crate) async fn list(_docker: &Docker) -> Result<Vec<VolumeSummary>, DockerError> {
    // Phase 1, worker W4.
    Ok(Vec::new())
}

pub(crate) async fn remove(_docker: &Docker, _name: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("volume remove (W4)"))
}

pub(crate) async fn prune(_docker: &Docker) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("volume prune (W4)"))
}

pub(crate) async fn inspect(_docker: &Docker, _name: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("volume inspect (W4)"))
}
