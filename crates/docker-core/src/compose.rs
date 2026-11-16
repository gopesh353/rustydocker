//! Compose project discovery/actions and custom commands.
//! OWNER: worker W5.

use bollard::Docker;

use crate::command::ComposeAction;
use crate::error::DockerError;
use crate::types::ComposeProject;

pub(crate) async fn list(_docker: &Docker) -> Result<Vec<ComposeProject>, DockerError> {
    // Phase 1, worker W5: group containers by com.docker.compose.project label.
    Ok(Vec::new())
}

/// Run one compose action for a discovered project. The body resolves the
/// project's working directory, then shells out to `docker compose` with argv
/// arrays only (never string interpolation).
pub(crate) async fn action(
    _docker: &Docker,
    _project: &str,
    _action: ComposeAction,
) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("compose action (W5)"))
}

pub(crate) async fn inspect(_docker: &Docker, _project: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("compose inspect (W5)"))
}

/// `docker exec <container> sh -lc <command>` for user-defined custom commands.
pub(crate) async fn run_custom(_container: &str, _command: &str) -> Result<String, DockerError> {
    Err(DockerError::Unsupported("custom commands (W5)"))
}
