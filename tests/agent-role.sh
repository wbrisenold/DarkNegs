#!/usr/bin/env bash
# Role contract: valid pack passes; bad heading, binding and missing field fail.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
python3 "$root/scripts/check-roles.py" "$root/.agents/roles" >/dev/null

sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
cp -R "$root/.agents/roles/." "$sandbox/"
sed -i '/## Safety/,$d' "$sandbox/reviewer.md"
sed -i '/^level: all$/a\  provider: forbidden' "$sandbox/thinker.md"
sed -i '/^purpose:/d' "$sandbox/executor.md"
if python3 "$root/scripts/check-roles.py" "$sandbox" >"$sandbox/log" 2>&1; then
  printf 'invalid role pack passed validation\n' >&2
  exit 1
fi
grep -q 'missing ## Safety' "$sandbox/log"
grep -q 'forbidden model/provider binding' "$sandbox/log"
grep -q 'missing or empty purpose' "$sandbox/log"
printf 'agent role tests passed\n'
