//! Requests into the Docker service and events coming back out.
//!
//! OWNER: Phase 0 (contracts are frozen; additive changes only).

use std::path::PathBuf;
use std::sync::Arc;

use crate::types::{ContainerStats, LogLine, LogOptions, Panel};

/// Called by the service whenever it has produced an event. The UI wires this
/// to `egui::Context::request_repaint` so nothing polls.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerAction {
    Start,
    Stop,
    Restart,
    Pause,
    Unpause,
    Kill,
    Remove,
}

impl ContainerAction {
    pub fn verb(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
            Self::Pause => "pause",
            Self::Unpause => "unpause",
            Self::Kill => "kill",
            Self::Remove => "remove",
        }
    }

    /// Removing a container is the only container action we confirm.
    pub fn is_destructive(self) -> bool {
        matches!(self, Self::Remove | Self::Kill)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageAction {
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VolumeAction {
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkAction {
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PruneKind {
    Containers,
    Images,
    Volumes,
    Networks,
    All,
}

impl PruneKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Containers => "stopped containers",
            Self::Images => "dangling images",
            Self::Volumes => "unused volumes",
            Self::Networks => "unused networks",
            Self::All => "everything unused",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectTarget {
    Container(String),
    Image(String),
    Volume(String),
    Network(String),
    Project(String),
}

impl InspectTarget {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Container(_) => "container",
            Self::Image(_) => "image",
            Self::Volume(_) => "volume",
            Self::Network(_) => "network",
            Self::Project(_) => "project",
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Container(id)
            | Self::Image(id)
            | Self::Volume(id)
            | Self::Network(id)
            | Self::Project(id) => id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposeAction {
    UpProject,
    DownProject,
    RestartProject,
    UpService { service: String },
    DownService { service: String },
    RestartService { service: String },
}

#[derive(Debug, Clone)]
pub enum Request {
    /// Refresh one resource list. Cheap and idempotent.
    Refresh(Panel),
    /// Stream logs for one container, replacing any previous stream.
    WatchLogs {
        container: String,
        opts: LogOptions,
    },
    /// Stream stats for one container (1 Hz), replacing any previous stream.
    WatchStats {
        container: String,
    },
    /// Stop the log and stats streams.
    StopStreams,
    ContainerAction {
        id: String,
        action: ContainerAction,
    },
    ImageAction {
        id: String,
        action: ImageAction,
    },
    VolumeAction {
        name: String,
        action: VolumeAction,
    },
    NetworkAction {
        id: String,
        action: NetworkAction,
    },
    Prune(PruneKind),
    Inspect(InspectTarget),
    ImageLayers(String),
    ComposeAction {
        project: String,
        action: ComposeAction,
    },
    /// Run a configured custom command inside a container.
    RunCustom {
        container: String,
        command: String,
    },
    /// Open (and validate) a compose project directory.
    OpenProject(PathBuf),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum Event {
    Connected {
        engine: String,
    },
    Disconnected {
        reason: String,
    },
    Containers(Vec<crate::types::ContainerSummary>),
    Images(Vec<crate::types::ImageSummary>),
    Volumes(Vec<crate::types::VolumeSummary>),
    Networks(Vec<crate::types::NetworkSummary>),
    Projects(Vec<crate::types::ComposeProject>),
    /// A batch of log lines for `container`. `replace` clears the buffer first.
    Logs {
        container: String,
        lines: Vec<LogLine>,
        replace: bool,
    },
    Stats {
        container: String,
        stats: ContainerStats,
    },
    Inspect {
        target: InspectTarget,
        json: String,
    },
    Layers {
        image: String,
        layers: Vec<crate::types::ImageLayer>,
    },
    ActionDone {
        message: String,
    },
    ActionFailed {
        message: String,
    },
    /// A long-running operation started/finished.
    Busy(bool),
}
