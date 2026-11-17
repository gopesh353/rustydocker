//! Log streaming. OWNER: worker W1 (Phase 1).
//!
//! Contract: callers push [`Event::Logs`] batches, first with `replace: true`
//! after a tail fetch, then incrementally while following. The function returns
//! when the stream ends or is aborted by the service.

use bollard::Docker;
use bollard::query_parameters::LogsOptionsBuilder;
use futures_util::StreamExt;

use crate::client::EventSink;
use crate::command::Event;
use crate::error::DockerError;
use crate::types::{LogLine, LogOptions, LogStream};

/// Batches are flushed at this many lines so the UI stays responsive while a
/// chatty container is following.
const BATCH_LINES: usize = 256;

pub(crate) async fn stream(
    docker: &Docker,
    container: &str,
    opts: LogOptions,
    sink: &EventSink,
) -> Result<(), DockerError> {
    let mut builder = LogsOptionsBuilder::new()
        .follow(opts.follow)
        .stdout(true)
        .stderr(true)
        .timestamps(opts.timestamps)
        .tail(&opts.tail.to_string());
    if let Some(since) = opts.since {
        builder = builder.since(since.clamp(0, i32::MAX as i64) as i32);
    }

    let mut stream = docker.logs(container, Some(builder.build()));

    // Clear the buffer up front: the tail fetch replaces whatever was there.
    sink.send(Event::Logs {
        container: container.to_owned(),
        lines: Vec::new(),
        replace: true,
    });

    let mut batch: Vec<LogLine> = Vec::with_capacity(BATCH_LINES);
    let mut replace = false;

    while let Some(item) = stream.next().await {
        let output = item.map_err(DockerError::api)?;
        let stream_kind = match &output {
            bollard::container::LogOutput::StdErr { .. } => LogStream::Stderr,
            _ => LogStream::Stdout,
        };
        let bytes = output.into_bytes();
        let text = String::from_utf8_lossy(&bytes);
        for line in text.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if line.is_empty() {
                continue;
            }
            batch.push(LogLine {
                ts: None,
                stream: stream_kind,
                text: strip_timestamp(line).to_owned(),
            });
        }
        if batch.len() >= BATCH_LINES {
            sink.send(Event::Logs {
                container: container.to_owned(),
                lines: std::mem::take(&mut batch),
                replace,
            });
            replace = false;
        }
    }

    if !batch.is_empty() {
        sink.send(Event::Logs {
            container: container.to_owned(),
            lines: batch,
            replace,
        });
    }
    Ok(())
}

/// The daemon prefixes `2024-01-02T03:04:05.678901234Z ` when timestamps are
/// on. Keep the clock time, drop the date and the fractional seconds.
fn strip_timestamp(line: &str) -> &str {
    let Some((token, rest)) = line.split_once(' ') else {
        return line;
    };
    let is_rfc3339 = token.len() >= 20
        && token.as_bytes().get(4) == Some(&b'-')
        && token.as_bytes().get(10) == Some(&b'T')
        && token.ends_with('Z');
    if !is_rfc3339 {
        return line;
    }
    match token.get(11..19) {
        Some(_) => rest,
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::strip_timestamp;

    #[test]
    fn strips_daemon_timestamp() {
        assert_eq!(
            strip_timestamp("2026-11-17T00:12:43.572123456Z listening on :8080"),
            "listening on :8080"
        );
    }

    #[test]
    fn keeps_plain_lines() {
        assert_eq!(strip_timestamp("plain payload"), "plain payload");
        assert_eq!(strip_timestamp("no-space"), "no-space");
    }
}
