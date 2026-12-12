//! Owns the Tokio runtime, the Docker connection and the request loop.
//!
//! Design: one background OS thread runs a multi-thread Tokio runtime. The
//! thread blocks on a std channel of [`Request`]s; each request is handled on
//! the runtime so slow daemon calls never block either the UI or the loop.
//! Results come back on a std channel of [`Event`]s and wake the UI.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use bollard::Docker;
use tokio::runtime::Runtime;
use tokio::task::JoinHandle as TaskHandle;

use crate::command::{
    Event, ImageAction, InspectTarget, NetworkAction, PruneKind, Request, VolumeAction, Wake,
};
use crate::error::DockerError;
use crate::types::Panel;
use crate::{compose, containers, images, logs, networks, stats, volumes};

/// Cheap clone-free sender/receiver pair for the UI thread.
pub struct ServiceHandle {
    pub tx: Sender<Request>,
    pub rx: Receiver<Event>,
    _thread: Option<JoinHandle<()>>,
}

impl ServiceHandle {
    pub fn send(&self, request: Request) {
        if self.tx.send(request).is_err() {
            tracing::warn!("docker-service request channel closed; dropping request");
        }
    }

    /// Non-blocking drain helper; call once per frame.
    pub fn try_recv(&self) -> Option<Event> {
        self.rx.try_recv().ok()
    }
}

impl Drop for ServiceHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(Request::Shutdown);
    }
}

#[derive(Clone)]
pub(crate) struct EventSink {
    tx: Arc<Mutex<Sender<Event>>>,
    wake: Wake,
}

impl EventSink {
    pub(crate) fn send(&self, event: Event) {
        let delivered = self
            .tx
            .lock()
            .map(|tx| tx.send(event).is_ok())
            .unwrap_or(false);
        if delivered {
            (self.wake)();
        }
    }
}

struct Service {
    docker: Docker,
    sink: EventSink,
    rt: tokio::runtime::Handle,
    logs_task: Mutex<Option<TaskHandle<()>>>,
    stats_task: Mutex<Option<TaskHandle<()>>>,
    busy: std::sync::atomic::AtomicUsize,
    example: tokio::sync::Mutex<()>,
    compose_actions: tokio::sync::Mutex<()>,
    project_build: tokio::sync::Mutex<()>,
    containers_refresh: tokio::sync::Mutex<()>,
    host: String,
}

/// Start the Docker service. Returns immediately; connection errors arrive as
/// [`Event::Disconnected`].
pub fn spawn(socket: Option<PathBuf>, wake: Wake) -> ServiceHandle {
    let (tx, rx) = mpsc::channel::<Request>();
    let (event_tx, event_rx) = mpsc::channel::<Event>();
    let sink = EventSink {
        tx: Arc::new(Mutex::new(event_tx)),
        wake: Arc::clone(&wake),
    };

    let thread = std::thread::Builder::new()
        .name("docker-service".to_owned())
        .spawn(move || service_thread(socket, rx, sink));

    match thread {
        Ok(_thread) => ServiceHandle {
            tx,
            rx: event_rx,
            _thread: None,
        },
        Err(err) => {
            // Extremely unlikely; surface it through the same event channel.
            let (event_tx, event_rx) = mpsc::channel();
            let _ = event_tx.send(Event::Disconnected {
                reason: format!("could not start docker-service thread: {err}"),
            });
            (wake)();
            ServiceHandle {
                tx,
                rx: event_rx,
                _thread: None,
            }
        }
    }
}

