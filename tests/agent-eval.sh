#!/usr/bin/env bash
# Eval runner contract: isolated fixture, arbitrary agent command, check result.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
mkdir -p "$sandbox/scenario/fixture" "$sandbox/results"
printf 'Fix the file.\n' > "$sandbox/scenario/task.md"
printf 'broken\n' > "$sandbox/scenario/fixture/value.txt"
cat > "$sandbox/scenario/check.sh" <<'CHECK'
#!/usr/bin/env bash
set -euo pipefail
test "$(cat value.txt)" = fixed
CHECK

secret=$(printf 'sk-%s' abcdefghijklmnopqrstuvwx)
EVAL_RESULTS_DIR="$sandbox/results" "$root/scripts/agent-eval.sh" \
  --scenario "$sandbox/scenario" --agent "printf 'fixed\n' > value.txt # $secret" >"$sandbox/run.log" 2>&1
grep -q 'status:   pass' "$sandbox/run.log"
result=$(find "$sandbox/results" -name '*.md' -type f | head -1)
[ -n "$result" ] && grep -q 'Status: \*\*pass\*\*' "$result"
grep -q '\[redacted\]' "$result"
if grep -qF "$secret" "$result"; then
  printf 'eval result leaked a secret\n' >&2
  exit 1
fi

if EVAL_RESULTS_DIR="$sandbox/results" "$root/scripts/agent-eval.sh" \
  --scenario "$sandbox/scenario" --agent "false" >"$sandbox/fail.log" 2>&1; then
  printf 'a failed agent must fail the eval\n' >&2
  exit 1
fi
grep -q 'status:   fail' "$sandbox/fail.log"
printf 'agent eval tests passed\n'
