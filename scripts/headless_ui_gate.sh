#!/usr/bin/env bash
# Hard local UI gate. Host desktop never used.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
hgui=${HGUI:-/home/ken/.local/bin/hgui}
raw_dir=${NEGS_RAW_TEST_DIR:-${HOME:-}/Pictures/PIC\ Imports}
session=$(mktemp -d /tmp/negs-ui-gate.XXXXXX)
trap '"$hgui" stop >/dev/null 2>&1 || true; rm -rf "$session"' EXIT

test -x "$hgui" || { echo "UI gate failed: hgui missing: $hgui" >&2; exit 1; }
raw_photo="$(find "$raw_dir" -maxdepth 2 -type f \( -iname '*.cr3' -o -iname '*.cr2' -o -iname '*.nef' -o -iname '*.arw' -o -iname '*.dng' \) -print -quit 2>/dev/null || true)"
test -n "$raw_photo" || { echo "UI gate failed: no RAW in $raw_dir" >&2; exit 1; }
"$root/scripts/warm_app_build.sh" --force-app
python3 "$root/scripts/check_runtime_freshness.py"
mkdir -p "$session"/{run,home,profile,config,cache,data,state,out}
raw_input="$session/input.${raw_photo##*.}"
ln -s -- "$raw_photo" "$raw_input"
export XDG_RUNTIME_DIR="$session/run"
export HOME="$session/home"
export NEGS_PROFILE_DIR="$session/profile"
export XDG_CONFIG_HOME="$session/config"
export XDG_CACHE_HOME="$session/cache"
export XDG_DATA_HOME="$session/data"
export XDG_STATE_HOME="$session/state"
export WLR_RENDERER=${WLR_RENDERER:-pixman}

"$hgui" start -r 1280x800 -- "$root/bin/negs" "$raw_input"
"$hgui" status >/dev/null
"$hgui" shot "$session/out/startup.png"
test -s "$session/out/startup.png" || { echo "UI gate failed: empty screenshot" >&2; exit 1; }
echo "headless UI gate passed: $session/out/startup.png"
