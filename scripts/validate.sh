#!/usr/bin/env bash
# Structural gate for the template layer. App behaviour stays in CI.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root" || exit 1
tmpdir=$(mktemp -d)
trap 'rm -rf "$tmpdir"' EXIT
pass=0
fail=0

ok() { printf 'ok   %s\n' "$1"; pass=$((pass + 1)); }
bad() { printf 'FAIL %s\n' "$1"; fail=$((fail + 1)); }

# C01 required files exist
missing=0
for path in AGENTS.md CLAUDE.md docs/engineering/template-layer.md \
  docs/engineering/agent-policy.md docs/engineering/validation.md \
  docs/automation/ralph.md docs/agents/issue-tracker.md THIRD_PARTY_NOTICES.md \
  licenses/ponytail-MIT.txt \
  bin/tpl scripts/validate.sh scripts/rtk.sh scripts/status.sh scripts/doctor.sh scripts/ralph.sh; do
  [ -e "$path" ] || { missing=1; printf '     missing %s\n' "$path"; }
done
if [ "$missing" -eq 0 ]; then ok "C01 required files"; else bad "C01 required files"; fi

# C02 CLAUDE.md points at AGENTS.md and does not copy it
claude_lines=$(wc -l < CLAUDE.md)
if grep -q 'AGENTS.md' CLAUDE.md && [ "$claude_lines" -lt 80 ]; then
  ok "C02 CLAUDE pointer"
else
  bad "C02 CLAUDE pointer"
fi

# C03 policy names the three tools and the CI-only build rule
policy_problems=0
for needle in "rtk-ai/rtk" "DietrichGebert/ponytail" "Radzievskyi/caveman-codex" "CI builds"; do
  grep -q "$needle" docs/engineering/agent-policy.md || policy_problems=$((policy_problems + 1))
done
grep -q 'Template layer' AGENTS.md || policy_problems=$((policy_problems + 1))
if [ "$policy_problems" -eq 0 ]; then ok "C03 agent policy"; else bad "C03 agent policy"; fi

# C04 policy skills installed
if [ -f .agents/skills/ponytail/SKILL.md ] && [ -f .agents/skills/caveman/SKILL.md ]; then
  ok "C04 policy skills"
else
  bad "C04 policy skills"
fi

# C05 skills lock parses and pins them
if python3 - <<'EOF'
import json, sys
skills = json.load(open("skills-lock.json"))["skills"]
sys.exit(0 if "ponytail" in skills and "caveman" in skills else 1)
EOF
then
  ok "C05 skills lock"
else
  bad "C05 skills lock"
fi

# C06 command interface answers
if ./bin/tpl help >/dev/null 2>&1 && ./bin/tpl help | grep -q 'check'; then
  ok "C06 command interface"
else
  bad "C06 command interface"
fi

# C07 executable bits
notexec=0
for path in bin/tpl scripts/validate.sh scripts/rtk.sh scripts/status.sh scripts/doctor.sh scripts/ralph.sh; do
  [ -x "$path" ] || { notexec=1; printf '     not executable %s\n' "$path"; }
done
if [ "$notexec" -eq 0 ]; then ok "C07 executable bits"; else bad "C07 executable bits"; fi

# C08 shell syntax
shellbad=0
for path in bin/tpl scripts/validate.sh scripts/rtk.sh scripts/status.sh scripts/doctor.sh scripts/ralph.sh; do
  bash -n "$path" || shellbad=1
done
if [ "$shellbad" -eq 0 ]; then ok "C08 shell syntax"; else bad "C08 shell syntax"; fi

# C09 Ralph cannot push or reset
if ! grep -qE 'git[[:space:]]+push|gh[[:space:]]+pr[[:space:]]+merge|git[[:space:]]+reset[[:space:]]+--hard' scripts/ralph.sh; then
  ok "C09 Ralph safety"
else
  bad "C09 Ralph safety"
fi

# C10 local documentation links resolve
if python3 - <<'EOF'
import pathlib, re, sys
bad = []
for path in list(pathlib.Path("docs/engineering").glob("*.md")) + list(pathlib.Path("docs/automation").glob("*.md")):
    for target in re.findall(r"\]\(([^)#][^)]*)\)", path.read_text()):
        if target.startswith(("http://", "https://", "mailto:")):
            continue
        if not (path.parent / target).exists():
            bad.append(f"{path}: {target}")
if bad:
    print("\n".join(bad))
    sys.exit(1)
EOF
then
  ok "C10 doc links"
