//! Domain model, request/event contracts and the Docker service handle.

mod cleanup;
pub mod client;
pub mod command;
pub mod compose;
pub mod containers;
pub mod error;
mod example;
pub mod images;
pub mod logs;
pub mod networks;
mod project;
pub mod stats;
pub mod types;
pub mod volumes;

pub use client::{ServiceHandle, docker_host, spawn};
pub use command::{
    CleanupItem, ComposeAction, ContainerAction, Event, ImageAction, InspectTarget, NetworkAction,
    PruneKind, Request, VolumeAction, Wake,
};
pub use error::DockerError;
pub use project::{
    BindMount, PROJECT_LABEL, ProjectFolder, ProjectKind, RunEnvironment, RunPort, RunSettings,
};
pub use types::{
    ComposeProject, ComposeService, ContainerState, ContainerStats, ContainerSummary, ImageLayer,
    ImageSummary, LogBuffer, LogLine, LogOptions, LogStream, NetworkSummary, Panel, PortBinding,
    StatsPoint, VolumeSummary,
};
