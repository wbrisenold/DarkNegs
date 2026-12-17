#!/usr/bin/env bash
# Export contract gate: quality and destination safety stay separate from preview.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
model="$root/crates/negs-app/src/model.rs"

grep -q 'let staging = engine::staging_path(&destination);' "$model"
grep -q 'export_request(staging.clone()' "$model"
grep -q 'replace_file(&written, &destination)' "$model"
grep -q 'let staging = engine::staging_path(&destination);' "$model"
grep -q 'Fast export may save current preview' "$model"
grep -q 'render_at_export_size' "$model"

printf 'export pipeline contract passed\n'
