#!/usr/bin/env bash
# Repository and environment status, one screen.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root" || exit 1

printf 'Repository: %s\n' "$(basename "$root")"
printf 'Branch:     %s\n' "$(git symbolic-ref --short -q HEAD 2>/dev/null || echo none)"
printf 'Commit:     %s\n' "$(git rev-parse --short HEAD 2>/dev/null || echo none)"
if [ -n "$(git status --porcelain 2>/dev/null)" ]; then
  printf 'Tree:       dirty (%s files)\n' "$(git status --porcelain | wc -l | tr -d ' ')"
else
  printf 'Tree:       clean\n'
fi
printf 'Remote:     %s\n' "$(git remote get-url origin 2>/dev/null || echo none)"
printf 'Skills:     %s installed\n' "$(find .agents/skills -name SKILL.md 2>/dev/null | wc -l | tr -d ' ')"
printf 'Artifacts:  %s\n' "$(du -sh target/macos-app dist 2>/dev/null | tr '\n' ' ' || echo none)"
printf 'Disk free:  %s\n' "$(df -h . | awk 'NR==2 {print $4}')"
