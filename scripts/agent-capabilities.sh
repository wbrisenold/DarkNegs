#!/usr/bin/env bash
# Report the capability level and tools the current harness provides.
set -euo pipefail
json=0
case "${1:-}" in
  --json) json=1 ;;
  help|-h|--help)
    printf 'usage: agent-capabilities.sh [--json]\n'
    printf 'level: AGENT_CAPABILITY_LEVEL=native|portable|minimum\n'
    printf 'subagents: AGENT_SUBAGENTS=1 when the harness really has them\n'
    exit 0
    ;;
  '') ;;
  *) printf 'unknown option: %s\n' "$1" >&2; exit 2 ;;
esac

level=${AGENT_CAPABILITY_LEVEL:-}
if [ -z "$level" ]; then
  case "${AGENT_SUBAGENTS:-}" in
    1|true|TRUE|yes|YES) level=native ;;
    *) level=portable ;;
  esac
fi
case "$level" in
  native|portable|minimum) ;;
  *) printf 'invalid AGENT_CAPABILITY_LEVEL: %s\n' "$level" >&2; exit 2 ;;
esac

subagents=false
case "${AGENT_SUBAGENTS:-}" in
  1|true|TRUE|yes|YES) subagents=true ;;
esac
if [ "$level" = native ] && [ -z "${AGENT_SUBAGENTS:-}" ]; then subagents=true; fi
level_source=default
[ -n "${AGENT_CAPABILITY_LEVEL:-}" ] && level_source='env'

has() { command -v "$1" >/dev/null 2>&1 && printf true || printf false; }
shell=$(has bash)
git=$(has git)
network=false
if command -v curl >/dev/null 2>&1 || command -v wget >/dev/null 2>&1; then
  network=unknown
fi
rtk=$(has rtk)
gh=$(has gh)
rg=$(has rg)
tmux=$(has tmux)
python=$(has python3)
budget=${TPL_CONTEXT_BUDGET:-100000}
valid_tokens() {
  case "$1" in ''|*[!0-9]*) return 1 ;; esac
  [ "$1" -gt 0 ]
}
valid_tokens "$budget" || { printf 'TPL_CONTEXT_BUDGET must be a positive integer: %s\n' "$budget" >&2; exit 2; }
compact=${TPL_CONTEXT_COMPACT:-$((budget * 3 / 5))}
valid_tokens "$compact" || { printf 'TPL_CONTEXT_COMPACT must be a positive integer: %s\n' "$compact" >&2; exit 2; }
[ "$compact" -lt "$budget" ] || { printf 'TPL_CONTEXT_COMPACT must be below TPL_CONTEXT_BUDGET\n' >&2; exit 2; }

if [ "$json" -eq 1 ]; then
  printf '{"level":"%s","subagents":%s,"level_source":"%s","tools":{"shell":%s,"git":%s,"rtk":%s,"gh":%s,"rg":%s,"tmux":%s,"python3":%s,"network":"%s"},"context":{"budget_tokens":%s,"compact_tokens":%s}}\n' \
    "$level" "$subagents" "$level_source" "$shell" "$git" "$rtk" "$gh" "$rg" "$tmux" "$python" "$network" "$budget" "$compact"
  exit 0
fi

printf 'Capability level: %s\n' "$level"
[ -n "${AGENT_CAPABILITY_LEVEL:-}" ] && printf 'Source:           AGENT_CAPABILITY_LEVEL\n' || printf 'Source:           conservative default\n'
printf 'Subagents:        %s\n' "$subagents"
printf 'Shell:            %s\n' "$shell"
printf 'Git:              %s\n' "$git"
printf 'Network:          %s\n' "$network"
printf 'RTK:              %s\n' "$rtk"
printf 'GitHub CLI:       %s\n' "$gh"
printf 'ripgrep:          %s\n' "$rg"
printf 'tmux:             %s\n' "$tmux"
printf 'Python:           %s\n' "$python"
printf 'Context budget:   %s tokens (compact near %s)\n' "$budget" "$compact"
printf '\nSubagents are declared by the harness, not detected. Set AGENT_SUBAGENTS=1 only when true.\n'
