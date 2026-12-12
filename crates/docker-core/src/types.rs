//! rustydocker domain model.
//!
//! OWNER: Phase 0 (contracts are frozen). Workers may add fields with
//! `#[non_exhaustive]`-style discipline: additive only, never rename or remove.
//! Every type here is UI-agnostic so `docker-core` can be tested headless.

use std::collections::BTreeMap;
use std::collections::VecDeque;

/// Which resource panel is active. Mirrors lazydocker's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Panel {
    Projects,
    Containers,
    Images,
    Volumes,
    Networks,
}

impl Panel {
    pub const ALL: [Panel; 5] = [
        Panel::Projects,
        Panel::Containers,
        Panel::Images,
        Panel::Volumes,
        Panel::Networks,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Panel::Projects => "Projects",
            Panel::Containers => "Containers",
            Panel::Images => "Images",
            Panel::Volumes => "Volumes",
            Panel::Networks => "Networks",
        }
    }

    /// lazydocker-compatible number key (1..=5).
    pub fn shortcut(self) -> char {
        match self {
            Panel::Projects => '1',
            Panel::Containers => '2',
            Panel::Images => '3',
            Panel::Volumes => '4',
            Panel::Networks => '5',
        }
    }

    pub fn index(self) -> usize {
        Panel::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerState {
    Created,
    Running,
    Paused,
    Restarting,
    Exited,
    Removing,
    Dead,
    Stopping,
    Unknown,
}

impl ContainerState {
    pub fn from_api(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "created" => Self::Created,
            "running" => Self::Running,
            "paused" => Self::Paused,
            "restarting" => Self::Restarting,
            "exited" => Self::Exited,
            "removing" => Self::Removing,
            "dead" => Self::Dead,
            "stopping" => Self::Stopping,
            _ => Self::Unknown,
        }
    }

    pub fn is_running(self) -> bool {
        matches!(self, Self::Running | Self::Paused | Self::Restarting)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Restarting => "restarting",
            Self::Exited => "exited",
            Self::Removing => "removing",
            Self::Dead => "dead",
            Self::Stopping => "stopping",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortBinding {
    pub host_ip: Option<String>,
    pub host_port: Option<u16>,
    pub container_port: u16,
    pub protocol: String,
}

impl PortBinding {
    /// `8080->80/tcp` or `80/tcp` when unpublished.
    pub fn display(&self) -> String {
        match self.host_port {
            Some(host) => format!("{host}->{}/{}", self.container_port, self.protocol),
            None => format!("{}/{}", self.container_port, self.protocol),
        }
    }

    /// Address for a port published on the Docker host.
    pub fn published_address(&self) -> Option<String> {
        let host = self.host_port?;
        let ip = self
            .host_ip
            .as_deref()
            .filter(|ip| !ip.is_empty() && *ip != "0.0.0.0" && *ip != "::")
            .unwrap_or("localhost");
        if ip.contains(':') {
            Some(format!("[{ip}]:{host}"))
        } else {
            Some(format!("{ip}:{host}"))
        }
    }

    /// Best-effort browser URL for a published TCP port.
    pub fn http_url(&self) -> Option<String> {
        if self.protocol != "tcp" {
            return None;
        }
        let address = self.published_address()?;
        let scheme = if self.container_port == 443 {
            "https"
        } else {
            "http"
        };
        Some(format!("{scheme}://{address}"))
    }
}

#[derive(Debug, Clone)]
pub struct ContainerSummary {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: ContainerState,
    /// Docker's human status string, e.g. "Up 2 hours (healthy)".
    pub status: String,
    /// Unix seconds.
    pub created: i64,
    pub ports: Vec<PortBinding>,
    pub labels: BTreeMap<String, String>,
    pub compose_project: Option<String>,
    pub compose_service: Option<String>,
}

impl ContainerSummary {
    pub fn short_id(&self) -> &str {
        let mut end = self.id.len().min(12);
        while end > 0 && !self.id.is_char_boundary(end) {
            end -= 1;
        }
        &self.id[..end]
    }

    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            self.short_id()
        } else {
            &self.name
        }
    }

    pub fn first_http_url(&self) -> Option<String> {
        self.ports.iter().find_map(PortBinding::http_url)
    }
}

#[derive(Debug, Clone)]
pub struct ImageSummary {
    pub id: String,
    /// Empty when untagged (dangling).
    pub tags: Vec<String>,
    pub size: i64,
    /// Unix seconds.
    pub created: i64,
    pub containers: i64,
}

