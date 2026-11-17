<div align="center">
  <img src="assets/rustydocker.svg" width="128" height="128" alt="RustyDocker Logo">
  <h1>RustyDocker</h1>
  <p><strong>A blazing fast, minimalist desktop UI for Docker and Docker Compose built in pure Rust with egui.</strong></p>

  <p>
    <a href="https://github.com/rustydocker/rustydocker"><img src="https://img.shields.io/badge/rust-2024%20edition-orange.svg" alt="Rust 2024"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue.svg" alt="License"></a>
    <img src="https://img.shields.io/badge/backend-Wayland%20%7C%20X11-purple.svg" alt="Wayland and X11">
    <img src="https://img.shields.io/badge/binary-12%20MB%20standalone-emerald.svg" alt="Binary Size">
  </p>
</div>

---

## Overview

**RustyDocker** brings the beloved keyboard-first simplicity and speed of [lazydocker](https://github.com/jesseduffield/lazydocker) into a native, high-performance desktop application powered by [egui](https://github.com/emilk/egui) and [bollard](https://github.com/fussybeaver/bollard).

Designed for developers who want instant responsiveness, low memory overhead, and smooth real-time telemetry without heavy Electron bloat.

### Highlights

- **⚡ Blazing Fast & Lightweight**: 12 MB standalone release binary, sub-second startup, ~0-1% idle CPU.
- **⌨️ Keyboard-First Workflow**: Full Vim-style bindings (`j`/`k`, `g`/`G`, `1`..`5`), contextual shortcuts, and instant help overlay (`?`).
- **📦 Complete Docker Ecosystem**: First-class support for Containers, Docker Compose projects, Images, Volumes, and Networks.
- **📜 Live Log Streaming**: Low-latency, non-blocking log tailing with auto-follow, search, and buffer virtualization.
- **📊 Real-time Telemetry**: Dynamic CPU and memory sparkline monitors updated via Docker daemon stats streams.
- **🔍 Fuzzy Filtering**: Press `/` to filter lists instantly across names, IDs, image tags, and drivers.
- **🧹 Bulk Operations**: Clean up stopped containers, dangling images, unused volumes, and networks with a single keystroke (`b`).
- **⚙️ In-App Configuration**: View and edit configuration (`~/.config/rustydocker/config.toml`) directly from the UI (`F2`).
- **🛡️ Safety-First Design**: Confirmation guards for destructive actions; zero guessing of compose working directories.

---

## Screenshots

<div align="center">
  <h3>Containers & Real-time Logs</h3>
  <img src="docs/screenshots/containers.png" alt="RustyDocker Containers and Logs" width="90%">
  <br><br>

  <h3>Live CPU & Memory Stats</h3>
  <img src="docs/screenshots/stats.png" alt="RustyDocker Live Stats" width="90%">
  <br><br>

  <h3>Container Inspection</h3>
  <img src="docs/screenshots/inspect.png" alt="RustyDocker Inspect" width="90%">
</div>

<details>
<summary><strong>View More Screenshots (Images, Volumes, Networks, Projects, Overlays)</strong></summary>

<br>

#### Docker Compose Projects
<img src="docs/screenshots/projects.png" alt="Compose Projects" width="85%">

#### Images & Layer History
<img src="docs/screenshots/images.png" alt="Images" width="85%">

#### Volumes & Mountpoints
<img src="docs/screenshots/volumes.png" alt="Volumes" width="85%">

#### Networks & IPAM Details
<img src="docs/screenshots/networks.png" alt="Networks" width="85%">

#### Contextual Help Overlay (`?`)
<img src="docs/screenshots/help.png" alt="Help Overlay" width="85%">

#### Bulk Prune Menu (`b`)
<img src="docs/screenshots/bulk.png" alt="Bulk Menu" width="85%">

#### In-App Configuration Editor (`F2`)
<img src="docs/screenshots/config.png" alt="Config Editor" width="85%">

</details>

---

## Installation

### Standalone AppImage

Run RustyDocker directly on any modern Linux distribution without installation:

```bash
# Build the AppImage
./scripts/build-appimage.sh

# Run directly (or double click in file manager)
./dist/RustyDocker-x86_64.AppImage
```

### Quick Install Script

Install the pre-compiled binary, desktop launcher, and high-resolution icons to `~/.local`:

```bash
git clone https://github.com/rustydocker/rustydocker.git
cd rustydocker
./install.sh
```

To install system-wide (requires sudo):
```bash
sudo ./install.sh --prefix /usr/local
```

To uninstall:
```bash
./install.sh --uninstall
```

### Build from Source

#### Prerequisites
- Rust 1.88+ (2024 edition)
- Standard development packages (on Fedora/RHEL: `libxkbcommon-devel libX11-devel libxcb-devel`; on Ubuntu/Debian: `libxkbcommon-dev libx11-dev libxcb1-dev libssl-dev`)
- Docker daemon running and accessible (or user in `docker` group)

```bash
git clone https://github.com/rustydocker/rustydocker.git
cd rustydocker
cargo build --release
```

The optimized binary will be produced at:
```bash
./target/release/rustydocker
```

---

## Usage

Launch RustyDocker directly from your application launcher or terminal:

```bash
# Launch with default Docker socket
rustydocker

# Specify custom socket (e.g. rootless Docker, Podman, or remote socket)
rustydocker --socket /var/run/docker.sock
rustydocker --socket /run/user/1000/podman/podman.sock

# Custom refresh interval (in ms)
rustydocker --refresh-ms 2000

# Specify custom configuration file
rustydocker --config ~/.config/rustydocker/custom.toml
```

### CLI Flags

| Flag | Description |
| :--- | :--- |
| `--socket <PATH>` | Path to Docker UNIX domain socket (default: `DOCKER_HOST` or `/var/run/docker.sock`) |
| `--config <PATH>` | Path to TOML configuration file (default: `~/.config/rustydocker/config.toml`) |
| `--refresh-ms <MS>` | Polling refresh interval for resource lists in milliseconds (default: `1000`) |
| `-h, --help` | Print help information |

---

## Keybindings Quick Reference

For full keymap reference, see [docs/keymap.md](docs/keymap.md).

| Key | Action |
| :--- | :--- |
| `1` .. `5` | Switch panel: **Projects**, **Containers**, **Images**, **Volumes**, **Networks** |
| `Tab` / `[` / `]` | Cycle or step through panels |
| `j` / `k` (or arrows) | Navigate item list |
| `/` | Instant fuzzy filter across items |
| `m` | Switch to **Logs** tab |
| `i` | Switch to **Inspect** tab |
| `s` | Start / Stop container |
| `r` | Restart container / service |
| `p` | Pause / Unpause container |
| `d` | Remove selected resource (with confirmation) |
| `E` | Open interactive shell in terminal |
| `w` | Open first published container port in web browser |
| `b` | Open bulk prune menu |
| `c` | Open custom command runner |
| `F2` | Open configuration editor |
| `?` | Toggle help overlay |
| `q` | Quit |

---

## Configuration

RustyDocker creates an editable configuration file at `~/.config/rustydocker/config.toml`:

```toml
# General settings
theme = "dark"
refresh_ms = 1000
show_stopped_containers = true

# Custom actions mapped to containers
[[custom_commands]]
name = "Ping Gateway"
command = "ping -c 3 172.17.0.1"

[[custom_commands]]
name = "Disk Usage"
command = "df -h"
```

You can modify settings inside RustyDocker at any time by pressing `F2`. Changes are applied immediately.

---

## Architecture

RustyDocker is split into three clean crates:

```text
rustydocker/
├── crates/
│   ├── docker-core/   # Async Docker client (bollard), background worker, channel actors
│   ├── ui-kit/        # Reusable widgets (sparklines, tables, overlays, theme)
│   └── app/           # Main egui/eframe desktop application & view controllers
├── assets/            # SVG icons and logos
├── docs/              # In-depth guides, keymap, and screenshots
└── scripts/           # CI gates, e2e test harnesses, and automated screenshot capture
```

### Design Principles

1. **Decoupled Engine & Render Loop**: The GUI render loop never blocks on Docker network/socket calls. A background tokio worker manages streaming logs, statistics, and async calls over typed message channels.
2. **Buffer Virtualization**: Large log buffers and container lists are rendered using virtualized layout to guarantee steady 60 FPS even under heavy logging.
3. **Pure Rust Immediate-Mode**: Built directly on `egui` and `eframe` with the Glow hardware-accelerated OpenGL/WebGL renderer for wide compatibility across Wayland and X11 on Linux, macOS, and Windows.

---

## Verification & Testing

RustyDocker comes with a rigorous test suite including 11 live end-to-end integration tests hitting the local Docker daemon:

```bash
# Run the complete formatting, clippy, and unit test gate
./scripts/check.sh

# Run end-to-end integration tests against live Docker daemon
./scripts/e2e-docker.sh
```

The e2e suite creates isolated scratch fixtures with prefix isolation (`rustydocker-e2e-*`) and guarantees strict cleanup of all test containers, networks, and volumes upon completion.

---

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](http://www.apache.org/licenses/LICENSE-2.0))
- MIT license ([LICENSE-MIT](http://opensource.org/licenses/MIT))

at your option.
