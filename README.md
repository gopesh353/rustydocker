<p align="center">
  <img src="assets/rustydocker-appicon.svg" width="128" height="128" alt="RustyDocker logo">
</p>

<h1 align="center">RustyDocker</h1>

<p align="center">A mouse-first Docker desktop app built with Rust and GPUI Kit.</p>

RustyDocker manages containers, projects, images, volumes, and networks from
a Linux desktop on Wayland or X11. It uses [GPUI Kit](https://gpui-kit.com) for
the interface and [bollard](https://github.com/fussybeaver/bollard) to connect
to Docker. It was inspired by [lazydocker](https://github.com/jesseduffield/lazydocker).

- Start and stop containers, search their live logs, inspect their configuration,
  and view CPU and memory stats. **Open terminal** opens a shell inside the selected
  container.
- Use **Add project folder…** to save a folder containing a Compose file or
  Dockerfile. Dockerfile projects let you configure ports, environment variables,
  and mounts before building and running.
- Use **Clean up** to preview the items Docker can remove. Review the list
  before confirming.

## Install on Linux

Download `RustyDocker-x86_64.AppImage` and `SHA256SUMS` from the same
[GitHub release](https://github.com/gopesh353/rustydocker/releases). Run these
commands in the download directory.

```bash
sha256sum -c SHA256SUMS
chmod +x RustyDocker-x86_64.AppImage
./RustyDocker-x86_64.AppImage
```

If your system cannot mount AppImages with FUSE, run
`./RustyDocker-x86_64.AppImage --appimage-extract-and-run`. RustyDocker uses
the host's graphics driver and desktop libraries. [AppImage FUSE troubleshooting](https://docs.appimage.org/user-guide/troubleshooting/fuse.html)

### Connect to Docker

- **Container management, logs, stats, and cleanup** require access to a running
  Docker Engine. If the app cannot connect, check that Docker is running and
  click **Retry**. Use `--socket /path/to/docker.sock` for a custom local socket.
- **Open terminal** and saved commands require the Docker CLI. The container
  needs a `sh` executable.
- **Compose projects** require the Docker Compose plugin (`docker compose`).
  **Dockerfile projects** require Docker Buildx (`docker buildx`).

On the empty Containers screen, click **Run example** to download and start a
small website. When it starts, click **Open in browser** to view it locally.
Click **Stop** when you’re done. [RustyDocker usage guide](docs/keymap.md)

## Build from source

Use Rust stable 1.95 or newer. On Ubuntu or Debian, install the GPUI build
dependencies.

```bash
sudo apt-get update
sudo apt-get install -y clang curl libfontconfig1-dev libfreetype6-dev \
  libssl-dev libwayland-dev libx11-xcb-dev libxcb1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libzstd-dev pkg-config

git clone https://github.com/gopesh353/rustydocker.git
cd rustydocker
cargo build --locked --release -p rustydocker
./target/release/rustydocker
```

Set up a working Vulkan driver for your desktop. On Ubuntu, Mesa provides
`mesa-vulkan-drivers` for supported Mesa hardware and software rendering.

### Build an AppImage or install locally

Run `./scripts/build-appimage.sh` to build an AppImage for your Linux host
(`x86_64` or `aarch64`). The file is written to `dist/`. GitHub Releases
provides the x86-64 build.

Run `./install.sh` to install the release binary, desktop launcher, and
icons under `~/.local`. Use `./install.sh --build` to rebuild an existing
release binary after updating the source. For a system-wide install, build
as your user first, then run `sudo ./install.sh --prefix /usr/local`.
Run `./install.sh --uninstall` with the same prefix to remove the installation.

## Development

| Crate | Responsibility |
| --- | --- |
| `docker-core` | Docker Engine connection, background requests, logs, stats, and project operations |
| `ui-kit` | Shared GPUI widgets, theme, and assets |
| `app` | Window, navigation, Docker views, and in-app terminal |

```bash
./scripts/check.sh
./scripts/e2e-docker.sh
```

The first script checks formatting, runs Clippy, and runs unit tests. The
second uses a live Docker daemon, Compose, and Buildx to test disposable
fixtures. [Developer API notes](docs/api-notes.md)

The [Release workflow](.github/workflows/release.yml) builds and smoke-tests
the x86-64 AppImage. A manual run produces a workflow artifact. A pushed
`v*` tag matching the workspace version publishes the verified AppImage
and checksum on GitHub Releases.

## License

See [LICENSE-MIT](LICENSE-MIT). The bundled fonts include their license files
in [assets/fonts](assets/fonts).
