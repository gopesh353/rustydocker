//! 1 Hz stats streaming. OWNER: worker W1 (Phase 1).

use bollard::Docker;

use crate::client::EventSink;
use crate::error::DockerError;

pub(crate) async fn stream(
    _docker: &Docker,
    _container: &str,
    _sink: &EventSink,
) -> Result<(), DockerError> {
    // Phase 1, worker W1.
    Err(DockerError::Unsupported("stats streaming (Phase 1, W1)"))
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
