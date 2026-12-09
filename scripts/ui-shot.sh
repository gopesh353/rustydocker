#!/usr/bin/env bash
# Capture a deterministic screenshot of the running app, with real daemon data.
# Optional QA seeds: RUSTYDOCKER_PANEL, RUSTYDOCKER_THEME=light|dark,
# RUSTYDOCKER_SELECT=1, RUSTYDOCKER_HELP=1, SHOT_DELAY.
# GPUI has no in-process framebuffer hook, so render under Xvfb and grab the
# root window with ImageMagick. Requires xvfb-run, imagemagick, and a Vulkan
# driver (mesa-vulkan-drivers provides lavapipe `lvp_icd.json`).
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

out="${1:-/tmp/opencode/rustydocker-shot.png}"
shift || true
mkdir -p "$(dirname "$out")"
rm -f "$out"

cargo build -p rustydocker --quiet

BIN="$PWD/target/debug/rustydocker"
OUT="$out" BIN="$BIN" xvfb-run -a -s "-screen 0 1280x800x24" bash -euo pipefail -c '
  export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json
  "$BIN" &
  pid=$!
  sleep "${SHOT_DELAY:-12}"
  import -window root -silent "$OUT"
  kill $pid 2>/dev/null || true
'

[[ -s "$out" ]] || { echo "screenshot failed" >&2; exit 1; }
echo "$out"
