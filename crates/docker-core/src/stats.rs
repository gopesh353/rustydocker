//! 1 Hz stats streaming. OWNER: worker W1 (Phase 1).

use std::time::Duration;

use bollard::Docker;
use bollard::models::ContainerStatsResponse;
use bollard::query_parameters::StatsOptionsBuilder;
use futures_util::StreamExt;

use crate::client::EventSink;
use crate::command::Event;
use crate::error::DockerError;
use crate::types::ContainerStats;

pub(crate) async fn stream(
    docker: &Docker,
    container: &str,
    sink: &EventSink,
) -> Result<(), DockerError> {
    const MAX_CONSECUTIVE_FAILURES: u32 = 5;
    let mut failures: u32 = 0;

    loop {
        let options = StatsOptionsBuilder::new()
            .stream(true)
            .one_shot(false)
            .build();
        let mut stream = docker.stats(container, Some(options));
        while let Some(item) = stream.next().await {
            match item {
                Ok(response) => {
                    failures = 0;
                    sink.send(Event::Stats {
                        container: container.to_owned(),
                        stats: map_stats(&response),
                    });
                }
                Err(err) => {
                    failures += 1;
                    tracing::warn!(
                        "stats stream for {container} failed ({failures}/{MAX_CONSECUTIVE_FAILURES}): {err}"
                    );
                    if failures >= MAX_CONSECUTIVE_FAILURES {
                        return Err(DockerError::api(err));
                    }
                    // Brief backoff, then rebuild the stream.
                    tokio::time::sleep(Duration::from_millis(500 * u64::from(failures))).await;
                    break;
                }
            }
        }
        // If the inner loop ended without hitting MAX failures and without
        // us returning, the stream closed cleanly (e.g. container stopped);
        // stop rather than spin.
        if failures == 0 {
            return Ok(());
        }
    }
}

fn map_stats(response: &ContainerStatsResponse) -> ContainerStats {
    let (cpu_total, pre_cpu_total, system_cpu, pre_system_cpu, online_cpus) =
        match (&response.cpu_stats, &response.precpu_stats) {
            (Some(cpu), Some(pre)) => (
                cpu.cpu_usage
                    .as_ref()
                    .and_then(|usage| usage.total_usage)
                    .unwrap_or(0),
                pre.cpu_usage
                    .as_ref()
                    .and_then(|usage| usage.total_usage)
                    .unwrap_or(0),
                cpu.system_cpu_usage.unwrap_or(0),
                pre.system_cpu_usage.unwrap_or(0),
                cpu.online_cpus.unwrap_or(1) as u64,
            ),
            _ => (0, 0, 0, 0, 1),
        };

    let mem_used = response
        .memory_stats
        .as_ref()
        .and_then(|memory| memory.usage)
        .unwrap_or(0);
    let mem_limit = response
        .memory_stats
        .as_ref()
        .and_then(|memory| memory.limit)
        .unwrap_or(0);
    let mem_percent = if mem_limit > 0 {
        (mem_used as f64 / mem_limit as f64 * 100.0) as f32
    } else {
        0.0
    };

    let (mut net_rx, mut net_tx) = (0u64, 0u64);
    for stats in response.networks.iter().flat_map(|nets| nets.values()) {
        net_rx += stats.rx_bytes.unwrap_or(0);
        net_tx += stats.tx_bytes.unwrap_or(0);
    }

    let (mut blk_read, mut blk_write) = (0u64, 0u64);
    if let Some(entries) = response
        .blkio_stats
        .as_ref()
        .and_then(|blkio| blkio.io_service_bytes_recursive.as_ref())
    {
        for entry in entries {
            let value = entry.value.unwrap_or(0);
            match entry.op.as_deref().map(str::to_ascii_lowercase).as_deref() {
                Some("read") => blk_read += value,
                Some("write") => blk_write += value,
                _ => {}
            }
        }
    }

    ContainerStats {
        cpu_percent: cpu_percent(
            cpu_total,
            pre_cpu_total,
            system_cpu,
            pre_system_cpu,
            online_cpus,
        ),
        mem_used,
        mem_limit,
        mem_percent,
        net_rx,
        net_tx,
        blk_read,
        blk_write,
        pids: response
            .pids_stats
            .as_ref()
            .and_then(|pids| pids.current)
            .unwrap_or(0),
    }
}

/// Docker's CPU percentage formula, kept here so it is unit-testable.
pub fn cpu_percent(
    cpu_total: u64,
    pre_cpu_total: u64,
    system_cpu: u64,
    pre_system_cpu: u64,
    online_cpus: u64,
) -> f32 {
    let cpu_delta = cpu_total.saturating_sub(pre_cpu_total) as f64;
    let system_delta = system_cpu.saturating_sub(pre_system_cpu) as f64;
    if system_delta <= 0.0 || cpu_delta <= 0.0 {
        return 0.0;
    }
    let cpus = online_cpus.max(1) as f64;
    ((cpu_delta / system_delta) * cpus * 100.0) as f32
}

#[cfg(test)]
mod tests {
    use super::cpu_percent;

    #[test]
    fn zero_when_no_delta() {
        assert_eq!(cpu_percent(10, 10, 100, 100, 4), 0.0);
    }

    #[test]
    fn scales_by_online_cpus() {
        // 1/10 of the system delta on 4 CPUs => 40%.
        let value = cpu_percent(100, 0, 1000, 0, 4);
        assert!((value - 40.0).abs() < 0.01);
    }
}
