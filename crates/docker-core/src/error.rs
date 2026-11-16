//! Error type surfaced to the status bar. Messages are user-facing.

#[derive(Debug, thiserror::Error)]
pub enum DockerError {
    #[error("cannot reach the Docker daemon: {0}")]
    Connect(String),

    #[error("{0}")]
    Api(String),

    #[error("not implemented yet: {0}")]
    Unsupported(&'static str),

    #[error("{0}")]
    Other(String),
}

impl DockerError {
    pub(crate) fn api(err: bollard::errors::Error) -> Self {
        let text = err.to_string();
        // Docker's 404/409 bodies are already decent; trim hyper noise.
        Self::Api(text)
    }

    pub fn message(&self) -> String {
        self.to_string()
    }
}
