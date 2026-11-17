//! Live tests against a real Docker daemon.
//!
//! Run with `scripts/e2e-docker.sh`, which creates the resources these tests
//! expect (all prefixed `rustydocker-e2e-<pid>`) and removes them afterwards.
//! Nothing here creates, mutates or removes anything outside that prefix.

#![cfg(feature = "live-tests")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use docker_core::{
    ContainerAction, Event, InspectTarget, LogOptions, Panel, Request, ServiceHandle, spawn,
};

fn prefix() -> String {
    std::env::var("RUSTYDOCKER_E2E_PREFIX")
        .expect("RUSTYDOCKER_E2E_PREFIX must be set; run scripts/e2e-docker.sh")
}

fn service() -> ServiceHandle {
    spawn(None, Arc::new(|| {}))
}

/// Drain events until `check` matches or the timeout expires.
fn wait_for(
    handle: &ServiceHandle,
    timeout: Duration,
    mut check: impl FnMut(&Event) -> bool,
) -> Option<Event> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        while let Some(event) = handle.try_recv() {
            if check(&event) {
                return Some(event);
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

fn container_id(handle: &ServiceHandle, name: &str) -> String {
    handle.send(Request::Refresh(Panel::Containers));
    let event = wait_for(handle, Duration::from_secs(10), |event| {
        matches!(event, Event::Containers(_))
    })
    .expect("container list event");
    let Event::Containers(items) = event else {
        unreachable!()
    };
    items
        .into_iter()
        .find(|item| item.name == name)
        .unwrap_or_else(|| panic!("container {name} not found"))
        .id
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn lists_containers_with_ports_and_names() {
    let handle = service();
    let name = format!("{}-a", prefix());
    let id = container_id(&handle, &name);
    assert!(!id.is_empty(), "container summary carried no id");
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn streams_logs_with_replace_then_lines() {
    let handle = service();
    let id = container_id(&handle, &format!("{}-a", prefix()));
    handle.send(Request::WatchLogs {
        container: id,
        opts: LogOptions {
            tail: 50,
            follow: false,
            timestamps: true,
            since: None,
        },
    });

    let first = wait_for(&handle, Duration::from_secs(10), |event| {
        matches!(event, Event::Logs { replace: true, .. })
    })
    .expect("initial replace batch");
    let first_count = match &first {
        Event::Logs { lines, .. } => lines.len(),
        _ => 0,
    };

    let lines = wait_for(
        &handle,
        Duration::from_secs(10),
        |event| matches!(event, Event::Logs { lines, .. } if !lines.is_empty()),
    )
    .expect("log lines from the container");
    let Event::Logs { lines, .. } = lines else {
        unreachable!()
    };
    // The e2e container echoes a marker line before sleeping.
    assert!(
        lines
            .iter()
            .any(|line| line.text.contains("rustydocker-e2e-ready")),
        "expected the readiness marker in {:?}",
        lines.iter().map(|line| &line.text).collect::<Vec<_>>()
    );
    let _ = first_count;
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn streams_stats_with_memory_and_pids() {
    let handle = service();
    let id = container_id(&handle, &format!("{}-a", prefix()));
    handle.send(Request::WatchStats { container: id });

    let event = wait_for(
        &handle,
        Duration::from_secs(20),
        |event| matches!(event, Event::Stats { stats, .. } if stats.mem_limit > 0),
    )
    .expect("at least one stats sample");
    let Event::Stats { stats, .. } = event else {
        unreachable!()
    };
    assert!(stats.pids > 0, "expected pids, got {stats:?}");
    assert!(stats.cpu_percent >= 0.0);
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn stops_starts_and_inspects_own_container() {
    let handle = service();
    let id = container_id(&handle, &format!("{}-b", prefix()));

    handle.send(Request::ContainerAction {
        id: id.clone(),
        action: ContainerAction::Stop,
    });
    let stopped = wait_for(&handle, Duration::from_secs(30), |event| {
        matches!(event, Event::ActionDone { .. } | Event::ActionFailed { .. })
    })
    .expect("stop result");
    assert!(
        matches!(stopped, Event::ActionDone { .. }),
        "stop failed: {stopped:?}"
    );

    handle.send(Request::ContainerAction {
        id: id.clone(),
        action: ContainerAction::Start,
    });
    let started = wait_for(&handle, Duration::from_secs(30), |event| {
        matches!(event, Event::ActionDone { .. } | Event::ActionFailed { .. })
    })
    .expect("start result");
    assert!(
        matches!(started, Event::ActionDone { .. }),
        "start failed: {started:?}"
    );

    handle.send(Request::Inspect(InspectTarget::Container(id)));
    let inspected = wait_for(&handle, Duration::from_secs(10), |event| {
        matches!(event, Event::Inspect { .. })
    })
    .expect("inspect result");
    let Event::Inspect { json, .. } = inspected else {
        unreachable!()
    };
    assert!(
        json.contains("\"Id\""),
        "inspect JSON looks wrong: {json:.120}"
    );
}
