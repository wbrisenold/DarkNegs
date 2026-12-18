#!/usr/bin/env bash
# Build self-contained AppImage from fresh release artifacts.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=${1:-$root/dist/Negs-x86_64.AppImage}
tool=${APPIMAGETOOL:-$root/.cache/appimagetool-x86_64.AppImage}
appdir=$(mktemp -d "${TMPDIR:-/tmp}/negs-appdir.XXXXXX")
trap 'rm -rf "$appdir"' EXIT
mkdir -p "$appdir/usr/bin" "$appdir/data"

test -x "$root/app/target/release/Negs"
test -x "$root/target/release/spektrafilm-native"
test -x "$root/target/release/spektrafilm"
test -x "$tool" || { echo "missing appimagetool: $tool" >&2; exit 1; }

cp "$root/app/target/release/Negs" "$appdir/usr/bin/Negs.bin"
cp "$root/target/release/spektrafilm-native" "$appdir/usr/bin/spektrafilm-native"
cp "$root/target/release/spektrafilm" "$appdir/usr/bin/spektrafilm-worker"
cp "$root/scripts/negs-export-bridge" "$appdir/usr/bin/spektrafilm"
cp -a "$root/data/." "$appdir/data/"
cat >"$appdir/usr/bin/Negs" <<'LAUNCHER'
#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
bundle_root=$(cd "$root/../.." && pwd)
export NEGS_PROFILE_DIR="${NEGS_PROFILE_DIR:-${TMPDIR:-/tmp}/negs-appimage-profile}"
export NEGS_ALLOW_MULTIPLE=1
export NEGS_BUNDLE_ROOT="$bundle_root"
export SPEKTRAFILM_ROOT="$bundle_root"
export SPEKTRAFILM_DATA_DIR="$bundle_root/data"
export SPEKTRAFILM_F32_CLI="$root/spektrafilm"
export SPEKTRAFILM_BACKEND=wgpu
export SPEKTRAFILM_REQUIRE_GPU=1
mkdir -p "$NEGS_PROFILE_DIR"
exec "$root/Negs.bin" "$@"
LAUNCHER
cat >"$appdir/AppRun" <<'APPRUN'
#!/usr/bin/env bash
exec "$(dirname "$0")/usr/bin/Negs" "$@"
APPRUN
cat >"$appdir/negs.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Negs
Exec=Negs
Categories=Graphics;Photography;
DESKTOP
chmod +x "$appdir/AppRun" "$appdir/usr/bin/Negs" "$appdir/usr/bin/Negs.bin" "$appdir/usr/bin/spektrafilm" "$appdir/usr/bin/spektrafilm-native" "$appdir/usr/bin/spektrafilm-worker"
chmod -R a+rX "$appdir"
mkdir -p "$(dirname "$out")"
"$tool" "$appdir" "$out"
if [[ "$out" != "$root/bin/Negs-x86_64.AppImage" ]]; then
  cp --preserve=mode,timestamps "$out" "$root/bin/Negs-x86_64.AppImage"
fi
echo "built $out"
