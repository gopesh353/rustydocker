#!/usr/bin/env bash
set -euo pipefail

appimage="$(realpath "$1")"
version="${2:-}"
help="$("$appimage" --appimage-extract-and-run --help)"
printf '%s\n' "$help"
if [[ -n "$version" ]]; then
  grep -Fx "rustydocker $version" <<< "$help"
else
  grep -Eq '^rustydocker [0-9]+\.[0-9]+\.[0-9]+' <<< "$help"
fi

# Use a private config and socket and a virtual X11 display with Mesa lavapipe.
xvfb-run -a -s '-screen 0 1280x800x24' bash -euo pipefail -c '
  smoke_dir="$(mktemp -d)"
  pid=
  cleanup() {
    if [[ -n "$pid" ]]; then
      kill -- "-$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
    rm -rf "$smoke_dir"
  }
  trap cleanup EXIT

  shopt -s nullglob
  drivers=(/usr/share/vulkan/icd.d/lvp_icd*.json)
  if (( ${#drivers[@]} == 0 )); then
    echo "Mesa lavapipe is required for the AppImage GUI smoke test." >&2
    exit 1
  fi
  export VK_ICD_FILENAMES="${drivers[0]}"
  unset WAYLAND_DISPLAY
  export TMPDIR="$smoke_dir"
  export XDG_RUNTIME_DIR="$smoke_dir/runtime"
  mkdir -m 700 "$XDG_RUNTIME_DIR"

  setsid "$1" --appimage-extract-and-run --config "$smoke_dir/config.toml" --socket "$smoke_dir/docker.sock" > "$smoke_dir/app.log" 2>&1 &
  pid=$!
  for _ in {1..60}; do
    if ! kill -0 "$pid" 2>/dev/null; then
      break
    fi
    if xdotool search --onlyvisible --class "^rustydocker$" >/dev/null 2>&1; then
      echo "RustyDocker opened a visible window."
      exit 0
    fi
    sleep 0.5
  done

  echo "RustyDocker did not open a visible window." >&2
  cat "$smoke_dir/app.log" >&2
  exit 1
' bash "$appimage"
