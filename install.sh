#!/usr/bin/env bash
# install.sh — installer for RustyDocker
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT_DIR"

PREFIX="${PREFIX:-$HOME/.local}"
BIN_DIR="${PREFIX}/bin"
APP_DIR="${PREFIX}/share/applications"
ICON_DIR="${PREFIX}/share/icons/hicolor/scalable/apps"
ICON_DIR_256="${PREFIX}/share/icons/hicolor/256x256/apps"

usage() {
  cat <<EOF
RustyDocker Installer

Usage:
  ./install.sh [options]

Options:
  --prefix <path>   Set install prefix (default: $HOME/.local)
  --uninstall       Uninstall RustyDocker from prefix
  --build           Force release build even if target/release/rustydocker exists
  -h, --help        Show this help message

Environment:
  PREFIX            Alternative to --prefix
EOF
}

FORCE_BUILD=0
UNINSTALL=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix)
      PREFIX="$2"
      BIN_DIR="${PREFIX}/bin"
      APP_DIR="${PREFIX}/share/applications"
      ICON_DIR="${PREFIX}/share/icons/hicolor/scalable/apps"
      ICON_DIR_256="${PREFIX}/share/icons/hicolor/256x256/apps"
      shift 2
      ;;
    --uninstall)
      UNINSTALL=1
      shift
      ;;
    --build)
      FORCE_BUILD=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage
      exit 1
      ;;
  esac
done

if [[ "$UNINSTALL" -eq 1 ]]; then
  echo "==> Uninstalling RustyDocker from ${PREFIX}..."
  rm -f "${BIN_DIR}/rustydocker"
  rm -f "${APP_DIR}/rustydocker.desktop"
  rm -f "${ICON_DIR}/rustydocker.svg"
  rm -f "${ICON_DIR}/rustydocker-symbolic.svg"
  rm -f "${ICON_DIR_256}/rustydocker.png"
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${APP_DIR}" 2>/dev/null || true
  fi
  echo "==> RustyDocker uninstalled successfully."
  exit 0
fi

# Build release binary if missing or requested
TARGET_BIN="${ROOT_DIR}/target/release/rustydocker"
if [[ ! -f "$TARGET_BIN" || "$FORCE_BUILD" -eq 1 ]]; then
  echo "==> Building release binary..."
  export PATH="$HOME/.cargo/bin:$PATH"
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Error: cargo not found in PATH or ~/.cargo/bin" >&2
    exit 1
  fi
  cargo build --locked --release -p rustydocker
fi

echo "==> Installing RustyDocker to ${PREFIX}..."
mkdir -p "${BIN_DIR}" "${APP_DIR}" "${ICON_DIR}" "${ICON_DIR_256}"

install -m 755 "${TARGET_BIN}" "${BIN_DIR}/rustydocker"
install -m 644 "${ROOT_DIR}/rustydocker.desktop" "${APP_DIR}/rustydocker.desktop"
install -m 644 "${ROOT_DIR}/assets/rustydocker-appicon.svg" "${ICON_DIR}/rustydocker.svg"
install -m 644 "${ROOT_DIR}/assets/rustydocker.svg" "${ICON_DIR}/rustydocker-symbolic.svg"
install -m 644 "${ROOT_DIR}/assets/rustydocker.png" "${ICON_DIR_256}/rustydocker.png"

# Update desktop and icon databases if tools are present
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APP_DIR}" 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${PREFIX}/share/icons/hicolor" 2>/dev/null || true
fi

echo "==> RustyDocker installed successfully!"
echo "    Binary:  ${BIN_DIR}/rustydocker"
echo "    Desktop: ${APP_DIR}/rustydocker.desktop"
echo "    Icon:    ${ICON_DIR}/rustydocker.svg"

if [[ ":$PATH:" != *":${BIN_DIR}:"* ]]; then
  echo ""
  echo "Note: ${BIN_DIR} is not in your PATH. Consider adding it to your shell rc:"
  echo "    export PATH=\"${BIN_DIR}:\$PATH\""
fi

if ! command -v docker >/dev/null 2>&1; then
  echo "Warning: 'docker' CLI not found on host. Ensure Docker is installed and daemon is accessible."
elif ! docker info >/dev/null 2>&1; then
  echo "Notice: Docker daemon is currently unreachable without sudo/permissions."
  echo "Ensure your user is in the 'docker' group or specify socket via --socket."
fi
