#!/usr/bin/env bash
# Environment audit: required, policy tools, resources. Never prints secrets.
set -uo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root" || exit 1
strict=0
[ "${1:-}" = "--strict" ] && strict=1
missing_required=0

have() { command -v "$1" >/dev/null 2>&1; }
show() { # name, command, category
  if have "$2"; then
    printf '  %-14s %-10s %s\n' "$1" "$3" "$("$2" --version 2>&1 | head -1)"
  else
    printf '  %-14s %-10s missing\n' "$1" "$3"
    [ "$3" = required ] && missing_required=1
  fi
}

printf 'System\n'
printf '  os             %s\n' "$(uname -sr)"
printf '  arch           %s\n' "$(uname -m)"
printf '  cores          %s\n' "$(nproc 2>/dev/null || echo unknown)"
if command -v free >/dev/null 2>&1; then
  printf '  memory         %s total, %s available\n' "$(free -h | awk 'NR==2{print $2}')" "$(free -h | awk 'NR==2{print $7}')"
fi
printf '  disk free      %s\n' "$(df -h . | awk 'NR==2 {print $4}')"

printf '\nRequired\n'
show bash bash required
show git git required
show python3 python3 required

printf '\nGitHub\n'
if have gh; then
  gh --version | head -1 | sed 's/^/  gh             /'
  gh auth status 2>&1 | grep -E 'Logged in|account' | sed 's/^ */  /' || printf '  gh             not authenticated\n'
else
  printf '  gh             missing (optional)\n'
fi

printf '\nOptional tools\n'
for tool in node bun shellcheck actionlint jq make cargo rustc swift ruff; do
  show "$tool" "$tool" optional
done

printf '\nAgent skills\n'
if [ -d .agents/skills ]; then
  printf '  installed      %s\n' "$(find .agents/skills -name SKILL.md | wc -l | tr -d ' ')"
else
  printf '  installed      none\n'
fi
for policy_skill in ponytail caveman; do
  if [ -f ".agents/skills/$policy_skill/SKILL.md" ]; then
    printf '  %-14s present (default policy)\n' "$policy_skill"
  else
    printf '  %-14s missing\n' "$policy_skill"
  fi
done
if have rtk && rtk gain >/dev/null 2>&1; then
  printf '  %-14s %s\n' rtk "$(rtk --version 2>/dev/null | head -1)"
  hook_line=$(rtk init --show 2>/dev/null | grep -m1 'Hook:' | sed 's/^ *//')
  printf '  %-14s %s\n' "rtk hook" "${hook_line:-not reported; run scripts/rtk.sh hook}"
else
  printf '  %-14s missing (scripts/rtk.sh ensure)\n' rtk
fi

printf '\nSummary\n'
if [ "$missing_required" -eq 1 ]; then
  printf '  required tools missing: install them before work\n'
  [ "$strict" -eq 1 ] && exit 1
else
  printf '  required tools present\n'
fi
exit 0
