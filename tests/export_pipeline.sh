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

engine="$root/crates/negs-app/src/engine.rs"
grep -q 'const EXPORTER_EXE: &str = "spektrafilm-f64"' "$engine"
grep -q 'const FAST_EXPORTER_EXE: &str = "spektrafilm"' "$engine"
! grep -q -- '--tiled' "$engine"
cli="$root/crates/spektrafilm-cli/src/main.rs"
! grep -q 'tiled' "$cli"
grep -q 'params.io.raw_decoder' "$cli"
grep -q 'crop_after_post": true' "$model"

card="$root/app/src/export_card.rs"
grep -q 'Record request before deferred match' "$card"
grep -q 'app.progress_open = true;' "$card"
grep -q 'app.model.export_batch(' "$card"
grep -q 'Single export uses same journal and progress surface as batch export.' "$card"
! grep -q 'app.model.export(path, choices.engine' "$card"
launcher="$root/scripts/launch_negs_bridge.sh"
grep -q 'SPEKTRAFILM_F32_CLI="\$root/target/dev-fast/spektrafilm"' "$launcher"
grep -q 'SPEKTRAFILM_F64_CLI="\$root/target/dev-fast/spektrafilm-f64"' "$launcher"
! grep -q 'scripts/negs-export-bridge' "$launcher"
! grep -q 'root.join("scripts").join("negs-export-bridge")' "$engine"
main="$root/app/src/main.rs"
shell="$root/app/src/export_card/shell.rs"
grep -q '.max_h(gpui::relative(1.0))' "$shell"
grep -q 'let progress_el = if self.progress_open' "$main"
grep -q 'self.model.batch.is_some() || self.model.export_pending() || self.model.exporting' "$main"
grep -q 'if self.progress_open' "$main"
grep -q 'self.model.batch.is_none()' "$main"
grep -q '!self.model.export_pending()' "$main"
grep -q '!self.model.exporting' "$main"

printf 'export pipeline contract passed\n'
