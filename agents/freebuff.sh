#!/usr/bin/env bash
# agents/freebuff.sh — Freebuff runtime adapter.
#
# Contract: export run_agent_cycle, which runs one work package and returns.
# scripts/launch-agent.sh calls it in a loop.
#
# Freebuff's CLI is an interactive TUI with no headless or print mode; upstream
# tracks this as CodebuffAI/freebuff#947. A script can neither hand it a prompt
# nor read a transcript, so this adapter refuses rather than faking a cycle.
# The supported path is `make agent-cycle`: the operator opens the TUI with the
# cycle prompt on disk, finishes one work package, and quits.

set -euo pipefail

# The launcher refuses to loop a runtime that cannot run unattended.
AGENT_HEADLESS=0

run_agent_cycle() {
    echo "[freebuff] cannot run headless: the installed CLI (v$(freebuff --version 2>/dev/null | tail -1))"
    echo "[freebuff] is a TUI with no prompt flag and no non-interactive mode."
    echo "[freebuff] Upstream: https://github.com/CodebuffAI/freebuff/issues/947"
    echo "[freebuff] Supervised alternative: make agent-cycle"
    return 1
}

check_agent_installed() {
    command -v freebuff >/dev/null 2>&1 || {
        echo "ERROR: freebuff not found. Install: npm install -g freebuff"
        return 1
    }
}

check_agent_authed() {
    # A missing session shows up as the login prompt inside the TUI.
    if [ ! -d "$HOME/.config/manicode" ] && [ ! -d "$HOME/Library/Application Support/manicode" ]; then
        echo "WARNING: no Freebuff session found. Run: freebuff login"
    fi
    return 0
}
