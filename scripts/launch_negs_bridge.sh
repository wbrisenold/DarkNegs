#!/usr/bin/env bash
# Launch Negs with checkout data and GPU export bridge.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
appimage="$root/bin/Negs-x86_64.AppImage"
[[ -x "$appimage" ]] || appimage="$root/dist/Negs-x86_64.AppImage"
profile=${NEGS_PROFILE_DIR:-${TMPDIR:-/tmp}/negs-user-profile}
mkdir -p "$profile"
raw=${1:-}
if [[ -z "$raw" ]]; then
  raw=$(find "${HOME}/Pictures/PIC Imports" -maxdepth 2 -type f \
    \( -iname '*.cr3' -o -iname '*.cr2' -o -iname '*.nef' -o -iname '*.arw' -o -iname '*.dng' \) \
    -print -quit 2>/dev/null || true)
fi

export NEGS_PROFILE_DIR="$profile"
export NEGS_ALLOW_MULTIPLE=1
export SPEKTRAFILM_ROOT="$root"
export SPEKTRAFILM_F32_CLI="$root/scripts/negs-export-bridge"
export SPEKTRAFILM_BACKEND=wgpu
export SPEKTRAFILM_REQUIRE_GPU=1

if [[ -x "$appimage" ]]; then
  exec "$appimage" ${raw:+"$raw"}
fi
exec "$root/app/target/release/Negs" ${raw:+"$raw"}
