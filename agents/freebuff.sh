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

# One-shot transport works (verified: prompt in, answer out), but a loop is
# not safe yet: with the human's HOME the TUI resumes their live chat, and an
# isolated HOME does not carry the CLI's login. Keep unattended cycles off.
AGENT_HEADLESS=0

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DRIVER="$REPO_ROOT/tools/freebuff-headless/freebuff_headless.py"
PROMPT_FILE="${FREEBUFF_PROMPT_FILE:-$REPO_ROOT/.claude/cycle-prompt.md}"

run_agent_cycle() {
    local timeout="${AGENT_CYCLE_TIMEOUT:-2700}"
    printf '%s\n' "${AGENT_PROMPT:?AGENT_PROMPT is not set}" > "$PROMPT_FILE"
    # Isolated HOME: the CLI resumes the newest chat for a directory, which
    # would otherwise be the human's live session. Auth is copied once.
    local agent_home="$REPO_ROOT/.agent-home"
    local conf="$agent_home/.config/manicode"
    mkdir -p "$conf"
    for f in credentials.json device-key.json freebuff-metadata.json analytics-id.json; do
        [ -e "$conf/$f" ] || cp "$HOME/.config/manicode/$f" "$conf/" 2>/dev/null || true
    done
    [ -e "$conf/freebuff" ] || ln -sf "$HOME/.config/manicode/freebuff" "$conf/freebuff"

    echo "[freebuff] cycle starting (headless driver, timeout ${timeout}s)"
    # Short submit text: the TUI drops long multi-line pastes. The full cycle
    # prompt is on disk and the agent is told to read it.
    python3 "$DRIVER" \
        --cwd "$REPO_ROOT" \
        --home "$agent_home" \
        --prompt "Read .claude/cycle-prompt.md and follow it exactly. Do one work package, then stop." \
        --timeout "$timeout" \
        --idle 180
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
