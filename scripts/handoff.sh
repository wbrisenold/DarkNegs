#!/usr/bin/env bash
# Write, read or check a YAML handoff. Git ignores the handoff file.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
file=${TPL_HANDOFF:-$root/docs/automation/handoff.yaml}

usage() {
  cat <<'TXT'
usage: handoff.sh write --task TEXT --next TEXT [--issue TEXT]
                        [--requirements TEXT] [--decisions TEXT]
                        [--errors TEXT] [--files PATHS]
                        [--validation TEXT] [--notes TEXT]
       handoff.sh resume
       handoff.sh show
       handoff.sh check
       handoff.sh path
TXT
}

fail() { printf '%s\n' "$*" >&2; exit 2; }

one_line() {
  case "$1" in
    *$'\n'*|*$'\r'*) fail "handoff values must be one line" ;;
  esac
}

quote() {
  python3 -c 'import json, sys; print(json.dumps(sys.argv[1]))' "$1"
}

write_handoff() {
  task=""
  next_action=""
  issue="-"
  requirements="-"
  decisions="-"
  errors="-"
  files="-"
  validation="not run"
  notes="-"
  while [ $# -gt 0 ]; do
    case "$1" in
      --task) [ $# -ge 2 ] || fail "--task needs a value"; task=$2; shift 2 ;;
      --next) [ $# -ge 2 ] || fail "--next needs a value"; next_action=$2; shift 2 ;;
      --issue) [ $# -ge 2 ] || fail "--issue needs a value"; issue=$2; shift 2 ;;
      --requirements) [ $# -ge 2 ] || fail "--requirements needs a value"; requirements=$2; shift 2 ;;
      --decisions) [ $# -ge 2 ] || fail "--decisions needs a value"; decisions=$2; shift 2 ;;
      --errors) [ $# -ge 2 ] || fail "--errors needs a value"; errors=$2; shift 2 ;;
      --files) [ $# -ge 2 ] || fail "--files needs a value"; files=$2; shift 2 ;;
      --validation) [ $# -ge 2 ] || fail "--validation needs a value"; validation=$2; shift 2 ;;
      --notes) [ $# -ge 2 ] || fail "--notes needs a value"; notes=$2; shift 2 ;;
      *) fail "unknown option: $1" ;;
    esac
  done
  [ -n "$task" ] || fail "--task is required"
  [ -n "$next_action" ] || fail "--next is required"
  for value in "$task" "$next_action" "$issue" "$requirements" "$decisions" \
    "$errors" "$files" "$validation" "$notes"; do
    one_line "$value"
  done

  branch=$(git -C "$root" symbolic-ref --short -q HEAD 2>/dev/null || true)
  [ -n "$branch" ] || branch=none
  head=$(git -C "$root" rev-parse HEAD 2>/dev/null || true)
  [ -n "$head" ] || head=none
  dirty=$(git -C "$root" status --porcelain 2>/dev/null | wc -l | tr -d ' ')
  if [ "$dirty" -gt 0 ]; then
    tree="dirty ($dirty files)"
  else
    tree=clean
  fi

  mkdir -p "$(dirname "$file")"
  tmp=$(mktemp "${file}.tmp.XXXXXX")
  trap 'rm -f "$tmp"' EXIT
  {
    printf 'version: 1\n'
    printf 'updated: %s\n' "$(quote "$(date -u +%Y-%m-%dT%H:%M:%SZ)")"
    printf 'branch: %s\n' "$(quote "$branch")"
    printf 'head: %s\n' "$(quote "$head")"
    printf 'tree: %s\n' "$(quote "$tree")"
    printf 'task: %s\n' "$(quote "$task")"
    printf 'issue: %s\n' "$(quote "$issue")"
    printf 'requirements: %s\n' "$(quote "$requirements")"
    printf 'decisions: %s\n' "$(quote "$decisions")"
    printf 'errors: %s\n' "$(quote "$errors")"
    printf 'files: %s\n' "$(quote "$files")"
    printf 'next: %s\n' "$(quote "$next_action")"
    printf 'validation: %s\n' "$(quote "$validation")"
    printf 'notes: %s\n' "$(quote "$notes")"
  } >"$tmp"
  mv "$tmp" "$file"
  trap - EXIT
  printf 'wrote %s\n' "$file"
}

check_handoff() {
  [ -f "$file" ] || fail "no handoff at $file"
  python3 - "$file" <<'PY'
import json
import re
import sys

path = sys.argv[1]
lines = open(path, encoding="utf-8").read().splitlines()
if lines[:1] != ["version: 1"]:
    raise SystemExit(f"{path}: missing version: 1")
values = {}
for line in lines[1:]:
    match = re.fullmatch(r'([a-z_]+): (".*")', line)
    if not match:
        continue
    try:
        values[match.group(1)] = json.loads(match.group(2))
    except json.JSONDecodeError as error:
        raise SystemExit(f"{path}: bad YAML string: {error}")
for key in ("updated", "branch", "head", "tree", "task", "issue", "requirements",
            "decisions", "errors", "files", "next", "validation", "notes"):
    if key not in values:
        raise SystemExit(f"{path}: missing {key}")
for key in ("task", "next"):
    if not values[key] or values[key] == "-":
        raise SystemExit(f"{path}: {key} is empty")
PY

  recorded=$(sed -n 's/^head: "\([^"]*\)"$/\1/p' "$file" | head -1)
  current=$(git -C "$root" rev-parse HEAD 2>/dev/null || true)
  if [ -n "$current" ] && [ "$recorded" != "$current" ]; then
    printf 'warning: HEAD changed since the handoff; re-read the current files\n' >&2
  fi
}

command=${1:-}
case "$command" in
  write) shift; write_handoff "$@" ;;
  resume)
    check_handoff
    cat "$file"
    printf '\n## Current tree\n\n' 2>/dev/null || true
    git -C "$root" status --short | sed -n '1,20p' 2>/dev/null || true
    ;;
  show) [ -f "$file" ] || fail "no handoff at $file"; cat "$file" ;;
  check) check_handoff; printf 'handoff ok: %s\n' "$file" ;;
  path) printf '%s\n' "$file" ;;
  help|-h|--help) usage ;;
  *) usage >&2; exit 2 ;;
esac
