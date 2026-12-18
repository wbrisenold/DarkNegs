#!/usr/bin/env bash
# Host UI check. Same app and worker as hgui; CUA input stays local.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
raw_dir=${NEGS_RAW_TEST_DIR:-${HOME:-}/Pictures/PIC\ Imports}
session=$(mktemp -d /tmp/negs-host-ui-gate.XXXXXX)
app_pid=''
cleanup() {
  if [[ -n "$app_pid" ]]; then kill "$app_pid" 2>/dev/null || true; wait "$app_pid" 2>/dev/null || true; fi
  rm -rf "$session"
}
trap cleanup EXIT

for tool in ydotool wtype grim; do
  command -v "$tool" >/dev/null || { echo "Host UI gate failed: missing $tool" >&2; exit 1; }
done
raw_photo="$(find "$raw_dir" -maxdepth 2 -type f \( -iname '*.cr3' -o -iname '*.cr2' -o -iname '*.nef' -o -iname '*.arw' -o -iname '*.dng' \) -print -quit 2>/dev/null || true)"
test -n "$raw_photo" || { echo "Host UI gate failed: no RAW in $raw_dir" >&2; exit 1; }
python3 "$root/scripts/check_runtime_freshness.py"
mkdir -p "$session"/{profile,config,cache,data,state,out}
raw_input="$session/input.${raw_photo##*.}"
ln -s -- "$raw_photo" "$raw_input"

export NEGS_PROFILE_DIR="$session/profile"
export XDG_CONFIG_HOME="$session/config"
export XDG_CACHE_HOME="$session/cache"
export XDG_DATA_HOME="$session/data"
export XDG_STATE_HOME="$session/state"
export SPEKTRAFILM_BACKEND=wgpu
export SPEKTRAFILM_REQUIRE_GPU=1
export SPEKTRAFILM_ROOT="$root"

"$root/app/target/release/Negs" "$raw_input" >"$session/out/app.log" 2>&1 &
app_pid=$!
sleep "${NEGS_HOST_STARTUP_WAIT:-5}"
kill -0 "$app_pid" || { echo "Host UI gate failed: app exited" >&2; tail -80 "$session/out/app.log" >&2; exit 1; }
grim "$session/out/startup.png"
test -s "$session/out/startup.png"
echo "host UI gate passed: $session/out/startup.png"
echo "host session: $session"
