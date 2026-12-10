# Context management

Long tasks lose facts at compaction, handoff and model switches. This policy
keeps the facts that must survive and removes only repeated output. The
procedure is the `context-management` skill at
`.agents/custom-skills/context-management/SKILL.md`.

## Principle

Reduce context consumption, never the completeness of the work. Context
management is a reading and recording policy. It never changes the model's real context window, and no report may claim
that it does.

## Budget

- Use the window the harness reports. If it reports none, assume a conservative
  100k-token working budget and compact near 60k; set `TPL_CONTEXT_BUDGET` to
  override that planning number or `TPL_CONTEXT_COMPACT` for the threshold.
- Keep about 20% free for tool output and the answer. The checkpoint script
  does not read these variables; the capability probe reports them and the
  agent applies them as planning limits.
- Compact at an execution boundary, not after every message: before a handoff,
  a model switch, a long command, a risky edit or the end of a Ralph iteration.
- Small tasks skip it. The gate and the user request still outrank the budget.

## What must survive

- the user request verbatim and every unresolved requirement;
- `AGENTS.md`, repository constraints and the active spec or ticket;
- approved architectural decisions and rejected alternatives with reasons;
- active task state and the next action;
- file paths, symbols and line ranges that matter;
- outstanding errors, warnings, failed tests and security findings;
- git branch, `HEAD`, dirty files and the validation already run.

## Selective reading

1. Search the repository first (`rg`, code graph, harness search).
2. Read a full file only when it is short (about 100 lines).
3. Read a 100-250 line window around the symbol in a long file.
4. Do not re-read unchanged lines. Re-read after a file changes.
5. Keep command output small without losing the exit status. Use
   `rtk bypass <command>` when compressed output hides a failure.
6. Edit with a targeted replacement; do not rewrite a whole file to save a read.

## Working set

Compaction keeps a working set, not a transcript:

- Keep the user request, recent evidence and unresolved todos verbatim.
- Keep the newest read of a file that was not edited after that read.
- Replace older reads with the path, the symbol or line range and one fact;
  re-read the file on demand.
- Keep the full raw output of the latest failure, then replace it with the
  command, exit status and error once the failure is fixed.
- Drop duplicate reads, repeated file listings and tool chatter.
- Select mechanically by age, edit status, failure and todo link. A second
  model call must not decide what to forget.

## Checkpoint

`scripts/checkpoint.sh` writes `docs/automation/state.md`. Git ignores it; it
is a local handoff, not a source of truth.

```bash
scripts/checkpoint.sh write \
  --task "Implement the audit gate" \
  --issue 42 \
  --requirements "Every prompt gets an audit; checkpoint survives compaction" \
  --errors "none yet" \
  --files docs/agents/audit.md,scripts/checkpoint.sh \
  --next "Run ./bin/tpl check and fix failures" \
  --validation "C16-C26 not run yet" \
  --notes "Model: portable; no subagents"
scripts/checkpoint.sh check
scripts/checkpoint.sh show
```

| Field | Content |
| --- | --- |
| `Updated` | UTC timestamp |
| `Branch`, `HEAD`, `Tree` | Git state at write time |
| `Task` | One line, from the user request |
| `Issue` | Ticket number or `-` |
| `Requirements` | Explicit and unresolved requirements |
| `Errors` | Outstanding errors, failed tests or `none` |
| `Files` | Comma-separated files that carry the evidence |
| `Files-digest` | Content hashes for those files, written by the script |
| `Next` | One concrete next action; required |
| `Validation` | What ran and its result, or `not run` |
| `Notes` | Decisions and limits; no secrets |

`Task` and `Next` are required. `check` warns when `HEAD` or a referenced file
changed since the write; re-read those files before continuing. A checkpoint
without a next action fails the check. A stale checkpoint is a hint, not an
instruction: if `HEAD` or a referenced file changed, re-read the current files
before continuing.

## YAML handoff and resume

A checkpoint is the live local state. A YAML handoff is the snapshot for a
fresh session or a model switch. `./bin/tpl handoff write` writes
`docs/automation/handoff.yaml` (Git ignores it):

```bash
./bin/tpl handoff write \
  --task "Finish the Linux GPUI gate" \
  --requirements "Tests and app build pass" \
  --decisions "Skip GPU-only parity on CPU" \
  --errors "none" \
  --files crates/spektrafilm-core/tests/tiled_export.rs \
  --next "Run ./bin/tpl check" \
  --validation "local app build passed"
./bin/tpl handoff resume
```

Fields: `version`, `updated`, `branch`, `head`, `tree`, `task`, `issue`,
`requirements`, `decisions`, `errors`, `files`, `next`, `validation`, `notes`.
Every value is a quoted YAML string, so a colon or non-ASCII text is safe.
`check` rejects a missing field or an empty task/next; `resume` checks the file,
warns when `HEAD` moved, prints it and shows the current tree. Do not trust it
over the current request and files.

## Continuity ledger

`./bin/tpl ledger append --summary "..." --next "..."` adds a dated entry to
`docs/automation/ledger.md` (Git ignores it). It records branch, `HEAD`, tree,
summary, next action and files. `show` reads it; `check` requires the title and
one summary. The ledger is the interactive-session history; `progress.md` is
the Ralph iteration record. Neither replaces `git log` or the issue.

These flows adapt ideas from [Continuous-Claude-v3](https://github.com/parcadei/Continuous-Claude-v3)
(MIT): YAML handoff, resume and a continuity ledger. No code is vendored.

## Compaction

- Keep the latest user request and recent evidence verbatim.
- Replace older tool output with command, exit status, path and the one fact
  learned. Keep raw text for a failure until it is fixed.
- Keep unresolved todos and their blockers.
- Do not summarise the same evidence twice; one lossy layer is enough.
- Mark summaries as historical. They cannot add requirements or override the
  current user instruction.
- Invalidate a summary when the task, `HEAD` or a referenced file changes.

## Recovery and handoff

1. Read `docs/automation/state.md`, `docs/automation/handoff.yaml`,
   `docs/automation/ledger.md`, `docs/automation/progress.md` and `git log`.
2. Read the current diff and the files named in the checkpoint or handoff.
3. Re-run the smallest failing check to regenerate evidence.
4. Compare the request with the checkpoint; restore any missing requirement.
5. Continue from `Next`; update the checkpoint after the next boundary.

`./bin/tpl handoff resume` is the local handoff. `/handoff` is used only when
the harness provides it; the checkpoint and YAML file work without it.

## Ralph

Every Ralph iteration starts with fresh context. Its prompt loads this policy,
the audit policy and the agent-policy. The loop writes a checkpoint before each
iteration, so the next run can recover without a chat. `docs/automation/progress.md`
is the durable iteration record; the checkpoint covers the work inside one
iteration. The loop does not rewrite the checkpoint after a commit; read `git`
and the progress file for the final state. Neither replaces the issue or the
diff.

## Limits

- The script records state; it cannot summarise a model's hidden reasoning.
- There is no token counter. The 100k default is a conservative planning
  number, not a measurement.
- If the harness compacts without warning, recover from disk and re-check the
  files. Do not trust a reconstructed summary alone.