else
  bad "C10 doc links"
fi

# C11 Ralph refuses a dirty tree
if (
  sandbox="$tmpdir/ralph"
  mkdir -p "$sandbox/scripts" "$sandbox/docs/automation" "$sandbox/bin"
  cp scripts/ralph.sh "$sandbox/scripts/ralph.sh"
  cp scripts/rtk.sh "$sandbox/scripts/rtk.sh"
  cp bin/tpl "$sandbox/bin/tpl"
  cd "$sandbox" || exit 1
  git init -q
  printf 'dirty\n' > dirty.txt
  if ./scripts/ralph.sh --agent true --iterations 1 >"$tmpdir/ralph.log" 2>&1; then
    exit 1
  fi
  grep -q 'working tree is dirty' "$tmpdir/ralph.log"
); then
  ok "C11 Ralph clean tree"
else
  bad "C11 Ralph clean tree"
fi

# C12 no secrets in the new layer
if grep -rInE '(ghp_[A-Za-z0-9]{30,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY|sk-[A-Za-z0-9]{24,})' \
  bin scripts/validate.sh scripts/rtk.sh scripts/status.sh scripts/doctor.sh scripts/ralph.sh \
  docs/engineering docs/automation >"$tmpdir/secrets.log" 2>&1; then
  bad "C12 no secrets"
else
  ok "C12 no secrets"
fi

# C13 Ralph commits distinct tickets, closes each, and leaves a clean tree
if (
  sandbox="$tmpdir/ralph-happy"
  state="$tmpdir/ralph-state"
  mkdir -p "$sandbox/scripts" "$sandbox/bin" "$sandbox/docs/automation" "$sandbox/stubs" "$state"
  cp scripts/ralph.sh scripts/rtk.sh "$sandbox/scripts/"
  printf '#!/usr/bin/env bash\nexit 0\n' > "$sandbox/bin/tpl"
  chmod +x "$sandbox/bin/tpl"
  cat > "$sandbox/stubs/gh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
case "$1 $2" in
  "auth status") exit 0 ;;
  "issue list")
    n=$(cat "$STATE/count" 2>/dev/null || echo 100)
    n=$((n + 1))
    printf '%s\n' "$n" > "$STATE/count"
    printf '%s\n' "$n"
    ;;
  "issue view") printf 'Fake ticket\n' ;;
  "issue close") printf '%s\n' "$3" >> "$STATE/closes.log" ;;
  *) exit 0 ;;
esac
STUB
  cat > "$sandbox/stubs/rtk" <<'STUB'
#!/usr/bin/env bash
case "$1" in
  gain) exit 0 ;;
  --version) printf 'rtk test\n' ;;
  *) exit 0 ;;
esac
STUB
  chmod +x "$sandbox/stubs/gh" "$sandbox/stubs/rtk"
  cd "$sandbox" || exit 1
  git init -q
  git config user.email test@example.com
  git config user.name Test
  printf 'base\n' > README.md
  git add README.md scripts bin stubs
  git commit -qm base
  if ! PATH="$sandbox/stubs:$PATH" STATE="$state" timeout 60 ./scripts/ralph.sh \
    --agent "printf 'change\n' >> change.txt" --iterations 2 > "$state/ralph.log" 2>&1; then
    cat "$state/ralph.log" >&2
    exit 1
  fi
  [ "$(git rev-list --count HEAD)" -eq 3 ] || exit 1
  [ "$(wc -l < "$state/closes.log" | tr -d ' ')" -eq 2 ] || exit 1
  grep -qx 101 "$state/closes.log" || exit 1
  grep -qx 102 "$state/closes.log" || exit 1
  [ -z "$(git status --porcelain)" ] || exit 1
); then
  ok "C13 Ralph closes each ticket"
else
  bad "C13 Ralph closes each ticket"
fi

# C14 third-party licence notice for the vendored skill
if grep -q 'DietrichGebert/ponytail' THIRD_PARTY_NOTICES.md &&
  grep -q 'MIT License' licenses/ponytail-MIT.txt &&
  grep -q 'DietrichGebert' licenses/ponytail-MIT.txt; then
  ok "C14 third-party notice"
else
  bad "C14 third-party notice"
fi

# C15 template layer documented in AGENTS.md
if grep -q 'docs/engineering/template-layer.md' AGENTS.md && grep -q './bin/tpl check' AGENTS.md; then
  ok "C15 AGENTS template section"
else
  bad "C15 AGENTS template section"
fi

printf '\n%s checks passed, %s failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
