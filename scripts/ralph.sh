#!/usr/bin/env bash
# Bounded autonomous loop for this repository. One ticket, one agent run, one
# commit per iteration. Never pushes, merges or resets.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root" || exit 1
repo="wbrisenold/DarkNegs"
iterations=1
max_minutes=60
agent_cmd=""
ticket_arg=""
fails=0
failed_any=0

while [ $# -gt 0 ]; do
  case "$1" in
    --iterations) iterations=${2:?}; shift 2 ;;
    --max-minutes) max_minutes=${2:?}; shift 2 ;;
    --agent) agent_cmd=${2:?}; shift 2 ;;
    --ticket) ticket_arg=${2:?}; shift 2 ;;
    *) printf 'unknown option %s\n' "$1" >&2; exit 2 ;;
  esac
done
[ -n "$agent_cmd" ] || { printf 'usage: ralph.sh --agent "<command reading stdin>" [--iterations N] [--max-minutes M] [--ticket N]\n' >&2; exit 2; }
case "$iterations" in ''|*[!0-9]*) printf 'refusing: --iterations must be a whole number\n' >&2; exit 2 ;; esac
case "$max_minutes" in ''|*[!0-9]*) printf 'refusing: --max-minutes must be a whole number\n' >&2; exit 2 ;; esac
[ "$iterations" -gt 0 ] || { printf 'done after 0 iterations\n'; exit 0; }

free_kb=$(df -Pk . | awk 'NR==2 {print $4}')
[ "$free_kb" -gt 2097152 ] || { printf 'refusing: less than 2 GB free\n' >&2; exit 1; }

