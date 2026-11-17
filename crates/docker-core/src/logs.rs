//! Log streaming.
//!
//! The daemon sends multiplexed frames; this module decodes them, keeps partial
//! lines across chunks, and flushes batches at most every [`FLUSH_INTERVAL`] so
//! the UI updates even when a container logs a line every few seconds.

use std::time::Duration;

use bollard::Docker;
use bollard::query_parameters::LogsOptionsBuilder;
use futures_util::StreamExt;
use tokio::time::Instant;

use crate::client::EventSink;
use crate::command::Event;
use crate::error::DockerError;
use crate::types::{LogLine, LogOptions, LogStream};

/// Maximum lines per event batch.
const BATCH_LINES: usize = 200;
/// Maximum time a line waits before it is sent to the UI.
const FLUSH_INTERVAL: Duration = Duration::from_millis(100);
/// Maximum bytes buffered for a single partial (newline-less) line.
const MAX_PENDING_LINE: usize = 1024 * 1024; // 1 MiB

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
    let mut pending = String::new();
    let mut flush_at = Instant::now() + FLUSH_INTERVAL;

    loop {
        let next = tokio::time::timeout_at(flush_at, stream.next()).await;
        match next {
            // Flush timer fired: send what we have and keep following.
            Err(_) => {
                if !batch.is_empty() {
                    sink.send(Event::Logs {
                        container: container.to_owned(),
                        lines: std::mem::take(&mut batch),
                        replace: false,
                    });
                }
                flush_at = Instant::now() + FLUSH_INTERVAL;
            }
            Ok(None) => break,
            Ok(Some(Err(err))) => return Err(DockerError::api(err)),
            Ok(Some(Ok(output))) => {
                let stream_kind = match &output {
                    bollard::container::LogOutput::StdErr { .. } => LogStream::Stderr,
                    _ => LogStream::Stdout,
                };
                let bytes = output.into_bytes();
                pending.push_str(&String::from_utf8_lossy(&bytes));

                while let Some(index) = pending.find('\n') {
                    let line = pending[..index].trim_end_matches('\r').to_owned();
                    pending.drain(..=index);
                    push_line(&mut batch, stream_kind, line);
                }

                if pending.len() > MAX_PENDING_LINE {
                    // Drain from the front to stay under the cap; the truncated
                    // tail is dropped rather than growing without bound. The
                    // drain point must land on a UTF-8 char boundary.
                    let mut excess = pending.len() - MAX_PENDING_LINE;
                    while excess > 0 && !pending.is_char_boundary(excess) {
                        excess -= 1;
                    }
                    pending.drain(..excess);
                }

                if batch.len() >= BATCH_LINES {
                    sink.send(Event::Logs {
                        container: container.to_owned(),
                        lines: std::mem::take(&mut batch),
                        replace: false,
                    });
                    flush_at = Instant::now() + FLUSH_INTERVAL;
                }
            }
        }
    }

    // A last partial line without a trailing newline is still a log line.
    if !pending.trim_end_matches('\r').is_empty() {
        push_line(
            &mut batch,
            LogStream::Stdout,
            pending.trim_end_matches('\r').to_owned(),
        );
    }
    if !batch.is_empty() {
        sink.send(Event::Logs {
            container: container.to_owned(),
            lines: batch,
            replace: false,
        });
    }
    Ok(())
}

fn push_line(batch: &mut Vec<LogLine>, stream: LogStream, line: String) {
    let (ts, text) = split_timestamp(&line);
    batch.push(LogLine {
        ts,
        stream,
        text: text.to_owned(),
    });
}

/// Split the daemon's optional RFC3339 prefix from a log line.
fn split_timestamp(line: &str) -> (Option<i64>, &str) {
    let Some((token, rest)) = line.split_once(' ') else {
        return (None, line);
    };
    match parse_rfc3339_nanos(token) {
        Some(nanos) => (Some(nanos), rest),
        None => (None, line),
    }
}

/// Minimal `YYYY-MM-DDTHH:MM:SS[.fraction]Z` parser, no external date crate.
fn parse_rfc3339_nanos(token: &str) -> Option<i64> {
    let bytes = token.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
        || !token.ends_with('Z')
    {
        return None;
    }
    let year: i64 = token.get(0..4)?.parse().ok()?;
    let month: u32 = token.get(5..7)?.parse().ok()?;
    let day: u32 = token.get(8..10)?.parse().ok()?;
    let hour: i64 = token.get(11..13)?.parse().ok()?;
    let minute: i64 = token.get(14..16)?.parse().ok()?;
    let second: i64 = token.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let fraction = token.get(19..token.len() - 1).unwrap_or("");
    let nanos: i64 = if let Some(digits) = fraction.strip_prefix('.') {
        let digits: String = digits.chars().take(9).collect();
        let padded = format!("{digits:0<9}");
        padded.parse().ok()?
    } else {
        0
    };
    let days = days_from_civil(year, month, day);
    Some(((days * 86_400 + hour * 3_600 + minute * 60 + second) * 1_000_000_000) + nanos)
}

/// Days since the Unix epoch for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let shifted_month = ((month + 9) % 12) as i64;
    let day_of_year = (153 * shifted_month + 2) / 5 + day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::split_timestamp;

    #[test]
    fn splits_daemon_timestamp() {
        let (ts, text) = split_timestamp("2026-11-17T00:12:43.572123456Z listening on :8080");
        assert!(ts.is_some(), "expected a parsed timestamp");
        assert_eq!(text, "listening on :8080");
    }

    #[test]
    fn keeps_plain_lines() {
        assert_eq!(split_timestamp("plain payload").0, None);
        assert_eq!(split_timestamp("plain payload").1, "plain payload");
        assert_eq!(split_timestamp("no-space").1, "no-space");
    }

    #[test]
    fn does_not_mistake_other_prefixes_for_timestamps() {
        let (ts, text) = split_timestamp("2026-11-17 00:00 something");
        assert_eq!(ts, None);
        assert_eq!(text, "2026-11-17 00:00 something");
    }
}
