#!/usr/bin/env bash
# Canonical local launch must stay repo-root app plus bridge.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
launcher="$root/bin/negs"
script="$root/scripts/launch_negs_bridge.sh"
grep -q 'exec "\$root/app/target/release/Negs"' "$script"
grep -q 'SPEKTRAFILM_ROOT="\$root"' "$script"
grep -q 'SPEKTRAFILM_F32_CLI="\$root/scripts/negs-export-bridge"' "$script"
! grep -q 'AppImage\|Negs-direct\|Negs.runtime\|Negs.bin' "$launcher" "$script"
printf '%s\n' 'launcher contract passed: bin/negs -> repo app + repo bridge'
