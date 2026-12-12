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

fn fixture_image() -> String {
    std::env::var("RUSTYDOCKER_E2E_IMAGE").expect("run scripts/e2e-docker.sh")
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
        .find(|image| image.tags.contains(&fixture_image()))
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
    docker(&[
        "run",
        "-d",
        "--name",
        &name,
        &fixture_image(),
        "sleep",
        "60",
    ]);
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
fn cleanup_removes_only_reviewed_unused_volumes() {
    let handle = service();
    let reviewed = format!("{}-reviewed", prefix());
    let later = format!("{}-created-after-review", prefix());
    let used = format!("{}-vol", prefix());
    docker(&["volume", "create", &reviewed]);

    let kind = docker_core::PruneKind::Volumes;
    handle.send(Request::PreviewCleanup(kind));
    let event = wait_for(&handle, Duration::from_secs(15), |event| {
        matches!(event, Event::CleanupPreview { kind: candidate, .. } if *candidate == kind)
    })
    .expect("cleanup preview event");
    let Event::CleanupPreview { result, .. } = event else {
        unreachable!()
    };
    let items = result.expect("cleanup candidates");
    assert!(!items.iter().any(|item| item.id == used));
    let item = items
        .into_iter()
        .find(|item| item.id == reviewed)
        .expect("reviewed volume");
    docker(&["volume", "create", &later]);

    handle.send(Request::RemoveReviewed {
        kind,
        items: vec![item],
    });
    let message = expect_action_done(&handle, Duration::from_secs(15));
    assert!(message.contains("Removed 1"), "{message}");
    let volumes = docker(&["volume", "ls", "--format", "{{.Name}}"]);
    assert!(!volumes.lines().any(|volume| volume == reviewed));
    assert!(volumes.lines().any(|volume| volume == later));
    assert!(volumes.lines().any(|volume| volume == used));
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

    let ids: Vec<_> = found
        .services
        .iter()
        .filter_map(|service| service.container_id.as_deref())
        .collect();
    assert_eq!(ids.len(), 2);
    handle.send(Request::ComposeAction {
        project: project.clone(),
        action: docker_core::ComposeAction::StopProject,
    });
    let message = expect_action_done(&handle, Duration::from_secs(90));
    assert!(message.contains("stopped"), "{message}");
    for id in ids {
        assert_eq!(
            docker(&["inspect", "--format", "{{.State.Running}}", id]),
            "false"
        );
    }
    docker(&["network", "inspect", &format!("{project}_default")]);
}

fn validate_folder(
    handle: &ServiceHandle,
    directory: std::path::PathBuf,
) -> Result<docker_core::ProjectFolder, String> {
    handle.send(Request::ValidateProjectFolder {
        ticket: "live-test".into(),
        directory,
    });
    match wait_for(handle, Duration::from_secs(20), |event| {
        matches!(event, Event::ProjectFolderValidated { .. })
    })
    .expect("project folder result")
    {
        Event::ProjectFolderValidated { ticket, result } => {
            assert_eq!(ticket, "live-test");
            result
        }
        _ => unreachable!(),
    }
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn starts_saved_compose_folder_and_rejects_conflicting_folder() {
    use docker_core::{ComposeAction, ProjectKind};
    let handle = service();
    let root = std::path::PathBuf::from(std::env::var("RUSTYDOCKER_E2E_COMPOSE_DIR").unwrap());
    let directory = root.join("saved project");
    std::fs::create_dir(&directory).unwrap();
    let name = format!("{}-saved", prefix());
    std::fs::write(
        directory.join(".env"),
        format!("COMPOSE_PROJECT_NAME={name}\n"),
    )
    .unwrap();
    std::fs::write(
        directory.join("compose.yaml"),
        format!(
            "services:\n  web:\n    image: {}\n    command: [\"sleep\", \"120\"]\n",
            fixture_image()
        ),
    )
    .unwrap();
    std::fs::write(
        directory.join("compose.override.yaml"),
        "services:\n  web:\n    environment:\n      FROM_OVERRIDE: ready\n",
    )
    .unwrap();
    std::fs::write(directory.join("Dockerfile"), "FROM scratch\n").unwrap();
    let folder = validate_folder(&handle, directory).expect("valid Compose folder");
    assert_eq!(folder.kind, ProjectKind::Compose { name: name.clone() });
    let name_filter = format!("label=com.docker.compose.project={name}");
    assert!(docker(&["ps", "-aq", "--filter", &name_filter]).is_empty());

    let send = |action| {
        handle.send(Request::SavedComposeAction {
            folder: folder.clone(),
            action,
        })
    };
    send(ComposeAction::UpProject);
    expect_action_done(&handle, Duration::from_secs(90));
    let id = docker(&["ps", "-q", "--filter", &name_filter]);
    assert!(!id.is_empty());
    assert_eq!(docker(&["exec", &id, "printenv", "FROM_OVERRIDE"]), "ready");

    let conflict = root.join("conflicting-folder");
    std::fs::create_dir(&conflict).unwrap();
    std::fs::write(
        conflict.join("compose.yaml"),
        format!(
            "name: {name}\nservices:\n  web:\n    image: {}\n",
            fixture_image()
        ),
    )
    .unwrap();
    assert!(
        validate_folder(&handle, conflict)
            .unwrap_err()
            .contains("different folder")
    );

    send(ComposeAction::StopProject);
    expect_action_done(&handle, Duration::from_secs(40));
    assert_eq!(
        docker(&["inspect", "--format", "{{.State.Status}}", &id]),
        "exited"
    );
    send(ComposeAction::DownProject);
    expect_action_done(&handle, Duration::from_secs(40));
    assert!(docker(&["ps", "-aq", "--filter", &name_filter]).is_empty());
    assert!(folder.directory.is_dir());
}

#[test]
#[ignore = "needs a live Docker daemon; see scripts/e2e-docker.sh"]
fn builds_dockerfile_project_and_applies_container_settings() {
    use docker_core::{BindMount, ProjectKind, RunEnvironment, RunPort, RunSettings};
    let handle = service();
    let root = std::path::PathBuf::from(std::env::var("RUSTYDOCKER_E2E_COMPOSE_DIR").unwrap());
    let directory = root.join("Dockerfile project");
    std::fs::create_dir(&directory).unwrap();
    let mount = directory.join("test data");
    std::fs::create_dir(&mount).unwrap();
    std::fs::write(mount.join("index.html"), "rustydocker project test").unwrap();
    let dockerfile = directory.join("Dockerfile");
    std::fs::write(&dockerfile, "INVALID_INSTRUCTION test\n").unwrap();
    let folder = validate_folder(&handle, directory).expect("valid Dockerfile folder");
    assert_eq!(folder.kind, ProjectKind::Dockerfile);
    let id = std::env::var("RUSTYDOCKER_E2E_FOLDER_ID").unwrap();
    let name = format!("rustydocker-{id}");
    let settings = RunSettings {
        ports: vec![RunPort {
            container: 8080,
            host: None,
        }],
        mounts: vec![BindMount {
            source: mount,
            destination: "/www".into(),
            writable: false,
        }],
    };
    let run = || {
        handle.send(Request::BuildProject {
            id: id.clone(),
            directory: folder.directory.clone(),
            settings: settings.clone(),
            environment: RunEnvironment(vec![("APP_MODE".into(), "hello world".into())]),
        });
        match wait_for(&handle, Duration::from_secs(120), |event| {
            matches!(event, Event::ProjectBuildFinished { .. })
        })
        .expect("build result")
        {
            Event::ProjectBuildFinished { result, .. } => result,
            _ => unreachable!(),
        }
    };
    assert!(run().unwrap_err().contains("Docker build failed"));
    let filter = format!("name=^/{name}$");
    assert!(docker(&["ps", "-aq", "--filter", &filter]).is_empty());
    std::fs::write(
        &dockerfile,
        format!(
            "FROM {}\nCMD [\"rustydocker-fixture-no-such-executable\"]\n",
            fixture_image()
        ),
    )
    .unwrap();
    assert!(
        run()
            .unwrap_err()
            .contains("rustydocker-fixture-no-such-executable")
    );
    assert!(docker(&["ps", "-aq", "--filter", &filter]).is_empty());
    std::fs::write(
        &dockerfile,
        format!("FROM {}\nCMD [\"sleep\", \"300\"]\n", fixture_image()),
    )
    .unwrap();
    let container = run().expect("Dockerfile project container started");
    assert_eq!(
        docker(&["exec", &container, "printenv", "APP_MODE"]),
        "hello world"
    );
    assert_eq!(
        docker(&["exec", &container, "cat", "/www/index.html"]),
        "rustydocker project test"
    );
    assert!(docker(&["port", &container, "8080/tcp"]).starts_with("127.0.0.1:"));
    assert_eq!(
        docker(&[
            "inspect",
            "--format",
            "{{(index .Mounts 0).RW}}",
            &container
        ]),
        "false"
    );

    for action in [
        ContainerAction::Stop,
        ContainerAction::Start,
        ContainerAction::Restart,
        ContainerAction::Stop,
        ContainerAction::Remove,
    ] {
        handle.send(Request::ContainerAction {
            id: container.clone(),
            action,
        });
        expect_action_done(&handle, Duration::from_secs(40));
    }
    assert!(docker(&["ps", "-aq", "--filter", &filter]).is_empty());
    assert!(folder.directory.is_dir());
}
