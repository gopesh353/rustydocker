#!/usr/bin/env bash
# Capture a deterministic screenshot of the running app, with real daemon data.
# Uses the app's own framebuffer capture (RUSTYDOCKER_SCREENSHOT), so no external
# screenshot tool is needed.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

out="${1:-/tmp/opencode/rustydocker-shot.png}"
shift || true
mkdir -p "$(dirname "$out")"
rm -f "$out"

RUSTYDOCKER_SCREENSHOT="$out" timeout 90 cargo run -p rustydocker --quiet -- "$@" >/dev/null 2>&1 || true

if [[ ! -s "$out" ]]; then
  RUSTYDOCKER_SCREENSHOT="$out" WINIT_UNIX_BACKEND=x11 timeout 90 cargo run -p rustydocker --quiet >/dev/null 2>&1 || true
fi

if [[ ! -s "$out" ]] && command -v xvfb-run >/dev/null 2>&1; then
  RUSTYDOCKER_SCREENSHOT="$out" WAYLAND_DISPLAY= WINIT_UNIX_BACKEND=x11 xvfb-run -a timeout 90 cargo run -p rustydocker --quiet >/dev/null 2>&1 || true
fi

[[ -s "$out" ]] || { echo "screenshot failed on both Wayland and X11" >&2; exit 1; }
echo "$out"
