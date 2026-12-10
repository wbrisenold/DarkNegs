#!/usr/bin/env bash
# Continuity contract: YAML handoff, ledger and structural code map.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
mkdir -p "$sandbox/scripts" "$sandbox/src"
cp "$root/scripts/handoff.sh" "$root/scripts/ledger.sh" "$root/scripts/code-map.sh" "$sandbox/scripts/"
cd "$sandbox" || exit 1
git init -q
git config user.email test@example.com
git config user.name Test
printf '//! Fake module.\nfn main() {}\npub struct Thing;\n#[test]\nfn a_test() {}\n' > src/main.rs
git add src/main.rs
git commit -qm seed
export TPL_HANDOFF="$sandbox/handoff.yaml"
export TPL_LEDGER="$sandbox/ledger.md"

./scripts/handoff.sh write \
  --task "Continuity test" --issue 7 --next "Run the gate" \
  --requirements "Keep the request" --decisions "YAML" \
  --errors "none" --files src/main.rs --validation "not run" \
  --notes "local" >/dev/null
for field in 'version: 1' 'task: "Continuity test"' 'issue: "7"' \
  'requirements: "Keep the request"' 'next: "Run the gate"' 'files: "src/main.rs"'; do
  grep -qF "$field" "$TPL_HANDOFF"
done
./scripts/handoff.sh check >/dev/null
./scripts/handoff.sh show | grep -qF 'task: "Continuity test"'
./scripts/handoff.sh resume | grep -qF '## Current tree'
[ "$(./scripts/handoff.sh path)" = "$TPL_HANDOFF" ]

if ./scripts/handoff.sh write --task "only task" >/dev/null 2>&1; then
  printf 'handoff write without --next must fail\n' >&2
  exit 1
fi
if ./scripts/handoff.sh write --task $'line one\nline two' --next x >/dev/null 2>&1; then
  printf 'multiline handoff task must fail\n' >&2
  exit 1
fi
printf 'change\n' >> src/main.rs
git add src/main.rs
git commit -qm second
if ./scripts/handoff.sh check 2>"$sandbox/handoff-warn" >/dev/null; then :; else
  printf 'handoff check should pass with a stale HEAD warning\n' >&2
  exit 1
fi
grep -q 'HEAD changed' "$sandbox/handoff-warn"

./scripts/ledger.sh append --summary "First session" --next "Continue" --files src/main.rs >/dev/null
./scripts/ledger.sh check >/dev/null
./scripts/ledger.sh show | grep -qF -- '- Summary: First session'
if ./scripts/ledger.sh append >/dev/null 2>&1; then
  printf 'ledger append without --summary must fail\n' >&2
  exit 1
fi

./scripts/code-map.sh src >"$sandbox/map.md"
for field in '# Code map: src' 'src/main.rs' 'Fake module' 'fn main' 'Thing' 'a_test'; do
  grep -qF "$field" "$sandbox/map.md"
done
if ./scripts/code-map.sh missing >/dev/null 2>&1; then
  printf 'code map for a missing path must fail\n' >&2
  exit 1
fi

printf 'continuity tests passed\n'
