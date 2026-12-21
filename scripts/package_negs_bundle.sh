#!/usr/bin/env bash
# Build self-contained Linux bundle; direct binary launch stays valid.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=${1:-$HOME/Downloads/Negs-app}
replace=${2:-}
if [[ "$replace" == --replace ]]; then
  case "$out" in
    */bin/Negs-direct|*/bin/Negs-direct/) rm -rf -- "$out" ;;
    *) echo "refusing replace outside bin/Negs-direct: $out" >&2; exit 2 ;;
  esac
fi
if [[ -e "$out" ]]; then
  echo "refusing existing bundle: $out" >&2
  exit 1
fi
mkdir -p "$out/data"
cp "$root/app/target/release/Negs" "$out/Negs.core"
cp "$root/target/release/spektrafilm-native" "$out/spektrafilm-native"
cp "$root/target/release/spektrafilm" "$out/spektrafilm-worker"
cp -a "$root/data/." "$out/data/"
cp "$root/scripts/negs-export-bridge" "$out/spektrafilm"
gcc -O2 -Wall -Wextra "$root/scripts/negs_bundle_launcher.c" -o "$out/Negs"
cp "$out/Negs" "$out/Negs.bin"
cp "$out/Negs" "$out/Negs.runtime"
cat >"$out/launch-negs.sh" <<'LAUNCHER'
#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
profile=${NEGS_PROFILE_DIR:-${TMPDIR:-/tmp}/negs-bundle-profile}
mkdir -p "$profile"
raw=${1:-}
if [[ -z "$raw" ]]; then raw=$(find "${HOME}/Pictures/PIC Imports" -maxdepth 2 -type f \( -iname '*.cr3' -o -iname '*.cr2' -o -iname '*.nef' -o -iname '*.arw' -o -iname '*.dng' \) -print -quit 2>/dev/null || true); fi
export NEGS_PROFILE_DIR="$profile" NEGS_ALLOW_MULTIPLE=1 NEGS_BUNDLE_ROOT="$root" SPEKTRAFILM_ROOT="$root" SPEKTRAFILM_DATA_DIR="$root/data" SPEKTRAFILM_F32_CLI="$root/spektrafilm" SPEKTRAFILM_BACKEND=wgpu SPEKTRAFILM_REQUIRE_GPU=1
exec "$root/Negs.bin" ${raw:+"$raw"}
LAUNCHER
chmod +x "$out/Negs" "$out/launch-negs.sh" "$out/Negs.bin" "$out/Negs.runtime" "$out/Negs.core" "$out/spektrafilm-native" "$out/spektrafilm-worker" "$out/spektrafilm"
echo "packaged $out"
