#!/usr/bin/env bash
# Only local build allowed: smallest tree that runs app on this host.
# Builds dev-fast app, GPU helper, and both exporters; skips each when
# fresh, so a warm tree costs one mtime check. Everything else waits for CI.
# See AGENTS.md "Local warm build gate".
set -euo pipefail

# One native build at a time; avoid CPU and thermal spikes.
build_lock=/tmp/negs-warm-build.lock
exec 9>"$build_lock"
if ! flock -n 9; then
    echo "another Negs build is running; refusing concurrent build" >&2
    exit 75
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

# Cargo runs from repo root, so rustup would miss the app's pin. Pass it on.
pin="$(sed -n 's/^channel *= *"\([^"]*\)".*/\1/p' app/rust-toolchain.toml 2>/dev/null || true)"
[[ -n "$pin" ]] && export RUSTUP_TOOLCHAIN="$pin"

app_bin="app/target/dev-fast/Negs"
helper_bin="target/dev-fast/spektrafilm-native"
exporter_bin="target/dev-fast/spektrafilm"
reference_bin="target/dev-fast/spektrafilm-f64"

usage() {
    cat >&2 <<'USAGE'
Usage: scripts/warm_app_build.sh [--check|--force-app]

  (no args)  build whichever of the app binary and the helper is stale
  --check    report staleness only, build nothing
  --force-app rebuild app binary even when mtime says warm

Exit: 0 warm or built, 3 stale (--check), 2 usage error.
No other arguments: no --all-targets, no examples, no benchmarks, no debug
profile. Those are CI's.
USAGE
    exit 2
}

check_only=0
force_app=0
case "${1:-}" in
    "") ;;
    --check) check_only=1 ;;
    --force-app) force_app=1 ;;
    -h | --help) usage ;;
    *) usage ;;
esac
[[ $# -le 1 ]] || usage

# Sources newer than a binary make it stale. `-quit` stops at the first hit.
# The helper reads the crates only; the app adds its own tree.
newer_source() {
    local bin="$1" kind="$2" hit=""
    [[ -x "$bin" ]] || {
        echo "missing"
        return 0
    }
    hit="$(find crates/*/src \
        crates/*/build.rs crates/*/Cargo.toml \
        Cargo.toml Cargo.lock \
        -type f -newer "$bin" -print -quit 2>/dev/null)" || true
    if [[ -z "$hit" && "$kind" == app ]]; then
        hit="$(find app/src app/build.rs app/Cargo.toml app/Cargo.lock \
            -type f -newer "$bin" -print -quit 2>/dev/null)" || true
    fi
    [[ -n "$hit" ]] && echo "$hit"
    return 0
}

app_reason="$(newer_source "$app_bin" app)"
helper_reason="$(newer_source "$helper_bin" helper)"
exporter_reason="$(newer_source "$exporter_bin" helper)"
reference_reason="$(newer_source "$reference_bin" helper)"
if [[ $force_app == 1 ]]; then
    app_reason="forced"
fi

report() {
    local name="$1" path="$2" reason="$3"
    if [[ -z "$reason" ]]; then
        echo "$name warm: $path"
    elif [[ "$reason" == missing ]]; then
        echo "$name missing: $path"
    else
        echo "$name stale: newer ${reason}"
    fi
}

report app "$app_bin" "$app_reason"
report helper "$helper_bin" "$helper_reason"
report exporter "$exporter_bin" "$exporter_reason"
report reference "$reference_bin" "$reference_reason"

if [[ $check_only == 1 ]]; then
    [[ -z "$app_reason" && -z "$helper_reason" && -z "$exporter_reason" && -z "$reference_reason" ]] && exit 0
    exit 3
fi

[[ -z "$app_reason" && -z "$helper_reason" && -z "$exporter_reason" && -z "$reference_reason" ]] && {
    echo "warm; nothing built"
    exit 0
}

started=$SECONDS
if [[ -n "$helper_reason" ]]; then
    echo "== helper: cargo build --profile dev-fast -p spektrafilm-native =="
    cargo build --profile dev-fast -p spektrafilm-native
fi
if [[ -n "$exporter_reason" ]]; then
    echo "== exporter: cargo build --profile dev-fast -p spektrafilm-cli --bin spektrafilm =="
    cargo build --profile dev-fast -p spektrafilm-cli --bin spektrafilm
fi
if [[ -n "$reference_reason" ]]; then
    echo "== reference: cargo build --profile dev-fast -p spektrafilm-cli --bin spektrafilm-f64 =="
    cargo build --profile dev-fast -p spektrafilm-cli --bin spektrafilm-f64
fi
if [[ -n "$app_reason" ]]; then
    echo "== app: cargo build --profile dev-fast --bin Negs =="
    cargo build --profile dev-fast --bin Negs --manifest-path app/Cargo.toml
fi
python3 scripts/check_runtime_freshness.py
tests/launcher_contract.sh
python3 scripts/check_no_running_negs.py
echo "warm in $((SECONDS - started))s"
