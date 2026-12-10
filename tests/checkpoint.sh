#!/usr/bin/env bash
# Checkpoint contract: write, read, stale HEAD/files, rejected input.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
mkdir -p "$sandbox/scripts"
cp "$root/scripts/checkpoint.sh" "$sandbox/scripts/checkpoint.sh"
cd "$sandbox" || exit 1
git init -q
git config user.email test@example.com
git config user.name Test
printf 'seed\n' > seed.txt
printf 'notes\n' > notes.md
git add seed.txt notes.md
git commit -qm seed

TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh write \
  --task "Checkpoint test" --issue 7 --next "Run the gate" \
  --requirements "Keep requirements" --errors "none" \
  --files seed.txt,notes.md --validation "not run" --notes "portable" >/dev/null
for field in "Task: Checkpoint test" "Issue: 7" "Requirements: Keep requirements" \
  "Errors: none" "Files: seed.txt,notes.md" "Files-digest: " "Next: Run the gate" \
  "Validation: not run" "Notes: portable"; do
  grep -qF "$field" "$sandbox/state.md"
done
TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh check >/dev/null
TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh show | grep -qF "Task: Checkpoint test"
[ "$(TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh path)" = "$sandbox/state.md" ]

if TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh write >/dev/null 2>&1; then
  printf 'write without --task must fail\n' >&2
  exit 1
fi
if TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh write --task "only task" >/dev/null 2>&1; then
  printf 'write without --next must fail\n' >&2
  exit 1
fi
if TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh write \
  --task $'line one\nline two' --next x >/dev/null 2>&1; then
  printf 'multiline task must fail\n' >&2
  exit 1
fi
if TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh nope >/dev/null 2>&1; then
  printf 'unknown command must fail\n' >&2
  exit 1
fi

printf 'changed\n' >> seed.txt
if TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh check 2>"$sandbox/warn" >/dev/null; then :; else
  printf 'structure check should pass with a file warning\n' >&2
  exit 1
fi
grep -q 'referenced files changed' "$sandbox/warn"
git add seed.txt
git commit -qm second
if TPL_STATE="$sandbox/state.md" ./scripts/checkpoint.sh check 2>"$sandbox/warn2" >/dev/null; then :; else
  printf 'structure check should pass with a stale warning\n' >&2
  exit 1
fi
grep -q 'HEAD changed' "$sandbox/warn2"
printf 'checkpoint tests passed\n'
