#!/usr/bin/env bash
# scripts/build-appimage.sh — Build a standalone Linux AppImage for RustyDocker
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

DIST_DIR="${ROOT_DIR}/dist"
APPDIR="${ROOT_DIR}/target/appimage/RustyDocker.AppDir"
OUTPUT_APPIMAGE="${DIST_DIR}/RustyDocker-x86_64.AppImage"

echo "==> Step 1: Building release binary..."
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release

RELEASE_BIN="${ROOT_DIR}/target/release/rustydocker"
if [[ ! -f "$RELEASE_BIN" ]]; then
  echo "Error: Release binary not found at $RELEASE_BIN" >&2
  exit 1
fi

echo "==> Step 2: Preparing AppDir structure..."
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin"
mkdir -p "$APPDIR/usr/share/applications"
mkdir -p "$APPDIR/usr/share/metainfo"
mkdir -p "$APPDIR/usr/share/icons/hicolor/scalable/apps"
mkdir -p "$APPDIR/usr/share/icons/hicolor/256x256/apps"
mkdir -p "$DIST_DIR"

# Install binary, desktop file, icon, and AppStream metadata
install -m 755 "$RELEASE_BIN" "$APPDIR/usr/bin/rustydocker"
install -m 644 "${ROOT_DIR}/rustydocker.desktop" "$APPDIR/usr/share/applications/rustydocker.desktop"
install -m 644 "${ROOT_DIR}/assets/rustydocker.appdata.xml" "$APPDIR/usr/share/metainfo/rustydocker.appdata.xml"
install -m 644 "${ROOT_DIR}/assets/rustydocker-appicon.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/rustydocker.svg"
install -m 644 "${ROOT_DIR}/assets/rustydocker.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/rustydocker-symbolic.svg"
if [[ -f "${ROOT_DIR}/assets/rustydocker.png" ]]; then
  install -m 644 "${ROOT_DIR}/assets/rustydocker.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/rustydocker.png"
fi

# AppImage root requirements
cp "${ROOT_DIR}/rustydocker.desktop" "$APPDIR/rustydocker.desktop"
cp "${ROOT_DIR}/assets/rustydocker-appicon.svg" "$APPDIR/rustydocker.svg"
if [[ -f "${ROOT_DIR}/assets/rustydocker.png" ]]; then
  cp "${ROOT_DIR}/assets/rustydocker.png" "$APPDIR/rustydocker.png"
  ln -sf "rustydocker.png" "$APPDIR/.DirIcon"
else
  ln -sf "rustydocker.svg" "$APPDIR/.DirIcon"
fi

# Create AppRun entrypoint
cat << 'EOF' > "$APPDIR/AppRun"
#!/bin/sh
set -e
HERE="$(dirname "$(readlink -f "${0}")")"
export PATH="${HERE}/usr/bin:${PATH}"
export LD_LIBRARY_PATH="${HERE}/usr/lib:${HERE}/usr/lib64:${LD_LIBRARY_PATH}"
export XDG_DATA_DIRS="${HERE}/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "${HERE}/usr/bin/rustydocker" "$@"
EOF
chmod +x "$APPDIR/AppRun"

echo "==> Step 3: Resolving appimagetool..."
APPIMAGETOOL=""
if command -v appimagetool >/dev/null 2>&1; then
  APPIMAGETOOL="$(command -v appimagetool)"
elif [[ -x "/tmp/appimage-build/appimagetool" ]]; then
  APPIMAGETOOL="/tmp/appimage-build/appimagetool"
else
  mkdir -p /tmp/appimage-build
  echo "Downloading appimagetool..."
  curl -sL -o /tmp/appimage-build/appimagetool "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x /tmp/appimage-build/appimagetool
  APPIMAGETOOL="/tmp/appimage-build/appimagetool"
fi

echo "==> Step 4: Generating AppImage using ${APPIMAGETOOL}..."
rm -f "$OUTPUT_APPIMAGE"

# Use ARCH=x86_64 and disable desktop integration prompt
export ARCH=x86_64
export NO_STRIP=1
"$APPIMAGETOOL" -n "$APPDIR" "$OUTPUT_APPIMAGE"

chmod +x "$OUTPUT_APPIMAGE"
echo "==> AppImage created successfully!"
ls -lh "$OUTPUT_APPIMAGE"
