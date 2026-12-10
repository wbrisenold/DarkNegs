#!/usr/bin/env bash
# shellcheck disable=SC2016  # Markdown backticks are literal.
# Append or read a local continuity ledger. Git ignores the ledger.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
file=${TPL_LEDGER:-$root/docs/automation/ledger.md}

usage() {
  cat <<'TXT'
usage: ledger.sh append --summary TEXT [--next TEXT] [--files PATHS]
       ledger.sh show
       ledger.sh check
       ledger.sh path
TXT
}

fail() { printf '%s\n' "$*" >&2; exit 2; }

one_line() {
  case "$1" in
    *$'\n'*|*$'\r'*) fail "ledger values must be one line" ;;
  esac
}

append_entry() {
  summary=""
  next_action="-"
  files="-"
  while [ $# -gt 0 ]; do
    case "$1" in
      --summary) [ $# -ge 2 ] || fail "--summary needs a value"; summary=$2; shift 2 ;;
      --next) [ $# -ge 2 ] || fail "--next needs a value"; next_action=$2; shift 2 ;;
      --files) [ $# -ge 2 ] || fail "--files needs a value"; files=$2; shift 2 ;;
      *) fail "unknown option: $1" ;;
    esac
  done
  [ -n "$summary" ] || fail "--summary is required"
  one_line "$summary"
  one_line "$next_action"
  one_line "$files"

  branch=$(git -C "$root" symbolic-ref --short -q HEAD 2>/dev/null || true)
  [ -n "$branch" ] || branch=none
  head=$(git -C "$root" rev-parse --short HEAD 2>/dev/null || true)
  [ -n "$head" ] || head=none
  dirty=$(git -C "$root" status --porcelain 2>/dev/null | wc -l | tr -d ' ')
  if [ "$dirty" -gt 0 ]; then
    tree="dirty ($dirty files)"
  else
    tree=clean
  fi

  mkdir -p "$(dirname "$file")"
  if [ ! -f "$file" ]; then
    {
      printf '# Continuity ledger\n\n'
      printf 'Local session history. Git ignores this file. `progress.md` is the Ralph record.\n'
    } >"$file"
  fi
  {
    printf '\n## %s\n\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    printf -- '- Branch: `%s`; HEAD: `%s`; tree: %s\n' "$branch" "$head" "$tree"
    printf -- '- Summary: %s\n' "$summary"
    printf -- '- Next: %s\n' "$next_action"
    printf -- '- Files: %s\n' "$files"
  } >>"$file"
  printf 'appended %s\n' "$file"
}

check_ledger() {
  [ -f "$file" ] || fail "no ledger at $file"
  grep -q '^# Continuity ledger$' "$file" || fail "ledger lacks its title"
  grep -q '^## ' "$file" || fail "ledger has no entries"
  grep -q '^- Summary: .' "$file" || fail "ledger has no summary"
  printf 'ledger ok: %s\n' "$file"
}

command=${1:-}
case "$command" in
  append) shift; append_entry "$@" ;;
  show) [ -f "$file" ] || fail "no ledger at $file"; cat "$file" ;;
  check) check_ledger ;;
  path) printf '%s\n' "$file" ;;
  help|-h|--help) usage ;;
  *) usage >&2; exit 2 ;;
esac
