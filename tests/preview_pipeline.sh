#!/usr/bin/env bash
# Preview contract gate: fail on lifecycle regressions.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
model="$root/crates/negs-app/src/model.rs"
cache="$root/crates/negs-app/src/rendered_preview.rs"

grep -q 'kind == FrameKind::Quick' "$model"
grep -q 'self.preview_current = true' "$model"
grep -q 'self.showing_interactive_frame' "$model"
grep -q 'fn a_quick_frame_is_current_for_display_but_not_for_save' "$model"
grep -q 'frame.kind == FrameKind::Settled' "$model"
grep -q 'save_preview_from_a_gpu_capped_frame_uses_full_resolution_export' "$model"
grep -q 'self.run_export(destination, ExportEngine::Fast, size, save)' "$model"
grep -q 'fn keeps_frames_for_multiple_photos_and_edit_states' "$cache"
grep -q 'fn entry(root: &Path, key: &str)' "$cache"
grep -q 'root.join(format!' "$cache"

if grep -q 'self.preview_cache.invalidate();' "$model" && ! grep -q 'pub fn invalidate(&self) {[[:space:]]*$' "$cache"; then
  printf 'preview cache invalidation contract changed without cache implementation\n' >&2
  exit 1
fi

printf 'preview pipeline contract passed\n'
