//! Domain model, request/event contracts and the Docker service handle.

pub mod client;
pub mod command;
pub mod compose;
pub mod containers;
pub mod error;
pub mod images;
pub mod logs;
pub mod networks;
pub mod stats;
pub mod types;
pub mod volumes;

pub use client::{ServiceHandle, spawn};
pub use command::{
    ComposeAction, ContainerAction, Event, ImageAction, InspectTarget, NetworkAction, PruneKind,
    Request, VolumeAction, Wake,
};
pub use error::DockerError;
pub use types::{
    ComposeProject, ComposeService, ContainerState, ContainerStats, ContainerSummary, ImageLayer,
    ImageSummary, LogBuffer, LogLine, LogOptions, LogStream, NetworkSummary, Panel, PortBinding,
    StatsPoint, VolumeSummary,
};
