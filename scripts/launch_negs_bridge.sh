#!/usr/bin/env bash
# Launch Negs with checkout data and GPU export bridge.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
profile=${NEGS_PROFILE_DIR:-${TMPDIR:-/tmp}/negs-user-profile}
mkdir -p "$profile"
raw=${1:-}
if [[ -z "$raw" ]] && ! python3 -c 'import json, os, sys
try:
    with open(sys.argv[1], encoding="utf-8") as session_file:
        session = json.load(session_file)
    valid = session.get("schema") == 2 and os.path.isfile(session.get("source", ""))
except (OSError, TypeError, ValueError):
    valid = False
raise SystemExit(0 if valid else 1)' "$profile/session.json" 2>/dev/null; then
  raw=$(find "${HOME}/Pictures/PIC Imports" -maxdepth 2 -type f \
    \( -iname '*.cr3' -o -iname '*.cr2' -o -iname '*.nef' -o -iname '*.arw' -o -iname '*.dng' \) \
    -print -quit 2>/dev/null || true)
fi

export NEGS_PROFILE_DIR="$profile"
export NEGS_ALLOW_MULTIPLE=1
export WLR_RENDERER=${WLR_RENDERER:-gles2}
export XDG_CONFIG_HOME="$profile/config"
export XDG_CACHE_HOME="$profile/cache"
export XDG_DATA_HOME="$profile/data"
export XDG_STATE_HOME="$profile/state"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME"
export SPEKTRAFILM_ROOT="$root"
export SPEKTRAFILM_F64_CLI="$root/target/dev-fast/spektrafilm-f64"
export SPEKTRAFILM_F32_CLI="$root/target/dev-fast/spektrafilm"
export SPEKTRAFILM_BACKEND=wgpu
export SPEKTRAFILM_REQUIRE_GPU=1

exec "$root/app/target/dev-fast/Negs" ${raw:+"$raw"}
