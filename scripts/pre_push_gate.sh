#!/usr/bin/env bash
# Local push gate: run the checks CI runs first, for the crates this push touches.
#
# CI's "Run Intel preview regression gates" step starts with
# `cargo clippy --workspace --all-targets ... -D warnings`, and that step has
# failed on pushed commits while the local app build stayed green: the app
# runner never lints a library target. This gate closes that gap before the
# push instead of after it.
#
# Scope: only the crates the push touches, so unrelated pre-existing lints
# cannot block a push. README screenshot validation always runs; it is cheap
# and it catches captures that no longer match the app.
#
# `NEGS_SKIP_PREPUSH=1` bypasses the gate for an emergency push. Say why.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if [[ "${NEGS_SKIP_PREPUSH:-0}" == "1" ]]; then
    echo "pre-push gate skipped (NEGS_SKIP_PREPUSH=1)." >&2
    exit 0
fi

changed_files=""
while read -r _local_ref local_sha _remote_ref remote_sha; do
    # An all-zero local SHA deletes the remote ref; nothing to check.
    [[ "$local_sha" =~ ^0+$ ]] && continue
    if [[ "$remote_sha" =~ ^0+$ ]]; then
        # New branch: compare against the merge base with main when there is one.
        base="$(git merge-base "$local_sha" origin/main 2>/dev/null || true)"
        [[ -n "$base" ]] || continue
    else
        base="$remote_sha"
    fi
    changed_files+="$(git diff --name-only "$base" "$local_sha" || true)"$'\n'
done

echo "== README screenshots and capture manifest =="
python3 scripts/check_readme_screenshots.py

echo "== docs-gate =="
bash -c 'source scripts/docs-gate-env.sh; bash scripts/docs-gate.sh'

echo "== Sidecar size guard =="
python3 scripts/check_sidecar_size_limit.py

echo "== Python lint and format =="
if ! command -v ruff >/dev/null 2>&1; then
    echo "ruff is required by the Python gate: uv tool install ruff==0.17.0" >&2
    exit 1
fi
ruff check .
ruff format --check .

if [[ -z "${changed_files//[$' \n']/}" ]]; then
    echo "== Rust lint gate: no changed files outside the pushed refs; nothing to lint =="
    exit 0
fi

packages=()
standalone=()
while read -r path; do
    [[ "$path" =~ ^crates/([^/]+)/ ]] || continue
    crate="${BASH_REMATCH[1]}"
    [[ -f "crates/$crate/Cargo.toml" ]] || continue
    # A crate with its own [workspace] is not a member of the root workspace:
    # `cargo clippy -p <name>` cannot see it, only --manifest-path can.
    if grep -qE '^\[workspace\]' "crates/$crate/Cargo.toml"; then
        standalone+=("crates/$crate/Cargo.toml")
        continue
    fi
    name="$(sed -n 's/^name = "\(.*\)"/\1/p' "crates/$crate/Cargo.toml" | head -1)"
    [[ -n "$name" ]] || continue
    for existing in ${packages[@]+"${packages[@]}"}; do
        [[ "$existing" == "$name" ]] && continue 2
    done
    packages+=("$name")
done <<<"$changed_files"

if [[ ${#packages[@]} -eq 0 ]]; then
    echo "== Rust lint gate: no crate sources changed =="
else
    # CI pins Rust 1.93.1; a newer local toolchain can both miss CI lints and
    # add lints CI never sees. Prefer the pinned toolchain when it is installed.
    cargo_cmd=(cargo)
    if rustup run 1.93.1 rustc --version >/dev/null 2>&1; then
        # `cargo` may be a non-rustup build (MacPorts, Homebrew); `rustup run`
        # reaches the pinned toolchain either way.
        cargo_cmd=(rustup run 1.93.1 cargo)
    else
        echo "note: Rust 1.93.1 (CI's toolchain) is not installed; linting with $(rustc --version)." >&2
        echo "      rustup toolchain install 1.93.1 --component clippy matches CI." >&2
    fi
    target_flags=()
    if rustup target list --installed 2>/dev/null | grep -qx x86_64-apple-darwin; then
        target_flags=(--target x86_64-apple-darwin)
    fi
    echo "== Rust lint gate: ${packages[*]:-}${standalone[*]:+ ${standalone[*]}} =="
    if [[ "${NEGS_GATE_DRY_RUN:-0}" == "1" ]]; then
        if [[ ${#packages[@]} -gt 0 ]]; then
            echo "dry run: ${cargo_cmd[*]} clippy --locked --release ${target_flags[*]} -p ${packages[*]} --all-targets -- -D warnings"
        fi
        for manifest in ${standalone[@]+"${standalone[@]}"}; do
            echo "dry run: ${cargo_cmd[*]} clippy --offline --release ${target_flags[*]} --manifest-path $manifest --all-targets -- -D warnings"
        done
        exit 0
    fi
    if [[ ${#packages[@]} -gt 0 ]]; then
        "${cargo_cmd[@]}" clippy --locked --release "${target_flags[@]}" \
            $(for p in "${packages[@]}"; do printf -- '-p %s ' "$p"; done) \
            --all-targets -- -D warnings
    fi
    for manifest in ${standalone[@]+"${standalone[@]}"}; do
        echo "== Rust lint gate: $manifest (own workspace)"
        "${cargo_cmd[@]}" clippy --offline --release "${target_flags[@]}" \
            --manifest-path "$manifest" --all-targets -- -D warnings
    done
fi

if grep -qE '^macos/' <<<"$changed_files"; then
    echo "note: Swift/UI changed. Build it ('rtk scripts/run_cached_debug_app.sh'), then ask the user to try the change in the app." >&2
fi
