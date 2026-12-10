#!/usr/bin/env bash
# shellcheck disable=SC2016  # Markdown backticks are literal.
# Print a token-lean structural map of tracked files. No call graph.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
target=${1:-.}
cd "$root" || exit 1
[ -e "$target" ] || { printf 'no such path: %s\n' "$target" >&2; exit 2; }
command -v rg >/dev/null 2>&1 || { printf 'rg is required\n' >&2; exit 2; }

printf '# Code map: %s\n\n' "$target"
printf 'Structural outline only. Use graphify or a code graph for callers and data flow.\n\n'

printf '## Files\n\n'
files=$(git ls-files -- "$target" | sed -n '1,120p')
if [ -n "$files" ]; then
  printf '%s\n' "$files" | sed 's/^/- `/; s/$/`/'
else
  printf '_No tracked files._\n'
fi

printf '\n## Module notes\n\n'
notes=$(rg -n --no-heading '^//!' -- "$target" 2>/dev/null | sed -n '1,40p' || true)
if [ -n "$notes" ]; then
  printf '%s\n' "$notes" | sed 's/^/- `/; s/$/`/'
else
  printf '_None._\n'
fi

printf '\n## Entry points\n\n'
entries=$(rg -n --no-heading '^[[:space:]]*(pub[[:space:]]+)?(async[[:space:]]+)?fn[[:space:]]+main[[:space:]]*\(' -- "$target" 2>/dev/null | sed -n '1,20p' || true)
if [ -n "$entries" ]; then
  printf '%s\n' "$entries" | sed 's/^/- `/; s/$/`/'
else
  printf '_None._\n'
fi

printf '\n## Public types\n\n'
types=$(rg -n --no-heading '^pub[[:space:]]+(struct|enum|trait)[[:space:]]+[A-Za-z_]' -- "$target" 2>/dev/null | sed -n '1,60p' || true)
if [ -n "$types" ]; then
  printf '%s\n' "$types" | sed 's/^/- `/; s/$/`/'
else
  printf '_None._\n'
fi

printf '\n## Tests\n\n'
tests=$(rg -n --no-heading -A1 '^#\[(tokio::)?test\]' -- "$target" 2>/dev/null | sed -n '1,40p' || true)
if [ -n "$tests" ]; then
  printf '%s\n' "$tests" | sed 's/^/- `/; s/$/`/'
else
  printf '_None._\n'
fi
