#!/usr/bin/env bash
# Run a harness command against an isolated eval scenario. No model is built in.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
scenarios="$root/evals/scenarios"
results=${EVAL_RESULTS_DIR:-$root/evals/results}
scenario=""
agent_cmd=""
timeout_s=600
keep=0

usage() {
  cat <<'TXT'
usage: agent-eval.sh --scenario NAME_OR_PATH --agent "COMMAND READING STDIN"
                     [--timeout SECONDS] [--keep]
       agent-eval.sh --list

A scenario has task.md, fixture/ (optional) and check.sh.
The agent starts in a temp repository, not this checkout. This is not a
security sandbox: it inherits the environment and can read absolute paths.
TXT
}

redact() {
  sed -E 's/(sk-[A-Za-z0-9_-]{8,})/[redacted]/g; s/(ghp_[A-Za-z0-9]{8,})/[redacted]/g; s/(AKIA[0-9A-Z]{8,})/[redacted]/g; s/(xox[baprs]-[A-Za-z0-9-]{8,})/[redacted]/g'
}

while [ $# -gt 0 ]; do
  case "$1" in
    --scenario) [ $# -ge 2 ] || { usage >&2; exit 2; }; scenario=$2; shift 2 ;;
    --agent) [ $# -ge 2 ] || { usage >&2; exit 2; }; agent_cmd=$2; shift 2 ;;
    --timeout) [ $# -ge 2 ] || { usage >&2; exit 2; }; timeout_s=$2; shift 2 ;;
    --keep) keep=1; shift ;;
    --list)
      for dir in "$scenarios"/*; do
        [ -f "$dir/task.md" ] || continue
        printf '%s\n' "$(basename "$dir")"
      done
      exit 0
      ;;
    help|-h|--help) usage; exit 0 ;;
    *) printf 'unknown option: %s\n' "$1" >&2; usage >&2; exit 2 ;;
  esac
done

case "$scenario" in
  '') usage >&2; exit 2 ;;
  /*) scenario_dir=$scenario ;;
  *) scenario_dir="$scenarios/$scenario" ;;
esac
[ -d "$scenario_dir" ] || { printf 'scenario not found: %s\n' "$scenario" >&2; exit 2; }
[ -f "$scenario_dir/task.md" ] || { printf 'scenario lacks task.md: %s\n' "$scenario_dir" >&2; exit 2; }
[ -f "$scenario_dir/check.sh" ] || { printf 'scenario lacks check.sh: %s\n' "$scenario_dir" >&2; exit 2; }
[ -n "$agent_cmd" ] || { printf '--agent is required to run a scenario\n' >&2; exit 2; }
case "$timeout_s" in ''|*[!0-9]*) printf 'timeout must be a number\n' >&2; exit 2 ;; esac

work=$(mktemp -d)
trap '[ "$keep" -eq 1 ] || rm -rf "$work"' EXIT
workspace="$work/workspace"
mkdir -p "$workspace"
if [ -d "$scenario_dir/fixture" ]; then
  cp -R "$scenario_dir/fixture/." "$workspace/"
fi
cd "$workspace" || exit 1
git init -q
git config user.email eval@example.com
git config user.name Eval
git add -A
git commit -qm baseline 2>/dev/null || printf 'baseline: empty fixture\n'

log="$work/agent.log"
start=$(date +%s)
agent_status=0
if command -v timeout >/dev/null 2>&1; then
  timeout "$timeout_s" bash -c "$agent_cmd" < "$scenario_dir/task.md" >"$log" 2>&1 || agent_status=$?
else
  bash -c "$agent_cmd" < "$scenario_dir/task.md" >"$log" 2>&1 || agent_status=$?
fi
end=$(date +%s)
duration=$((end - start))

check_status=0
(cd "$workspace" && bash "$scenario_dir/check.sh") >"$work/check.log" 2>&1 || check_status=$?
git add -A
changed=$(git status --porcelain | wc -l | tr -d ' ')
diffstat=$(git diff --cached --stat | tail -1 || true)

status=fail
[ "$agent_status" -eq 0 ] && [ "$check_status" -eq 0 ] && status=pass

mkdir -p "$results"
stamp=$(date -u +%Y%m%dT%H%M%SZ)
result="$results/$stamp-$$-$(basename "$scenario_dir").md"
tick='`'
fence='```'
display_cmd=$(printf '%s' "$agent_cmd" | redact)
{
  printf '# Eval: %s\n\n' "$(basename "$scenario_dir")"
  printf -- '- Status: **%s**\n' "$status"
  printf -- '- Agent command: %s%s%s\n' "$tick" "$display_cmd" "$tick"
  printf -- '- Agent exit: %s\n' "$agent_status"
  printf -- '- Check exit: %s\n' "$check_status"
  printf -- '- Duration: %s s\n' "$duration"
  printf -- '- Changed files: %s\n' "$changed"
  printf -- '- Diff: %s\n\n' "${diffstat:-none}"
  printf '## Check output\n\n%stext\n' "$fence"
  redact < "$work/check.log" 2>/dev/null | tail -30 || true
  printf '%s\n\n## Agent output tail\n\n%stext\n' "$fence" "$fence"
  redact < "$log" 2>/dev/null | tail -30 || true
  printf '```\n'
} > "$result"

printf 'scenario: %s\n' "$(basename "$scenario_dir")"
printf 'status:   %s\n' "$status"
printf 'agent:    %s (exit %s)\n' "$agent_cmd" "$agent_status"
printf 'check:    exit %s\n' "$check_status"
printf 'result:   %s\n' "$result"
if [ "$agent_status" -ne 0 ]; then
  printf '\nagent output tail:\n' >&2
  tail -10 "$log" >&2 || true
fi
if [ "$check_status" -ne 0 ]; then
  printf '\ncheck output tail:\n' >&2
  tail -10 "$work/check.log" >&2 || true
fi
if [ "$keep" -eq 1 ]; then
  printf 'workspace: %s\n' "$workspace"
fi
[ "$status" = pass ]
