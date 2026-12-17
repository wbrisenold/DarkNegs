#!/usr/bin/env bash
# Edit persistence gate: reject restore paths that replace saved Post edits.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
model="$root/crates/negs-app/src/model.rs"

grep -q 'fn restored_sessions_keep_post_edits_and_lend_the_preview_limit' "$model"
grep -q 'post.film_expand.blacks' "$model"
grep -q 'post.skin_shaper.global_sat' "$model"
if grep -q 'json::set(&mut restored, "post", post)' "$model"; then
  printf 'edit persistence contract: restore path overwrites saved Post edits\n' >&2
  exit 1
fi

printf 'edit persistence contract passed\n'
