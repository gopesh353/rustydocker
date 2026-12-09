//! Shared UI state.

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

    pub engine: Option<String>,
    pub busy: bool,
    pub error: Option<String>,
    pub toasts: Vec<Toast>,

    pub confirm: Option<Confirm>,
    pub screen_mode: ScreenMode,
    pub mode: ui_kit::theme::Mode,

    // detail
    pub detail_tab: DetailTab,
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
        let mode = if config.theme.is_dark() {
            ui_kit::theme::Mode::Dark
        } else {
            ui_kit::theme::Mode::Light
        };
        Self {
            containers: Vec::new(),
            images: Vec::new(),
            volumes: Vec::new(),
            networks: Vec::new(),
            projects: Vec::new(),
            active: Panel::Containers,
            filter: String::new(),
            show_stopped: config.show_stopped,
            engine: None,
            busy: false,
            error: None,
            toasts: Vec::new(),
            confirm: None,
            screen_mode: ScreenMode::default(),
            mode,
            detail_tab: DetailTab::default(),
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

    #[allow(dead_code)]
    pub fn running_count(&self) -> usize {
        self.containers
            .iter()
            .filter(|c| c.state.is_running())
            .count()
    }

    pub fn push_toast(&mut self, toast: Toast) {
        self.toasts.push(toast);
        while self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    pub fn expire_toasts(&mut self) {
        self.toasts
            .retain(|toast| toast.at.elapsed() < toast.lifetime());
    }

    pub fn panel_len(&self, panel: Panel) -> usize {
        match panel {
            Panel::Projects => self.projects.len(),
            Panel::Containers => self.containers.len(),
            Panel::Images => self.images.len(),
            Panel::Volumes => self.volumes.len(),
            Panel::Networks => self.networks.len(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailTab {
    #[default]
    Logs,
    Stats,
    Inspect,
    Terminal,
}

impl DetailTab {
    pub const ALL: [DetailTab; 4] = [
        DetailTab::Logs,
        DetailTab::Stats,
        DetailTab::Inspect,
        DetailTab::Terminal,
    ];
    pub fn title(self) -> &'static str {
        match self {
            DetailTab::Logs => "logs",
            DetailTab::Stats => "stats",
            DetailTab::Inspect => "inspect",
            DetailTab::Terminal => "terminal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenMode {
    #[default]
    Normal,
    Half,
    Full,
}

impl ScreenMode {
    pub fn label(self) -> &'static str {
        match self {
            ScreenMode::Normal => "List and details",
            ScreenMode::Half => "Wide list",
            ScreenMode::Full => "Details only",
        }
    }
    pub fn next(self) -> Self {
        match self {
            ScreenMode::Normal => Self::Half,
            ScreenMode::Half => Self::Full,
            ScreenMode::Full => Self::Normal,
        }
    }
    pub fn prev(self) -> Self {
        match self {
            ScreenMode::Normal => Self::Full,
            ScreenMode::Half => Self::Normal,
            ScreenMode::Full => Self::Half,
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
