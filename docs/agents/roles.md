# Model-neutral roles

A role is a prompt contract: mission, inputs, tools, output and failure rules.
A skill is a procedure for a kind of work. A harness is the program that runs a
model. This repository keeps roles and skills in Markdown so the same role pack
works with Claude Code, Codex, Gemini CLI, Cursor, Copilot, OpenCode, Freebuff,
local models and future harnesses. The Negs app stays outside this role pack;
these roles govern engineering work in this checkout.

The role files are in `.agents/roles/`. They contain no model name, provider,
API key or runtime import. The harness chooses the model. The role chooses the
behaviour.

## Roles

| Role | Purpose | Writes? |
| --- | --- | --- |
| `orchestrator` | Split work, choose Native/Portable/Minimum, integrate and review | Coordinates |
| `auditor` | Check requirements, scope, evidence and risk for every prompt | No |
| `reviewer` | Review a diff against the request with actionable findings | No |
| `researcher` | Answer from primary sources with citations and uncertainty | No |
| `librarian` | Inspect an external repository read-only | No |
| `thinker` | Resolve a difficult decision or root cause briefly | No |
| `explorer` | Find files, symbols, callers and tests | No |
| `executor` | Run commands and return exact evidence | Commands only |
| `context-manager` | Preserve task facts across compaction and handoff | Checkpoint |

## Use a role

```bash
./bin/tpl role list
./bin/tpl role show reviewer
scripts/agent-role.sh check
```

The command prints the role file. A harness with a system-prompt option can
load it directly. A harness without one can paste it into the session or read
it as a file. A native subagent uses the role text as its brief.

## Role contract

Each file has frontmatter with `role`, `purpose`, `inputs`, `outputs`, `tools`
and `level`, then a short mission and four headed sections: procedure, output
contract, failure handling and safety. `scripts/agent-role.sh check` enforces the fields and
rejects a hard-coded `model:` key.

Read-only roles stay read-only even when the harness gives them write tools.
The orchestrator is the only role that assigns writers, and it still uses one
writer per file and checkout.

## Level mapping

| Role | Native | Portable | Minimum |
| --- | --- | --- | --- |
| Orchestrator | Spawns read-only workers | Runs role passes in order | Writes the plan and follows it |
| Reviewer | Fresh subagent | Separate pass, `self-review` | Checklist pass, `self-review` |
| Researcher | Parallel searches | Sequential searches | Repository-only answer |
| Librarian | Remote or shallow clone | Remote read only | Answer from supplied excerpts |

Never claim a subagent, independent review or tool use that did not happen.

## Adding a role

Add `.agents/roles/<name>.md` with the frontmatter and the four required
sections. Keep it model-neutral. If the role repeats a skill procedure, link the
skill instead of copying it. Run `scripts/agent-role.sh check` and
`./bin/tpl check`.
