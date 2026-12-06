#!/usr/bin/env bash
# CI is the push gate. Local lint and build work are disabled.
set -euo pipefail

if [[ "${GITHUB_ACTIONS:-}" != "true" ]]; then
    echo "pre-push gate skipped: local builds disabled. CI gates the push." >&2
    exit 0
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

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
    # CI pins Rust 1.99.1; another local toolchain can both miss CI lints and
    # add lints CI never sees. Prefer the pinned toolchain when it is installed.
    cargo_cmd=(cargo)
    if rustup run 1.99.1 rustc --version >/dev/null 2>&1; then
        # `cargo` may be a non-rustup build (MacPorts, Homebrew); `rustup run`
        # reaches the pinned toolchain either way.
        cargo_cmd=(rustup run 1.99.1 cargo)
    else
        echo "note: Rust 1.99.1 (CI's toolchain) is not installed; linting with $(rustc --version)." >&2
        echo "      rustup toolchain install 1.99.1 --component clippy matches CI." >&2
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
    echo "note: Swift/UI changed. CI builds it; open the artifact with rtk scripts/open_ci_app.sh." >&2
fi