# `-z` keeps paths unquoted: a quoted `web/sample/…` used to read as dirty.
dirty_paths=""
while IFS= read -r -d '' entry; do
  case "${entry:3}" in
    .work/*|web/sample/*) ;;
    *) dirty_paths+="${entry:3}"$'\n' ;;
  esac
done < <(git status --porcelain -z)
if [ -n "$dirty_paths" ]; then
  printf 'refusing: working tree is dirty; commit or stash first\n' >&2
  printf '%s' "$dirty_paths" | head -5 >&2
  exit 1
fi
explicit_ticket=0
[ -n "$ticket_arg" ] && explicit_ticket=1

start=$(date +%s)
progress="docs/automation/progress.md"
mkdir -p "$(dirname "$progress")"
[ -f "$progress" ] || printf '# Progress\n\n' > "$progress"
tmpdir=$(mktemp -d)
prompt="$tmpdir/prompt"
log="$tmpdir/check.log"
trap 'rm -rf "$tmpdir"' EXIT

printf '== rtk\n'
rtk_note="unavailable; run verification commands raw"
if rtk_out=$(scripts/rtk.sh ensure 2>&1); then
  rtk_dir=$(printf '%s\n' "$rtk_out" | sed -n 's/^RTK_DIR=//p' | head -1)
  if [ -n "$rtk_dir" ]; then
    PATH="$rtk_dir:$PATH"
    export PATH
  fi
  rtk_note="available at $(command -v rtk); prefix noisy verification commands with rtk"
  printf 'rtk available at %s for this run\n' "$(command -v rtk)"
else
  printf '%s\n' "$rtk_out" > "$tmpdir/rtk.log"
  printf 'rtk install failed; continuing with raw output\n'
  tail -3 "$tmpdir/rtk.log" || true
fi

for i in $(seq 1 "$iterations"); do
  now=$(date +%s)
  if [ $((now - start)) -gt $((max_minutes * 60)) ]; then
    printf 'stopping: time budget reached\n'; break
  fi
  current_ticket=$ticket_arg
  if [ -z "$current_ticket" ]; then
    if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
      current_ticket=$(gh issue list --repo "$repo" --label ready-for-agent --state open --limit 20 \
        --json number,blockedBy \
        --jq '[.[] | select((.blockedBy.nodes // []) | map(select(.state == "OPEN")) | length == 0)] | first | .number' 2>/dev/null || true)
    fi
    if [ -z "$current_ticket" ] || [ "$current_ticket" = "null" ]; then
      printf 'no startable ready-for-agent issue; stopping\n'
      break
    fi
  fi
  if [ -x scripts/checkpoint.sh ]; then
    scripts/checkpoint.sh write \
      --task "Ralph iteration $i: issue #$current_ticket" \
      --issue "$current_ticket" \
      --requirements "Issue #$current_ticket requirements (tracker)" \
      --next "Implement issue #$current_ticket" \
      --validation "not run" \
      --notes "Ralph iteration $i" >/dev/null 2>&1 ||
      printf 'warning: checkpoint write failed\n'
  fi
  {
    printf 'Read AGENTS.md, docs/engineering/template-layer.md, docs/agents/audit.md, docs/agents/routing.md and docs/agents/context-management.md.\n'
    printf 'Default policy: read docs/engineering/agent-policy.md and follow .agents/skills/ponytail/SKILL.md and .agents/skills/caveman/SKILL.md.\n'
    printf 'Also read .agents/custom-skills/audit/SKILL.md, .agents/custom-skills/context-management/SKILL.md and .agents/custom-skills/codebase-discovery/SKILL.md.\n'
    printf 'RTK is %s. Use rtk bypass when compacted output is unclear; do not install a harness hook.\n' "$rtk_note"
    printf 'Implement GitHub issue #%s (labelled ready-for-agent; its blockers are closed).\n' "$current_ticket"
    printf 'Run the proportionate pre-execution audit; follow the routing table; keep a checkpoint with scripts/checkpoint.sh when work spans steps.\n'
    printf 'Implement the smallest complete change. Do not build or package the app; CI does. Run ./bin/tpl check.\n'
    printf 'Before finishing, run the post-execution audit against the issue requirements, scope, docs and secrets. Self-review is not independent review; say which one you did.\n'
    printf 'Do not commit: the loop runs the gate and commits. Do not push, merge, rebase or reset.\n'
    printf 'End with one short line: what changed and what you did not check.\n'
  } > "$prompt"
  printf '== iteration %s\n' "$i"
  if ! bash -c "$agent_cmd" < "$prompt"; then
    fails=$((fails + 1))
    failed_any=1
    printf 'agent failed (%s consecutive)\n' "$fails"
    [ "$fails" -ge 3 ] && { printf 'stopping: three consecutive failures\n'; break; }
    continue
  fi
  if [ -z "$(git status --porcelain)" ]; then
    printf 'agent made no changes; stopping\n'
    break
  fi
  if ./bin/tpl check >"$log" 2>&1; then
    git add -u
    while IFS= read -r -d '' new_file; do
      case "$new_file" in
        .work/*|web/sample/*|*.cube|*.3dl|*.lut|*.dng|*.raf|*.arw|*.cr2|*.nef|*.orf|*.rw2|*.jpg|*.jpeg|*.tif|*.tiff|*.heic|*.mov|*.mp4) continue ;;
      esac
      git add -- "$new_file"
    done < <(git ls-files --others --exclude-standard -z)
    if git diff --cached --quiet; then
      printf 'agent left no committable source changes; stopping\n'
      break
    fi
    printf -- '- iteration %s, issue #%s, committed\n' "$i" "$current_ticket" >> "$progress"
    git add -- "$progress"
    title=""
    if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
      title=$(gh issue view "$current_ticket" --repo "$repo" --json title -q .title 2>/dev/null || true)
    fi
    message="ralph: #$current_ticket"
    [ -n "$title" ] && message="$message $title"
    git commit -q -m "$message"
    sha=$(git rev-parse --short HEAD)
    printf 'committed %s for issue #%s\n' "$sha" "$current_ticket"
    if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
      if gh issue close "$current_ticket" --repo "$repo" --comment "Done in $sha." >/dev/null 2>&1; then
        printf 'closed issue #%s\n' "$current_ticket"
      else
        printf 'warning: could not close issue #%s\n' "$current_ticket"
      fi
    fi
    ticket_arg=""
    fails=0
    if [ "$explicit_ticket" -eq 1 ]; then
      printf 'explicit ticket done; stopping\n'
      break
    fi
  else
    fails=$((fails + 1))
    failed_any=1
    printf 'check failed; see log below\n'
    tail -20 "$log" || true
    printf 'agent changes left in the tree: commit or revert them before the next run\n'
    [ "$fails" -ge 3 ] && { printf 'stopping: three consecutive failures\n'; break; }
  fi
done
printf 'done after %s iteration(s)\n' "$i"
if [ "$failed_any" -eq 1 ]; then
  printf 'result: at least one iteration failed\n' >&2
  exit 1
fi
