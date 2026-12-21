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
  docs/agents/audit.md docs/agents/context-management.md docs/agents/routing.md \
  docs/agents/roles.md docs/agents/evaluation.md docs/agents/security.md \
  docs/agents/sdk-adapter.md docs/agents/upstream-capabilities.md \
  docs/automation/agent-compatibility.md licenses/ponytail-MIT.txt \
  .agents/roles/orchestrator.md .agents/roles/auditor.md .agents/roles/reviewer.md \
  .agents/roles/researcher.md .agents/roles/librarian.md .agents/roles/thinker.md \
  .agents/roles/explorer.md .agents/roles/executor.md .agents/roles/context-manager.md \
  .agents/custom-skills/audit/SKILL.md .agents/custom-skills/context-management/SKILL.md \
  .agents/custom-skills/codebase-discovery/SKILL.md .agents/custom-skills/orchestration/SKILL.md \
  scripts/checkpoint.sh scripts/agent-role.sh scripts/check-roles.py \
  scripts/agent-capabilities.sh scripts/agent-eval.sh scripts/check-sdk-contract.py \
  scripts/tmux-agent.sh tests/checkpoint.sh tests/agent-role.sh tests/agent-eval.sh \
  tests/tmux-agent.sh evals/scenarios/bug-fix/check.sh evals/judge-prompt.md \
  scripts/handoff.sh scripts/ledger.sh scripts/code-map.sh tests/continuity.sh tests/preview_pipeline.sh tests/export_pipeline.sh \
  docs/agents/code-map.md \
  bin/tpl scripts/validate.sh scripts/headless_ui_gate.sh scripts/rtk.sh scripts/status.sh scripts/doctor.sh scripts/ralph.sh; do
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
for path in bin/tpl scripts/validate.sh scripts/rtk.sh scripts/status.sh scripts/doctor.sh \
  scripts/ralph.sh scripts/headless_ui_gate.sh scripts/checkpoint.sh scripts/agent-role.sh scripts/agent-capabilities.sh \
  scripts/agent-eval.sh scripts/tmux-agent.sh scripts/handoff.sh scripts/ledger.sh \
  scripts/code-map.sh tests/checkpoint.sh tests/agent-role.sh tests/agent-eval.sh \
  tests/tmux-agent.sh tests/continuity.sh evals/scenarios/bug-fix/check.sh; do
  [ -x "$path" ] || { notexec=1; printf '     not executable %s\n' "$path"; }
done
if [ "$notexec" -eq 0 ]; then ok "C07 executable bits"; else bad "C07 executable bits"; fi

# C08 shell syntax
shellbad=0
for path in bin/tpl scripts/validate.sh scripts/rtk.sh scripts/status.sh scripts/doctor.sh \
  scripts/ralph.sh scripts/headless_ui_gate.sh scripts/checkpoint.sh scripts/agent-role.sh scripts/agent-capabilities.sh \
  scripts/agent-eval.sh scripts/tmux-agent.sh scripts/handoff.sh scripts/ledger.sh \
  scripts/code-map.sh tests/checkpoint.sh tests/agent-role.sh tests/agent-eval.sh \
  tests/tmux-agent.sh tests/continuity.sh evals/scenarios/bug-fix/check.sh; do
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
for path in list(pathlib.Path("docs/engineering").glob("*.md")) + list(pathlib.Path("docs/automation").glob("*.md")) + list(pathlib.Path("docs/agents").glob("*.md")):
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
  bin scripts/validate.sh scripts/rtk.sh scripts/status.sh scripts/doctor.sh \
  scripts/ralph.sh scripts/checkpoint.sh scripts/agent-role.sh \
  scripts/agent-capabilities.sh scripts/agent-eval.sh scripts/check-sdk-contract.py \
  scripts/check-roles.py scripts/tmux-agent.sh scripts/handoff.sh scripts/ledger.sh \
  scripts/code-map.sh tests/continuity.sh docs/engineering docs/automation \
  docs/agents .agents/roles .agents/custom-skills evals >"$tmpdir/secrets.log" 2>&1; then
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