fn service_thread(socket: Option<PathBuf>, requests: Receiver<Request>, sink: EventSink) {
    let rt = match Runtime::new() {
        Ok(rt) => rt,
        Err(err) => {
            sink.send(Event::Disconnected {
                reason: format!("could not start async runtime: {err}"),
            });
            return;
        }
    };

    let host = docker_host(socket.as_deref());
    let docker = match Docker::connect_with_local(&host, 120, bollard::API_DEFAULT_VERSION) {
        Ok(docker) => docker,
        Err(err) => {
            sink.send(Event::Disconnected {
                reason: DockerError::Connect(err.to_string()).message(),
            });
            return;
        }
    };

    let engine = match rt.block_on(engine_version(&docker)) {
        Ok(engine) => engine,
        Err(reason) => {
            sink.send(Event::Disconnected { reason });
            return;
        }
    };
    sink.send(Event::Connected { engine });

    let service = Arc::new(Service {
        docker,
        sink,
        rt: rt.handle().clone(),
        logs_task: Mutex::new(None),
        stats_task: Mutex::new(None),
        busy: std::sync::atomic::AtomicUsize::new(0),
        example: tokio::sync::Mutex::new(()),
        compose_actions: tokio::sync::Mutex::new(()),
        project_build: tokio::sync::Mutex::new(()),
        containers_refresh: tokio::sync::Mutex::new(()),
        host,
    });

    while let Ok(request) = requests.recv() {
        if matches!(request, Request::Shutdown) {
            break;
        }
        service.dispatch(request);
    }

    service.stop_logs();
    service.stop_stats();
    rt.shutdown_timeout(Duration::from_millis(250));
}

async fn engine_version(docker: &Docker) -> Result<String, String> {
    match tokio::time::timeout(Duration::from_secs(5), docker.version()).await {
        Ok(Ok(version)) => Ok(version
            .version
            .unwrap_or_else(|| "Version unavailable".into())),
        Ok(Err(error)) => {
            let mut message = error.to_string();
            let mut source = std::error::Error::source(&error);
            while let Some(cause) = source {
                let text = cause.to_string();
                if !message.contains(&text) {
                    message.push_str(". ");
                    message.push_str(&text);
                }
                source = cause.source();
            }
            Err(message)
        }
        Err(_) => Err("Docker did not respond within 5 seconds.".into()),
    }
}

/// Resolve the same Docker endpoint for Bollard and Docker CLI commands.
pub fn docker_host(socket: Option<&Path>) -> String {
    #[cfg(unix)]
    let (scheme, default) = ("unix://", "unix:///var/run/docker.sock");
    #[cfg(windows)]
    let (scheme, default) = ("npipe://", "npipe:////./pipe/docker_engine");

    match socket {
        Some(path) => {
            let path = path.to_string_lossy();
            if path.contains("://") {
                path.into_owned()
            } else {
                format!("{scheme}{path}")
            }
        }
        None => std::env::var("DOCKER_HOST")
            .ok()
            .filter(|host| host.starts_with(scheme))
            .unwrap_or_else(|| default.into()),
    }
}

impl Service {
    fn dispatch(self: &Arc<Self>, request: Request) {
        let service = Arc::clone(self);
        self.rt.spawn(async move {
            service.handle(request).await;
        });
    }

