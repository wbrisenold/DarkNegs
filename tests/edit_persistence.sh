#!/usr/bin/env bash
# Edit persistence gate: reject restore paths that replace saved Post edits.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
model="$root/crates/negs-app/src/model.rs"

grep -q 'fn restored_sessions_keep_post_edits_and_lend_the_preview_limit' "$model"
grep -q 'post.film_expand.blacks' "$model"
grep -q 'post.skin_shaper.global_sat' "$model"
grep -q 'post.bhs_d6.exposure' "$model"
grep -q 'post.bhs_d6.keep_brightness' "$model"
grep -q '"defaultsVersion": 4' "$root/data/sidecar-defaults/v4.json"
grep -q '"bhs_d6"' "$root/data/sidecar-defaults/v4.json"
grep -q '"bhs_u4"' "$root/data/sidecar-defaults/v4.json"
grep -q 'bhs_u4_defaults_and_sidecar_roundtrip' "$root/crates/spektrafilm-core/src/params.rs"
grep -q 'bhs_d6_partial_sidecar_uses_identity_defaults' "$root/crates/spektrafilm-core/src/post.rs"
if grep -q 'json::set(&mut restored, "post", post)' "$model"; then
  printf 'edit persistence contract: restore path overwrites saved Post edits\n' >&2
  exit 1
fi

printf 'edit persistence contract passed\n'