# C16 agent-intelligence artifacts and required skill shape
intel_problems=0
for f in .agents/custom-skills/*/SKILL.md; do
  [ -f "$f" ] || { intel_problems=1; continue; }
  for s in "name:" "description:" "## When to use" "## Procedure" "## Verification" "## Failure handling" "## Safety"; do
    grep -qF "$s" "$f" || { printf '     %s lacks %s\n' "$f" "$s"; intel_problems=1; }
  done
done
for needle in docs/agents/audit.md docs/agents/context-management.md docs/agents/routing.md \
  .agents/custom-skills/audit/SKILL.md .agents/custom-skills/context-management/SKILL.md \
  .agents/roles/ scripts/checkpoint.sh ./bin/tpl; do
  grep -qF "$needle" AGENTS.md || intel_problems=$((intel_problems + 1))
done
if [ "$intel_problems" -eq 0 ]; then ok "C16 agent intelligence artifacts"; else bad "C16 agent intelligence artifacts"; fi

# C17 model-neutral role contract, including negative fixtures
if tests/agent-role.sh >"$tmpdir/roles.log" 2>&1; then
  ok "C17 model-neutral roles"
else
  printf '     %s\n' "$(head -5 "$tmpdir/roles.log")"
  bad "C17 model-neutral roles"
fi

# C18 capability probe reports a valid level and respects explicit limits
cap_problems=0
scripts/agent-capabilities.sh --json >"$tmpdir/cap.json" 2>&1 || cap_problems=1
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["level"] in ("native","portable","minimum"); assert "budget_tokens" in d["context"]' "$tmpdir/cap.json" || cap_problems=1
AGENT_CAPABILITY_LEVEL=minimum scripts/agent-capabilities.sh --json >"$tmpdir/cap-min.json" 2>&1 || cap_problems=1
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["level"] == "minimum"' "$tmpdir/cap-min.json" || cap_problems=1
AGENT_CAPABILITY_LEVEL=native AGENT_SUBAGENTS=0 scripts/agent-capabilities.sh --json >"$tmpdir/cap-native.json" 2>&1 || cap_problems=1
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["subagents"] is False' "$tmpdir/cap-native.json" || cap_problems=1
if AGENT_CAPABILITY_LEVEL=bogus scripts/agent-capabilities.sh --json >/dev/null 2>&1; then cap_problems=1; fi
if TPL_CONTEXT_BUDGET=-1 scripts/agent-capabilities.sh --json >/dev/null 2>&1; then cap_problems=1; fi
if TPL_CONTEXT_BUDGET=1000 TPL_CONTEXT_COMPACT=2000 scripts/agent-capabilities.sh --json >/dev/null 2>&1; then cap_problems=1; fi
if [ "$cap_problems" -eq 0 ]; then ok "C18 capability probe"; else bad "C18 capability probe"; fi

# C19 checkpoint contract and context preservation
context_problems=0
if ! tests/checkpoint.sh >"$tmpdir/checkpoint.log" 2>&1; then
  context_problems=$((context_problems + 1))
  printf '     %s\n' "$(head -5 "$tmpdir/checkpoint.log")"
fi
for needle in "user request" "unresolved" "errors" "next action" "state.md" \
  "never changes the model's real context window"; do
  grep -qF "$needle" docs/agents/context-management.md || context_problems=$((context_problems + 1))
done
grep -qF "docs/automation/state.md" .gitignore || context_problems=$((context_problems + 1))
if [ "$context_problems" -eq 0 ]; then ok "C19 context and checkpoint"; else bad "C19 context and checkpoint"; fi

# C20 eval runner contract with a stub agent
if tests/agent-eval.sh >"$tmpdir/eval.log" 2>&1 && [ -f evals/judge-prompt.md ] \
  && [ -f evals/scenarios/bug-fix/check.sh ]; then
  ok "C20 eval runner"
else
  printf '     %s\n' "$(head -5 "$tmpdir/eval.log")"
  bad "C20 eval runner"
fi

# C21 Ralph loads audit/context rules and writes a checkpoint
if (
  set -e
  sandbox="$tmpdir/intel-prompt"
  mkdir -p "$sandbox/scripts" "$sandbox/docs/automation" "$sandbox/stubs"
  cp scripts/ralph.sh scripts/rtk.sh scripts/checkpoint.sh "$sandbox/scripts/"
  cat > "$sandbox/stubs/rtk" <<'STUB'
#!/usr/bin/env bash
case "${1:-}" in
  gain) exit 0 ;;
  --version) printf 'rtk test\n' ;;
  *) exit 0 ;;
esac
STUB
  chmod +x "$sandbox/stubs/rtk"
  cd "$sandbox" || exit 1
  git init -q
  git config user.email test@example.com
  git config user.name Test
  printf 'seed\n' > seed.txt
  printf 'docs/automation/state.md\n' > .gitignore
  printf '# Progress\n' > docs/automation/progress.md
  git add -A
  git commit -qm seed
  PATH="$sandbox/stubs:$PATH" ./scripts/ralph.sh --agent cat --iterations 1 --ticket 0 > "$tmpdir/intel-prompt.log" 2>&1
  for needle in 'docs/agents/audit.md' 'docs/agents/routing.md' \
    'docs/agents/context-management.md' '.agents/custom-skills/audit/SKILL.md' \
    '.agents/custom-skills/context-management/SKILL.md' \
    '.agents/custom-skills/codebase-discovery/SKILL.md' \
    'pre-execution audit' 'post-execution audit'; do
    grep -qF "$needle" "$tmpdir/intel-prompt.log" || exit 1
  done
  grep -q '^Issue: 0$' docs/automation/state.md
); then
  ok "C21 Ralph audit and checkpoint"
else
  printf '     %s\n' "$(tail -5 "$tmpdir/intel-prompt.log" 2>/dev/null)"
  bad "C21 Ralph audit and checkpoint"
fi

# C22 optional SDK adapter matches the role pack
if scripts/check-sdk-contract.py >"$tmpdir/sdk.log" 2>&1; then
  ok "C22 SDK adapter contract"
else
  printf '     %s\n' "$(head -5 "$tmpdir/sdk.log")"
  bad "C22 SDK adapter contract"
fi

# C23 Markdown-only agent surface; vendor data is non-executable
security_problems=0
if find .agents/roles .agents/custom-skills -type f \( -name '*.ts' -o -name '*.tsx' -o -name '*.js' -o -name '*.mjs' -o -name '*.cjs' -o -name 'mcp.json' \) | grep -q .; then
  security_problems=1
fi
if find .agents -type f -perm /111 | grep -q .; then
  security_problems=1
fi
for needle in "Trust boundary" "MCP" "secrets" "temporary repository" "never auto-run"; do
  grep -qF "$needle" docs/agents/security.md || security_problems=$((security_problems + 1))
done
grep -qF "docs/agents/security.md" AGENTS.md || security_problems=$((security_problems + 1))
if [ "$security_problems" -eq 0 ]; then ok "C23 agent security"; else bad "C23 agent security"; fi

# C24 upstream inventory pins the source and records official support
upstream_problems=0
for needle in 5a66e51fde20223f0e9192326a0711ac7d1688e0 Apache-2.0 "120" \
  "context-pruner" "file-explorer" "reviewer" "basher" "researcher" "librarian" \
  "browser-use" "No upstream Freebuff files are vendored"; do
  grep -qF "$needle" docs/agents/upstream-capabilities.md || upstream_problems=$((upstream_problems + 1))
done
for needle in 5a66e51fde20223f0e9192326a0711ac7d1688e0 Apache-2.0 \
  'freebuff.com/plans' 'freebuff.com/advertisers' 'no official donation page'; do
  grep -qF "$needle" THIRD_PARTY_NOTICES.md || upstream_problems=$((upstream_problems + 1))
done
if [ "$upstream_problems" -eq 0 ]; then ok "C24 upstream and support record"; else bad "C24 upstream and support record"; fi

# C25 optional tmux TUI helper
if tests/tmux-agent.sh >"$tmpdir/tmux.log" 2>&1; then
  ok "C25 tmux helper"
else
  printf '     %s\n' "$(head -5 "$tmpdir/tmux.log")"
  bad "C25 tmux helper"
fi

# C26 validation map names every new check
map_problems=0
for needle in C16 C17 C18 C19 C20 C21 C22 C23 C24 C25 C26 C27 upstream checkpoint; do
  grep -qiF "$needle" docs/engineering/validation.md || map_problems=$((map_problems + 1))
done
grep -qF "C01-C27" docs/engineering/template-layer.md || map_problems=$((map_problems + 1))
grep -qF "| Fast CI gate | Verified |" docs/engineering/validation.md || map_problems=$((map_problems + 1))
if [ "$map_problems" -eq 0 ]; then ok "C26 validation map"; else bad "C26 validation map"; fi

# C27 YAML handoff, ledger and structural code map
continuity_problems=0
if ! tests/continuity.sh >"$tmpdir/continuity.log" 2>&1; then
  continuity_problems=$((continuity_problems + 1))
  printf '     %s\n' "$(head -5 "$tmpdir/continuity.log")"
fi
for needle in "docs/automation/handoff.yaml" "docs/automation/ledger.md"; do
  grep -qF "$needle" .gitignore || continuity_problems=$((continuity_problems + 1))
done
for needle in "YAML handoff and resume" "Continuity ledger"; do
  grep -qF "$needle" docs/agents/context-management.md || continuity_problems=$((continuity_problems + 1))
done
grep -qF "not a call graph" docs/agents/code-map.md || continuity_problems=$((continuity_problems + 1))
if [ "$continuity_problems" -eq 0 ]; then ok "C27 handoff ledger and map"; else bad "C27 handoff ledger and map"; fi

# C28 preview lifecycle contract
if tests/preview_pipeline.sh; then ok "C28 preview pipeline contract"; else bad "C28 preview pipeline contract"; fi
if tests/export_pipeline.sh; then ok "C29 export pipeline contract"; else bad "C29 export pipeline contract"; fi
if tests/edit_persistence.sh; then ok "C30 edit persistence contract"; else bad "C30 edit persistence contract"; fi

# C31 headless harness hgui test (regression gate)
if scripts/headless_ui_gate.sh >/dev/null 2>&1; then
  ok "C31 headless harness hgui test"
else
  bad "C31 headless harness hgui test"
fi

printf '\n%s checks passed, %s failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
