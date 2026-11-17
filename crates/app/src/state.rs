//! Shared UI state. Views own their own selection/scroll state; everything the
//! Docker service feeds lives here.
//!
//! OWNER: worker W2, with additive changes coordinated through the coordinator.

use std::collections::VecDeque;
use std::time::Instant;

use docker_core::{
    ComposeProject, ContainerStats, ContainerSummary, ImageSummary, LogBuffer, NetworkSummary,
    Panel, Request, StatsPoint, VolumeSummary,
};

use crate::config::Config;

pub struct AppState {
    pub containers: Vec<ContainerSummary>,
    pub images: Vec<ImageSummary>,
    pub volumes: Vec<VolumeSummary>,
    pub networks: Vec<NetworkSummary>,
    pub projects: Vec<ComposeProject>,

    pub active: Panel,
    pub filter: String,
    pub show_stopped: bool,
    /// The `/` key asks the next drawn list to focus its filter box.
    pub focus_filter: bool,

    pub engine: Option<String>,
    pub busy: bool,
    pub error: Option<String>,
    pub toast: Option<Toast>,
    /// Container the next containers-panel frame should select (set when a
    /// project action jumps to that container's logs).
    pub pending_container: Option<String>,
    /// Up to three recent toasts, newest last.
    pub toasts: Vec<Toast>,
    pub confirm: Option<Confirm>,
    pub show_help: bool,
    pub bulk_menu: bool,
    pub custom_menu: bool,
    pub show_config: bool,
    pub screen_mode: ScreenMode,

    pub logs: LogBuffer,
    pub logs_follow: bool,
    pub logs_search: String,
    pub stats: Option<ContainerStats>,
    pub stats_container: Option<String>,
    pub stats_history: VecDeque<StatsPoint>,
    pub inspect: Option<InspectView>,
    pub inspect_search: String,
    pub layers: Option<LayersView>,

    pub config: Config,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self {
            containers: Vec::new(),
            images: Vec::new(),
            volumes: Vec::new(),
            networks: Vec::new(),
            projects: Vec::new(),
            active: Panel::Containers,
            filter: String::new(),
            show_stopped: config.show_stopped,
            focus_filter: false,
            engine: None,
            busy: false,
            error: None,
            toast: None,
            pending_container: None,
            toasts: Vec::new(),
            confirm: None,
            show_help: false,
            bulk_menu: false,
            custom_menu: false,
            show_config: false,
            screen_mode: ScreenMode::default(),
            logs: LogBuffer::new(50_000),
            logs_follow: true,
            logs_search: String::new(),
            stats: None,
            stats_container: None,
            stats_history: VecDeque::with_capacity(120),
            inspect: None,
            inspect_search: String::new(),
            layers: None,
            config,
        }
    }

    pub fn selected_container(&self, id: &str) -> Option<&ContainerSummary> {
        self.containers.iter().find(|c| c.id == id)
    }

    pub fn running_count(&self) -> usize {
        self.containers
            .iter()
            .filter(|c| c.state.is_running())
            .count()
    }

    /// Record a toast both as the status-bar line and in the small stack.
    pub fn push_toast(&mut self, toast: Toast) {
        self.toast = Some(toast.clone());
        self.toasts.push(toast);
        while self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    /// Drop toasts past their lifetime. Errors linger twice as long.
    pub fn expire_toasts(&mut self) {
        self.toasts
            .retain(|toast| toast.at.elapsed() < toast.lifetime());
        if self
            .toast
            .as_ref()
            .is_some_and(|toast| toast.at.elapsed() >= toast.lifetime())
        {
            self.toast = None;
        }
    }
}

/// How much of the window the resource list takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenMode {
    /// List plus main pane.
    #[default]
    Normal,
    /// Narrower list, more room for the detail pane.
    Half,
    /// Main pane only.
    Full,
}

impl ScreenMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Half => "half",
            Self::Full => "full",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Normal => Self::Half,
            Self::Half => Self::Full,
            Self::Full => Self::Normal,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Normal => Self::Full,
            Self::Half => Self::Normal,
            Self::Full => Self::Half,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub error: bool,
    pub at: Instant,
}

impl Toast {
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: false,
            at: Instant::now(),
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: true,
            at: Instant::now(),
        }
    }

    /// Errors stay on screen longer than confirmations.
    pub fn lifetime(&self) -> std::time::Duration {
        if self.error {
            std::time::Duration::from_secs(8)
        } else {
            std::time::Duration::from_secs(4)
        }
    }
}

pub struct Confirm {
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub request: Request,
}

pub struct InspectView {
    pub title: String,
    pub json: String,
}

pub struct LayersView {
    pub image: String,
    pub layers: Vec<docker_core::ImageLayer>,
}