impl ImageSummary {
    pub fn short_id(&self) -> &str {
        let id = self.id.trim_start_matches("sha256:");
        let mut end = id.len().min(12);
        while end > 0 && !id.is_char_boundary(end) {
            end -= 1;
        }
        &id[..end]
    }

    pub fn display_name(&self) -> &str {
        self.tags.first().map(String::as_str).unwrap_or("<none>")
    }

    pub fn is_dangling(&self) -> bool {
        self.tags.is_empty() || self.tags.iter().all(|t| t == "<none>:<none>")
    }
}

#[derive(Debug, Clone)]
pub struct VolumeSummary {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
    pub scope: Option<String>,
    pub created: Option<String>,
    /// Containers currently referencing the volume, when the daemon reports it.
    pub ref_count: Option<i64>,
    pub size: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct NetworkSummary {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub scope: String,
    pub internal: bool,
    pub subnets: Vec<String>,
    /// Gateways reported by IPAM (one per configured subnet).
    pub gateways: Vec<String>,
    /// `ipam.driver`, e.g. `default`.
    pub ipam_driver: Option<String>,
    /// Optional `ipam.config[].ip_range` entries.
    pub ip_ranges: Vec<String>,
    pub containers: usize,
    /// Names of containers attached to this network.
    pub connected: Vec<String>,
}

impl NetworkSummary {
    pub fn short_id(&self) -> &str {
        let mut end = self.id.len().min(12);
        while end > 0 && !self.id.is_char_boundary(end) {
            end -= 1;
        }
        &self.id[..end]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeService {
    pub name: String,
    pub container_id: Option<String>,
    pub state: ContainerState,
    pub image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeProject {
    pub name: String,
    pub working_dir: String,
    pub config_files: Vec<String>,
    pub services: Vec<ComposeService>,
}

#[derive(Debug, Clone)]
pub struct ImageLayer {
    pub id: String,
    /// Unix seconds.
    pub created: i64,
    pub created_by: String,
    pub size: i64,
    pub comment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone)]
pub struct LogLine {
    /// Unix nanoseconds, when the daemon supplied a timestamp.
    pub ts: Option<i64>,
    pub stream: LogStream,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct LogOptions {
    pub tail: usize,
    pub follow: bool,
    pub timestamps: bool,
    pub since: Option<i64>,
}

impl Default for LogOptions {
    fn default() -> Self {
        Self {
            tail: 200,
            follow: true,
            timestamps: true,
            since: None,
        }
    }
}

/// Bounded log ring buffer for one container. Kept immutable-ish so the UI can
/// hold it in app state and only append on events.
#[derive(Debug, Default)]
pub struct LogBuffer {
    container: Option<String>,
    lines: VecDeque<LogLine>,
    capacity: usize,
}

impl LogBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            container: None,
            lines: VecDeque::with_capacity(capacity.min(4096)),
            capacity: capacity.max(1),
        }
    }

    pub fn container(&self) -> Option<&str> {
        self.container.as_deref()
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn lines(&self) -> impl DoubleEndedIterator<Item = &LogLine> {
        self.lines.iter()
    }

    /// Random access for virtualized rendering (`ScrollArea::show_rows`).
    pub fn get(&self, index: usize) -> Option<&LogLine> {
        self.lines.get(index)
    }

    pub fn truncated(&self) -> bool {
        self.lines.len() >= self.capacity
    }

    /// Start a fresh buffer for a container. No-op if it is already current
    /// unless `force` is set.
    pub fn select(&mut self, container: &str, force: bool) {
        let same = self.container.as_deref() == Some(container);
        if same && !force {
            return;
        }
        self.container = Some(container.to_owned());
        self.lines.clear();
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn push_batch(&mut self, batch: Vec<LogLine>) {
        for line in batch {
            if self.lines.len() == self.capacity {
                self.lines.pop_front();
            }
            self.lines.push_back(line);
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ContainerStats {
    pub cpu_percent: f32,
    pub mem_used: u64,
    pub mem_limit: u64,
    pub mem_percent: f32,
    pub net_rx: u64,
    pub net_tx: u64,
    pub blk_read: u64,
    pub blk_write: u64,
    pub pids: u64,
}

/// One point in the rolling stats graph.
#[derive(Debug, Clone, Copy)]
pub struct StatsPoint {
    pub cpu_percent: f32,
    /// MiB per second-ish scaled bytes; the UI only plots the shape.
    pub mem_bytes: u64,
}
