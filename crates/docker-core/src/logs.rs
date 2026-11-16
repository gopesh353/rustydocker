//! Log streaming. OWNER: worker W1 (Phase 1).
//!
//! Contract: callers push [`Event::Logs`] batches, first with `replace: true`
//! after a tail fetch, then incrementally while following. The function returns
//! when the stream ends or is aborted by the service.

use bollard::Docker;

use crate::client::EventSink;
use crate::error::DockerError;
use crate::types::LogOptions;

pub(crate) async fn stream(
    _docker: &Docker,
    _container: &str,
    _opts: LogOptions,
    _sink: &EventSink,
) -> Result<(), DockerError> {
    // Phase 1, worker W1.
    Err(DockerError::Unsupported("log streaming (Phase 1, W1)"))
}
