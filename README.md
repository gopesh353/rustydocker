<p align="center">
  <img src="assets/rustydocker-appicon.svg" width="128" height="128" alt="RustyDocker Logo">
</p>

<h1 align="center">RustyDocker</h1>

<p align="center">
  <strong>A blazing fast, minimalist desktop UI for Docker built in pure Rust with GPUI.</strong>
</p>

<p align="center">
  <a href="https://github.com/gopesh353/rustydocker"><img src="https://shields.io/badge/-Rust-3776AB?style=flat&logo=rust" alt="Rust 2024"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/backend-Wayland%20%7C%20X11-purple.svg" alt="Wayland and X11">
  <img src="https://img.shields.io/badge/binary-12%20MB%20standalone-emerald.svg" alt="Binary Size">
</p>

---

## Overview

**RustyDocker** brings the simplicity and speed of [lazydocker](https://github.com/jesseduffield/lazydocker) into a native, high-performance desktop application powered by [GPUI Kit](https://gpui-kit.com) and [bollard](https://github.com/fussybeaver/bollard).

Designed for developers who want instant responsiveness, low memory overhead, and smooth real-time telemetry without heavy Electron bloat — and for anyone opening Docker for the first time.

### Highlights

- **⚡ Blazing Fast & Lightweight**: 12 MB standalone release binary, sub-second startup, ~0-1% idle CPU.
- **🖱️ Mouse-First Interface**: Every action is a labelled button. Nothing to memorise, no keyboard shortcuts required.
- **◼️ Monochrome Deep-Dark Theme**: Strictly black, white and grey, with colour reserved for small running / paused / stopped dots.
- **📦 Complete Docker Ecosystem**: First-class support for Containers, Docker Compose projects, Images, Volumes, and Networks.
- **📜 Live Log Streaming**: Low-latency, non-blocking log tailing with auto-follow, search, and buffer virtualization.
- **📊 Real-time Telemetry**: Dynamic CPU and memory sparkline monitors updated via Docker daemon stats streams.
- **🔍 Search as You Type**: Filter lists instantly across names, IDs, image tags, and drivers.
- **🧹 One-Click Clean-Up**: Remove selected items or prune unused images, volumes, and networks from visible buttons.
- **⚙️ In-App Settings**: Adjust refresh speed and stopped-container visibility, then save, from the Settings button.
- **🛡️ Safety-First Design**: Confirmation guards for destructive actions; zero guessing of compose working directories.

---

## Installation

### Download from GitHub Releases

Pre-built, standalone AppImages are published automatically on the
[Releases page](https://github.com/gopesh353/rustydocker/releases) for every version tag:

```bash
# Download the latest AppImage and run it
chmod +x RustyDocker-x86_64.AppImage
./RustyDocker-x86_64.AppImage
```

Each release ships the AppImage plus a `SHA256SUMS` file for verification.

### Standalone AppImage

Run RustyDocker directly on any modern Linux distribution without installation:

```bash
# Build the AppImage
./scripts/build-appimage.sh

# Run directly (or double click in file manager)
./dist/RustyDocker-x86_64.AppImage
```

### Quick Install Script

Build the release binary (if not already built) and install it, along with the desktop launcher and high-resolution icons, to `~/.local`:

```bash
git clone https://github.com/gopesh353/rustydocker.git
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
- Rust 1.95+ (stable; 2024 edition)
- Standard development packages (on Fedora/RHEL: `libxkbcommon-devel libX11-devel libxcb-devel`; on Ubuntu/Debian: `libxkbcommon-dev libx11-dev libxcb1-dev libssl-dev`)
- Docker daemon running and accessible (or user in `docker` group)

```bash
git clone https://github.com/gopesh353/rustydocker.git
cd rustydocker
cargo build --release
```

The optimized binary will be produced at:
```bash
./target/release/rustydocker
```

## Architecture

RustyDocker is split into three clean crates:

```text
rustydocker/
├── crates/
│   ├── docker-core/   # Async Docker client (bollard), background worker, channel actors
│   ├── ui-kit/        # Reusable widgets (sparklines, tables, overlays, theme)
│   └── app/           # Main GPUI Kit desktop application & view controllers
├── assets/            # SVG icons and logos
├── docs/              # In-depth guides and the mouse-first UI guide
└── scripts/           # CI gates, e2e test harnesses, and screenshot capture tooling
```

### Design Principles

1. **Decoupled Engine & Render Loop**: The GUI render loop never blocks on Docker network/socket calls. A background tokio worker manages streaming logs, statistics, and async calls over typed message channels.
2. **Buffer Virtualization**: Large log buffers and container lists are rendered using virtualized layout to guarantee steady 60 FPS even under heavy logging.
3. **GPU-Accelerated Minimalist UI**: Built on `gpui-kit` (GPUI) with a custom monochrome hairline design system; Wayland/X11 on Linux, macOS, and Windows; a Vulkan driver is required.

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

Released under the [MIT license](LICENSE-MIT).
