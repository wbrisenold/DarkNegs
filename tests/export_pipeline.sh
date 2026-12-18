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

tiled="$root/crates/spektrafilm-core/src/tiled_export.rs"
grep -q 'Keep GPU scan until export quantisation' "$tiled"
grep -q '&|_, _| TileOutputKind::Scan' "$tiled"

card="$root/app/src/export_card.rs"
grep -q 'Record request before deferred match' "$card"
grep -q 'app.progress_open = true;' "$card"
main="$root/app/src/main.rs"
shell="$root/app/src/export_card/shell.rs"
grep -q 'self.progress_open && self.model.batch.is_none() && !self.model.export_pending()' "$main"
grep -q '.max_h(gpui::relative(1.0))' "$shell"

printf 'export pipeline contract passed\n'
