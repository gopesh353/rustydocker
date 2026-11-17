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

    pub engine: Option<String>,
    pub busy: bool,
    pub error: Option<String>,
    pub toast: Option<Toast>,
    pub confirm: Option<Confirm>,
    pub show_help: bool,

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
            engine: None,
            busy: false,
            error: None,
            toast: None,
            confirm: None,
            show_help: false,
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
}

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
