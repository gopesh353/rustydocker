#!/usr/bin/env bash
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root_dir"

arch="$(uname -m)"
tool_version=1.9.1
runtime_version=20251108
case "$arch" in
  x86_64)
    tool_sha=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    runtime_sha=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    ;;
  aarch64)
    tool_sha=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    runtime_sha=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
    ;;
  *)
    echo "AppImage packaging supports x86_64 and aarch64 Linux. Detected $arch." >&2
    exit 1
    ;;
esac

output_dir="${APPIMAGE_OUTPUT_DIR:-$root_dir/dist}"
mkdir -p "$output_dir"
output_dir="$(cd "$output_dir" && pwd)"
package_name="RustyDocker-$arch.AppImage"
staging="$(mktemp -d "$output_dir/.rustydocker-appimage.XXXXXX")"
trap 'rm -rf "$staging"' EXIT

download() {
  local url="$1" path="$2" checksum="$3"
  curl --fail --silent --show-error --location --retry 3 --output "$path" "$url"
  printf '%s  %s\n' "$checksum" "$path" | sha256sum --check --status
}

echo "Downloading AppImage tooling for $arch"
tool="$staging/appimagetool.AppImage"
runtime="$staging/runtime"
download "https://github.com/AppImage/appimagetool/releases/download/$tool_version/appimagetool-$arch.AppImage" "$tool" "$tool_sha"
download "https://github.com/AppImage/type2-runtime/releases/download/$runtime_version/runtime-$arch" "$runtime" "$runtime_sha"
chmod +x "$tool"

export PATH="$HOME/.cargo/bin:$PATH"
cargo build --locked --release -p rustydocker
release_bin="${CARGO_TARGET_DIR:-$root_dir/target}/release/rustydocker"

appdir="$staging/RustyDocker.AppDir"
install -Dm755 "$release_bin" "$appdir/usr/bin/rustydocker"
install -Dm644 rustydocker.desktop "$appdir/usr/share/applications/rustydocker.desktop"
install -Dm644 assets/rustydocker.appdata.xml "$appdir/usr/share/metainfo/rustydocker.appdata.xml"
install -Dm644 assets/rustydocker-appicon.svg "$appdir/usr/share/icons/hicolor/scalable/apps/rustydocker.svg"
install -Dm644 assets/rustydocker.svg "$appdir/usr/share/icons/hicolor/scalable/apps/rustydocker-symbolic.svg"
install -Dm644 assets/rustydocker.png "$appdir/usr/share/icons/hicolor/256x256/apps/rustydocker.png"
install -Dm644 LICENSE-MIT "$appdir/usr/share/licenses/rustydocker/LICENSE-MIT"
install -m644 assets/fonts/{Inter,JetBrainsMono}-OFL.txt "$appdir/usr/share/licenses/rustydocker/"

ln -s usr/share/applications/rustydocker.desktop "$appdir/rustydocker.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/rustydocker.svg "$appdir/rustydocker.svg"
ln -s usr/share/icons/hicolor/256x256/apps/rustydocker.png "$appdir/.DirIcon"

cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
set -e
APPDIR="$(dirname "$(readlink -f "$0")")"
export PATH="$APPDIR/usr/bin:$PATH"
export XDG_DATA_DIRS="$APPDIR/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "$APPDIR/usr/bin/rustydocker" "$@"
EOF
chmod +x "$appdir/AppRun"

ARCH="$arch" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --runtime-file "$runtime" -n "$appdir" "$staging/$package_name"
mv -f "$staging/$package_name" "$output_dir/$package_name"
printf 'Created %s\n' "$output_dir/$package_name"
