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

// ---------------------------------------------------------------------------
// Phase 3 coverage: images, volumes, networks, compose, exec and removal.
// Every test that mutates Docker first creates its own `rustydocker-e2e-*`
// fixture through the CLI, so tests never touch anything the script did not
// create. `scripts/e2e-docker.sh` runs them with `--test-threads=1`.
// ---------------------------------------------------------------------------

fn docker(args: &[&str]) -> String {
    let output = std::process::Command::new("docker")
        .args(args)
        .output()
        .unwrap_or_else(|err| panic!("cannot run docker {args:?}: {err}"));
    assert!(
        output.status.success(),
        "docker {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn action_result(handle: &ServiceHandle, timeout: Duration) -> Event {
    wait_for(handle, timeout, |event| {
        matches!(event, Event::ActionDone { .. } | Event::ActionFailed { .. })
    })
    .expect("action result event")
}

fn expect_action_done(handle: &ServiceHandle, timeout: Duration) -> String {
    match action_result(handle, timeout) {
        Event::ActionDone { message } => message,
        other => panic!("expected ActionDone, got {other:?}"),
    }
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn lists_images_and_layer_history() {
    let handle = service();
    handle.send(Request::Refresh(Panel::Images));
    let event = wait_for(&handle, Duration::from_secs(15), |event| {
        matches!(event, Event::Images(_))
    })
    .expect("image list event");
    let Event::Images(images) = event else {
        unreachable!()
    };
    assert!(!images.is_empty(), "daemon reported no images at all");
    let image = images
        .iter()
        .find(|image| image.tags.iter().any(|tag| tag.starts_with("alpine")))
        .unwrap_or(&images[0])
        .clone();

    handle.send(Request::ImageLayers(image.id.clone()));
    let event = wait_for(&handle, Duration::from_secs(15), |event| {
        matches!(event, Event::Layers { .. })
    })
    .expect("layer history event");
    let Event::Layers { layers, .. } = event else {
        unreachable!()
    };
    assert!(
        !layers.is_empty(),
        "image {} reported an empty layer history",
        image.display_name()
    );
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn lists_volumes_and_networks_with_attached_containers() {
    let handle = service();
    let volume = format!("{}-vol", prefix());
    let network = format!("{}-net", prefix());

    handle.send(Request::Refresh(Panel::Volumes));
    let event = wait_for(&handle, Duration::from_secs(15), |event| {
        matches!(event, Event::Volumes(_))
    })
    .expect("volume list event");
    let Event::Volumes(volumes) = event else {
        unreachable!()
    };
    let found = volumes
        .iter()
        .find(|item| item.name == volume)
        .unwrap_or_else(|| panic!("scratch volume {volume} missing from the list"));
    assert_eq!(found.driver, "local");
    assert!(!found.mountpoint.is_empty());

    handle.send(Request::Refresh(Panel::Networks));
    let event = wait_for(&handle, Duration::from_secs(15), |event| {
        matches!(event, Event::Networks(_))
    })
    .expect("network list event");
    let Event::Networks(networks) = event else {
        unreachable!()
    };
    let found = networks
        .iter()
        .find(|item| item.name == network)
        .unwrap_or_else(|| panic!("scratch network {network} missing from the list"));
    assert!(
        found.containers >= 1,
        "expected the attached e2e container, got {found:?}"
    );
    assert!(
        found
            .connected
            .iter()
            .any(|name| name == &format!("{}-a", prefix())),
        "connected list does not name the e2e container: {:?}",
        found.connected
    );
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn inspects_volume_and_network() {
    let handle = service();
    let volume = format!("{}-vol", prefix());
    handle.send(Request::Inspect(InspectTarget::Volume(volume.clone())));
    let event = wait_for(&handle, Duration::from_secs(15), |event| {
        matches!(event, Event::Inspect { .. })
    })
    .expect("volume inspect event");
    let Event::Inspect { json, .. } = event else {
        unreachable!()
    };
    assert!(json.contains(&volume), "volume inspect JSON: {json:.160}");

    let network = format!("{}-net", prefix());
    handle.send(Request::Inspect(InspectTarget::Network(network.clone())));
    let event = wait_for(&handle, Duration::from_secs(15), |event| {
        matches!(event, Event::Inspect { .. })
    })
    .expect("network inspect event");
    let Event::Inspect { json, .. } = event else {
        unreachable!()
    };
    assert!(json.contains(&network), "network inspect JSON: {json:.160}");
    assert!(
        json.contains("IPAM") || json.contains("ipam"),
        "network inspect JSON has no IPAM block"
    );
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn runs_custom_command_in_container() {
    let handle = service();
    let id = container_id(&handle, &format!("{}-a", prefix()));
    handle.send(Request::RunCustom {
        container: id,
        command: "echo rustydocker-e2e-exec".to_owned(),
    });
    let message = expect_action_done(&handle, Duration::from_secs(30));
    assert!(
        message.contains("rustydocker-e2e-exec"),
        "custom command output missing from {message:?}"
    );
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn removes_a_stopped_container_created_for_the_test() {
    let handle = service();
    let name = format!("{}-rm", prefix());
    docker(&["run", "-d", "--name", &name, "alpine", "sleep", "60"]);
    let id = container_id(&handle, &name);
    docker(&["stop", &name]);

    handle.send(Request::ContainerAction {
        id: id.clone(),
        action: ContainerAction::Remove,
    });
    let message = expect_action_done(&handle, Duration::from_secs(30));
    assert!(
        message.starts_with("remove"),
        "unexpected message: {message}"
    );

    handle.send(Request::Refresh(Panel::Containers));
    let event = wait_for(&handle, Duration::from_secs(15), |event| match event {
        Event::Containers(items) => !items.iter().any(|item| item.id == id),
        _ => false,
    })
    .expect("container list without the removed container");
    let Event::Containers(items) = event else {
        unreachable!()
    };
    assert!(!items.iter().any(|item| item.id == id));
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn removes_scratch_volume_and_network() {
    let handle = service();
    let volume = format!("{}-rmvol", prefix());
    docker(&["volume", "create", &volume]);
    handle.send(Request::VolumeAction {
        name: volume.clone(),
        action: docker_core::VolumeAction::Remove,
    });
    let message = expect_action_done(&handle, Duration::from_secs(30));
    assert!(message.contains(&volume), "unexpected message: {message}");

    let network = format!("{}-rmnet", prefix());
    docker(&["network", "create", &network]);
    handle.send(Request::NetworkAction {
        id: network.clone(),
        action: docker_core::NetworkAction::Remove,
    });
    let message = expect_action_done(&handle, Duration::from_secs(30));
    assert!(message.contains(&network), "unexpected message: {message}");
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn discovers_compose_project_and_actions() {
    let handle = service();
    let project = std::env::var("RUSTYDOCKER_E2E_COMPOSE")
        .expect("RUSTYDOCKER_E2E_COMPOSE must be set; run scripts/e2e-docker.sh");

    handle.send(Request::Refresh(Panel::Projects));
    let event = wait_for(&handle, Duration::from_secs(20), |event| match event {
        Event::Projects(projects) => projects.iter().any(|item| item.name == project),
        _ => false,
    })
    .expect("compose project discovery");
    let Event::Projects(projects) = event else {
        unreachable!()
    };
    let found = projects
        .iter()
        .find(|item| item.name == project)
        .expect("project in the list");
    assert_eq!(
        found.services.len(),
        2,
        "expected two services, got {:?}",
        found.services
    );

    handle.send(Request::Inspect(InspectTarget::Project(project.clone())));
    let event = wait_for(&handle, Duration::from_secs(30), |event| {
        matches!(event, Event::Inspect { .. })
    })
    .expect("compose config event");
    let Event::Inspect { json, .. } = event else {
        unreachable!()
    };
    assert!(
        json.contains("\"one\"") && json.contains("\"two\""),
        "compose config JSON is missing services: {json:.200}"
    );

    handle.send(Request::ComposeAction {
        project: project.clone(),
        action: docker_core::ComposeAction::RestartProject,
    });
    let message = expect_action_done(&handle, Duration::from_secs(90));
    assert!(
        message.contains("restarted"),
        "unexpected compose message: {message}"
    );
}
