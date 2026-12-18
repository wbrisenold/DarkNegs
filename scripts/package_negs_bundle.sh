#!/usr/bin/env bash
# Build self-contained Linux bundle; direct binary launch stays valid.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=${1:-$HOME/Downloads/Negs-app}
if [[ -e "$out" ]]; then
  echo "refusing existing bundle: $out" >&2
  exit 1
fi
mkdir -p "$out/data"
cp "$root/app/target/release/Negs" "$out/Negs"
cp "$root/target/release/spektrafilm-native" "$out/spektrafilm-native"
cp "$root/target/release/spektrafilm" "$out/spektrafilm-worker"
cp -a "$root/data/." "$out/data/"
cp "$root/scripts/negs-export-bridge" "$out/spektrafilm"
chmod +x "$out/Negs" "$out/spektrafilm-native" "$out/spektrafilm-worker" "$out/spektrafilm"
echo "packaged $out"
