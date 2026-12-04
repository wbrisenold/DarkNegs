#!/usr/bin/env bash
# scripts/freebuff-tui-cycle.sh — one supervised Freebuff cycle.
#
# Freebuff has no headless mode, so a supervised cycle is: the operator opens
# the TUI, and the cycle prompt is on disk to paste. This script does not type
# for the operator.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

[ -f agent.config ] || { echo "ERROR: agent.config missing"; exit 1; }
# shellcheck disable=SC1091
source agent.config

mkdir -p .claude logs/daily
touch .claude/unattended
printf '%s\n' "$AGENT_PROMPT" > .claude/cycle-prompt.md

echo "Cycle prompt: .claude/cycle-prompt.md"
echo "Unattended marker: .claude/unattended"
echo "Opening Freebuff. Paste the prompt, finish one work package, then quit."
echo ""

freebuff --cwd "$REPO_ROOT" --trust-agents

rm -f .claude/unattended
