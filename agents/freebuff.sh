#!/usr/bin/env bash
# agents/freebuff.sh — Freebuff runtime adapter.
#
# Contract: export run_agent_cycle, which runs one work package and returns.
# scripts/launch-agent.sh calls it in a loop.
#
# Freebuff's CLI has no prompt flag and no headless mode
# (CodebuffAI/freebuff#947), so tools/freebuff-headless drives the real TUI
# through a pseudo-terminal, types the prompt, and reads the persisted
# transcript back. Same CLI, same account, same model.

set -euo pipefail

# One-shot transport verified in this checkout: a new chat per cycle, prompt
# in, completed answer out. The TUI opens its own chat, so cycles do not
# append to the human's live session.
AGENT_HEADLESS=1

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DRIVER="$REPO_ROOT/tools/freebuff-headless/freebuff_headless.py"
PROMPT_FILE="${FREEBUFF_PROMPT_FILE:-$REPO_ROOT/.claude/cycle-prompt.md}"

run_agent_cycle() {
    local timeout="${AGENT_CYCLE_TIMEOUT:-0}"
    printf '%s\n' "${AGENT_PROMPT:?AGENT_PROMPT is not set}" > "$PROMPT_FILE"
    if [ "$timeout" = "0" ]; then
        echo "[freebuff] cycle starting (headless driver, no ceiling)"
    else
        echo "[freebuff] cycle starting (headless driver, timeout ${timeout}s)"
    fi
    # Short submit text: the TUI drops long multi-line pastes. The full cycle
    # prompt is on disk and the agent is told to read it.
    python3 "$DRIVER" \
        --cwd "$REPO_ROOT" \
        --prompt "Read .claude/cycle-prompt.md and follow it exactly. Do one work package, then stop." \
        --timeout "$timeout" \
        --boot-timeout 10 \
        --progress \
        --idle 10
}

check_agent_installed() {
    command -v freebuff >/dev/null 2>&1 || {
        echo "ERROR: freebuff not found. Install: npm install -g freebuff"
        return 1
    }
    [ -f "$DRIVER" ] || {
        echo "ERROR: headless driver missing at $DRIVER"
        return 1
    }
}

check_agent_authed() {
    if [ ! -d "$HOME/.config/manicode" ] && [ ! -d "$HOME/Library/Application Support/manicode" ]; then
        echo "WARNING: no Freebuff session found. Run: freebuff login"
    fi
    return 0
}
