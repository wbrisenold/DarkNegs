#!/usr/bin/env bash
# scripts/launch-agent.sh — host-native unattended loop.
#
# The upstream template runs the loop in Docker. This checkout cannot: the
# target is Intel macOS with a warm Cargo/SwiftPM tree, and docker is not
# installed. The sandbox here is the canonical-checkout guard plus git.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

# Bare gh resolves to noahhaasis/negs here because of the upstream remote.
export GH_REPO="wbrisenold/DarkNegs"

# shellcheck disable=SC1091
source agent.config

# The cycle runs in a subshell; the prompt and model must cross that boundary.
export AGENT_PROMPT
export AGENT_MODEL

ADAPTER="agents/${AGENT_RUNTIME}.sh"
[ -f "$ADAPTER" ] || { echo "ERROR: no adapter for AGENT_RUNTIME=$AGENT_RUNTIME"; exit 1; }
# shellcheck disable=SC1090
source "$ADAPTER"

if [ "${AGENT_HEADLESS:-1}" != "1" ]; then
    echo "ERROR: runtime '$AGENT_RUNTIME' has no unattended mode. Use: make agent-cycle"
    exit 2
fi

check_agent_installed
check_agent_authed

# --- Safety ---------------------------------------------------------------

python3 scripts/ensure_canonical_checkout.py >/dev/null || {
    echo "ERROR: not the canonical checkout (see AGENTS.md)."
    exit 1
}

[ "$(git rev-parse --abbrev-ref HEAD)" = "main" ] || {
    echo "ERROR: switch to main first (on $(git rev-parse --abbrev-ref HEAD))."
    exit 1
}

if [ "${AGENT_ALLOW_DIRTY:-0}" != "1" ] && ! git diff --quiet HEAD; then
    echo "ERROR: uncommitted changes. Commit or stash first:"
    git status --short
    exit 1
fi

command -v gh >/dev/null 2>&1 || { echo "ERROR: gh not installed."; exit 1; }
gh auth token >/dev/null 2>&1 || { echo "ERROR: run gh auth login."; exit 1; }

mkdir -p .claude logs/daily plans
touch .claude/unattended
printf '%s\n' "$AGENT_PROMPT" > .claude/cycle-prompt.md

LOG_FILE="logs/daily/$(date +%Y-%m-%d).md"
cleanup() {
    local rc=$?
    rm -f .claude/unattended
    echo "Session ended: $(date -u +%Y-%m-%dT%H:%M:%SZ) (exit=$rc)" >> "$LOG_FILE"
}
trap cleanup EXIT INT TERM

count_open() { gh "$@" --json number 2>/dev/null | jq 'length' 2>/dev/null || echo 0; }
has_work() {
    [ "$(count_open issue list --label ready-for-agent --state open)" -gt 0 ] ||
    [ "$(count_open pr list --label agent-please-fix --state open)" -gt 0 ]
}

while true; do
    git checkout main >/dev/null 2>&1 || true
    # Never rebase local work onto origin: when main is ahead, replaying the
    # unpushed commits conflicts with everything already squashed upstream.
    git fetch origin main --quiet 2>/dev/null || true
    if git merge-base --is-ancestor HEAD origin/main 2>/dev/null; then
        git merge --ff-only origin/main 2>&1 | tail -1 || true
    else
        echo "[launcher] main is ahead of origin; no pull"
    fi

    TIMEOUT_BIN="$(command -v timeout || command -v gtimeout || true)"
    rc=0
    if [ "${AGENT_CYCLE_TIMEOUT:-0}" != "0" ] && [ -n "$TIMEOUT_BIN" ]; then
        "$TIMEOUT_BIN" "${AGENT_CYCLE_TIMEOUT}s" bash -c "source '$ADAPTER'; run_agent_cycle" || rc=$?
    else
        run_agent_cycle || rc=$?
    fi
    if [ "$rc" != "0" ]; then
        echo "[launcher] cycle failed ($rc) — retrying in 30s"
        sleep 30
    fi

    if has_work; then
        echo "[launcher] work pending — next cycle now"
    else
        # Empty queue means improvement mode, not sleep: the cycle prompt
        # tells the agent to find and ship one real change.
        echo "[launcher] queue empty — improvement cycle next"
        sleep "${AGENT_IDLE_SLEEP:-30}"
    fi
done