    async fn handle(self: Arc<Self>, request: Request) {
        match request {
            Request::Refresh(panel) => self.refresh(panel).await,
            Request::WatchLogs { container, opts } => {
                self.stop_logs();
                let service = Arc::clone(&self);
                let handle = self.rt.spawn(async move {
                    if let Err(err) =
                        logs::stream(&service.docker, &container, opts, &service.sink).await
                    {
                        service.sink.send(Event::ActionFailed {
                            message: err.message(),
                        });
                    }
                });
                *self.logs_task.lock().unwrap() = Some(handle);
            }
            Request::WatchStats { container } => {
                self.stop_stats();
                let service = Arc::clone(&self);
                let handle = self.rt.spawn(async move {
                    if let Err(err) =
                        stats::stream(&service.docker, &container, &service.sink).await
                    {
                        service.sink.send(Event::ActionFailed {
                            message: err.message(),
                        });
                    }
                });
                *self.stats_task.lock().unwrap() = Some(handle);
            }
            Request::StopStreams => {
                self.stop_logs();
                self.stop_stats();
            }
            Request::ContainerAction { id, action } => {
                self.run(containers::action(&self.docker, &id, action))
                    .await;
            }
            Request::ImageAction {
                id,
                action: ImageAction::Remove,
            } => {
                self.run(images::remove(&self.docker, &id)).await;
            }
            Request::VolumeAction {
                name,
                action: VolumeAction::Remove,
            } => {
                self.run(volumes::remove(&self.docker, &name)).await;
            }
            Request::NetworkAction {
                id,
                action: NetworkAction::Remove,
            } => {
                self.run(networks::remove(&self.docker, &id)).await;
            }
            Request::Prune(kind) => {
                let result = match kind {
                    PruneKind::Containers => containers::prune(&self.docker).await,
                    PruneKind::Images => images::prune(&self.docker).await,
                    PruneKind::Volumes => volumes::prune(&self.docker).await,
                    PruneKind::Networks => networks::prune(&self.docker).await,
                    PruneKind::All => {
                        let mut messages = Vec::new();
                        let mut failure = None;
                        for result in [
                            containers::prune(&self.docker).await,
                            images::prune(&self.docker).await,
                            volumes::prune(&self.docker).await,
                            networks::prune(&self.docker).await,
                        ] {
                            match result {
                                Ok(message) => messages.push(message),
                                Err(err) => {
                                    failure = Some(err);
                                    break;
                                }
                            }
                        }
                        match failure {
                            Some(err) => Err(err),
                            None => Ok(messages.join("; ")),
                        }
                    }
                };
                self.finish(result);
            }
            Request::PreviewCleanup(kind) => {
                let result = crate::cleanup::candidates(&self.docker, kind)
                    .await
                    .map_err(|err| err.message());
                self.sink.send(Event::CleanupPreview { kind, result });
            }
            Request::RemoveReviewed { kind, items } => {
                self.run(crate::cleanup::remove_reviewed(&self.docker, kind, items))
                    .await;
            }
            Request::RunExample => {
                let Ok(_guard) = self.example.try_lock() else {
                    return;
                };
                let result = crate::example::run(&self.docker, &self.sink)
                    .await
                    .map_err(|err| err.message());
                self.sink.send(Event::ExampleFinished(result));
            }
            Request::Inspect(target) => {
                let result = match &target {
                    InspectTarget::Container(id) => containers::inspect(&self.docker, id).await,
                    InspectTarget::Image(id) => images::inspect(&self.docker, id).await,
                    InspectTarget::Volume(name) => volumes::inspect(&self.docker, name).await,
                    InspectTarget::Network(id) => networks::inspect(&self.docker, id).await,
                    InspectTarget::Project(name) => {
                        compose::inspect(&self.docker, &self.host, name).await
                    }
                };
                match result {
                    Ok(json) => self.sink.send(Event::Inspect { target, json }),
                    Err(err) => self.sink.send(Event::ActionFailed {
                        message: err.message(),
                    }),
                }
            }
            Request::ImageLayers(image) => match images::layers(&self.docker, &image).await {
                Ok(layers) => self.sink.send(Event::Layers { image, layers }),
                Err(err) => self.sink.send(Event::ActionFailed {
                    message: err.message(),
                }),
            },
            Request::ComposeAction { project, action } => {
                let _guard = self.compose_actions.lock().await;
                self.run(compose::action(&self.docker, &self.host, &project, action))
                    .await;
            }
            Request::ValidateProjectFolder { ticket, directory } => {
                let result = crate::project::validate_folder(&self.docker, &self.host, &directory)
                    .await
                    .map_err(|error| error.message());
                self.sink
                    .send(Event::ProjectFolderValidated { ticket, result });
            }
            Request::SavedComposeAction { folder, action } => {
                let _guard = self.compose_actions.lock().await;
                if let crate::ProjectKind::Compose { name } = folder.kind {
                    self.run(compose::folder_action(
                        &self.docker,
                        &self.host,
                        &folder.directory,
                        &name,
                        action,
                    ))
                    .await;
                }
            }
            Request::BuildProject {
                id,
                directory,
                settings,
                environment,
            } => {
                let result = if let Ok(_guard) = self.project_build.try_lock() {
                    crate::project::build_and_run(
                        &self.docker,
                        &self.host,
                        &id,
                        &directory,
                        settings,
                        environment,
                        &self.sink,
                    )
                    .await
                    .map_err(|error| error.message())
                } else {
                    Err("Another project is already building.".into())
                };
                self.sink.send(Event::ProjectBuildFinished { id, result });
            }
            Request::RunCustom { container, command } => {
                self.run(compose::run_custom(&self.host, &container, &command))
                    .await;
            }
            Request::OpenProject(path) => match compose::open(&path) {
                Ok(message) => self.sink.send(Event::ActionDone { message }),
                Err(err) => self.sink.send(Event::ActionFailed {
                    message: err.message(),
                }),
            },
            Request::Shutdown => {}
        }
    }

