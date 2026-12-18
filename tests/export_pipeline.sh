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
grep -q 'with_linear_custom_output' "$tiled"
grep -q 'ChainOutput::ScanLut' "$tiled"
grep -q 'finish_gpu_custom_output(scan)' "$tiled"
grep -q 'gpu_scan_lut_tracks_referent_agx_transform' "$root/crates/spektrafilm-core/src/referent.rs"
grep -q 'custom_output_transform_leaves_post_edits_for_export_caller' "$root/crates/spektrafilm-core/src/pipeline.rs"
! grep -q 'try_process_with_backend(tile_buf, backend)' "$tiled"

card="$root/app/src/export_card.rs"
grep -q 'Record request before deferred match' "$card"
grep -q 'app.progress_open = true;' "$card"
grep -q 'app.model.export_batch(' "$card"
grep -q 'Single export uses same journal and progress surface as batch export.' "$card"
! grep -q 'app.model.export(path, choices.engine' "$card"
launcher="$root/scripts/launch_negs_bridge.sh"
grep -q 'SPEKTRAFILM_F32_CLI="\$root/target/release/spektrafilm"' "$launcher"
! grep -q 'scripts/negs-export-bridge' "$launcher"
engine="$root/crates/negs-app/src/engine.rs"
! grep -q 'root.join("scripts").join("negs-export-bridge")' "$engine"
main="$root/app/src/main.rs"
shell="$root/app/src/export_card/shell.rs"
grep -q '.max_h(gpui::relative(1.0))' "$shell"
grep -q 'let progress_el = if self.progress_open && (self.model.batch.is_some() || self.model.export_pending() || self.model.exporting)' "$main"
grep -q 'if self.progress_open && self.model.batch.is_none() && !self.model.export_pending() && !self.model.exporting' "$main"

printf 'export pipeline contract passed\n'