    /// Wrap a mutating future with Busy events and a toast result.
    async fn run(&self, operation: impl std::future::Future<Output = Result<String, DockerError>>) {
        use std::sync::atomic::Ordering;
        if self.busy.fetch_add(1, Ordering::SeqCst) == 0 {
            self.sink.send(Event::Busy(true));
        }
        // RAII guard so Busy(false) fires even if the future panics.
        struct BusyGuard<'a>(&'a std::sync::atomic::AtomicUsize, &'a EventSink);
        impl Drop for BusyGuard<'_> {
            fn drop(&mut self) {
                use std::sync::atomic::Ordering;
                if self.0.fetch_sub(1, Ordering::SeqCst) == 1 {
                    self.1.send(Event::Busy(false));
                }
            }
        }
        let _guard = BusyGuard(&self.busy, &self.sink);
        let result = operation.await;
        self.finish(result);
    }

    fn finish(&self, result: Result<String, DockerError>) {
        match result {
            Ok(message) => self.sink.send(Event::ActionDone { message }),
            Err(err) => self.sink.send(Event::ActionFailed {
                message: err.message(),
            }),
        }
    }

    async fn refresh(&self, panel: Panel) {
        if panel == Panel::Containers {
            let Ok(_guard) = self.containers_refresh.try_lock() else {
                return;
            };
            let result =
                tokio::time::timeout(Duration::from_secs(5), containers::list(&self.docker)).await;
            match result {
                Ok(Ok(items)) => self.sink.send(Event::Containers(items)),
                Err(_) => self.sink.send(Event::Disconnected {
                    reason: "Docker did not respond while loading containers.".into(),
                }),
                Ok(Err(error)) => match engine_version(&self.docker).await {
                    Err(reason) => self.sink.send(Event::Disconnected { reason }),
                    Ok(_) => self.sink.send(Event::ContainerListFailed(error.message())),
                },
            }
            return;
        }
        let result = match panel {
            Panel::Containers => unreachable!(),
            Panel::Images => images::list(&self.docker).await.map(Event::Images),
            Panel::Volumes => volumes::list(&self.docker).await.map(Event::Volumes),
            Panel::Networks => networks::list(&self.docker).await.map(Event::Networks),
            Panel::Projects => compose::list(&self.docker).await.map(Event::Projects),
        };
        match result {
            Ok(event) => self.sink.send(event),
            Err(err) => self.sink.send(Event::ActionFailed {
                message: err.message(),
            }),
        }
    }

    fn stop_logs(&self) {
        if let Some(handle) = self.logs_task.lock().unwrap().take() {
            handle.abort();
        }
    }

    fn stop_stats(&self) {
        if let Some(handle) = self.stats_task.lock().unwrap().take() {
            handle.abort();
        }
    }
}
