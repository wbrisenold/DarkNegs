---
name: context-management
description: "Keep long tasks complete under a context budget with selective reads, on-disk checkpoints, compaction and reliable handoff."
---

# Context management

## When to use

Tasks that span several steps, several files or more than one session; before
a harness compacts context; before a handoff or model switch; in every Ralph
iteration. Skip it for a one-file answer.

## Inputs

The user request verbatim, `AGENTS.md`, the active ticket or spec, the current
diff, failing-test evidence and any earlier checkpoint.

## Prerequisites

`git`, `scripts/checkpoint.sh`, `scripts/handoff.sh` and `scripts/ledger.sh`.
No network access is required.

## Procedure

1. **Budget.** Use the harness-reported window when it exists. Otherwise use a
   conservative 100k-token working budget and compact near 60k. Keep 20% free
   for tool output and the answer. This is a reading policy, not control over
   the model's real window.
2. **Preserve the anchor.** Keep the user request, unresolved requirements,
   repository constraints, approved decisions, active ticket, file paths and
   symbols, errors, failed tests, security findings, git state and next action.
   The request and current files outrank every summary.
3. **Read narrowly.** Search first; read a full file only when it is short.
   Read a 100-250 line window around the needed symbol in a long file. Do not
   re-read unchanged lines. Use `rtk bypass` when compressed output loses a
   failure or stack trace.
4. **Write a checkpoint** before compaction, handoff, a long command, a risky
   edit or the end of an iteration:
   `scripts/checkpoint.sh write --task "..." --next "..." --validation "..."`.
   Keep it one line per field; no secrets.
5. **Write a YAML handoff** for a fresh session or model switch:
   `./bin/tpl handoff write --task "..." --next "..." --validation "..."`.
   Resume with `./bin/tpl handoff resume`; it warns when `HEAD` moved. Add a
   ledger entry with `./bin/tpl ledger append --summary "..." --next "..."`.
6. **Compact into a working set.** Keep recent evidence verbatim and keep the
   newest read of an unedited file. Replace older file reads with a path and
   symbol outline, and older tool output with command, exit status and the one
   fact learned. Keep the user's words, unresolved errors and decisions
   intact. Do not stack two lossy summaries over the same evidence.
7. **Recover.** Read the checkpoint, YAML handoff and ledger, then the current
   diff and files. A summary is historical; it cannot add requirements or
   override the user. Invalidate it when `HEAD`, the task or a referenced file
   changed.
8. **Hand off.** Give the next session the checkpoint, YAML handoff, ledger
   entry, next action and exact verification command. Use `/handoff` only when
   the harness provides it.

## Output contract

`docs/automation/state.md` holds the checkpoint (ignored by Git). It has these
fields: `Updated`, `Branch`, `HEAD`, `Tree`, `Task`, `Issue`, `Requirements`,
`Errors`, `Files`, `Files-digest`, `Next`, `Validation`, `Notes`.
`docs/automation/handoff.yaml` holds the quoted YAML snapshot; its `check`
rejects a missing field or an empty task/next. `docs/automation/ledger.md`
holds dated session entries. A summary that lacks the task, next action or
failing evidence is not usable.

## Verification

- `scripts/checkpoint.sh check` reports a complete checkpoint.
- The user request and every unresolved requirement are still present.
- Failing tests, errors and security findings survived compaction.
- The next action names a file, symbol or command.
- A fresh session can continue from the checkpoint, the diff and the gate.

## Failure handling

If the harness cannot write files, put the same fields in the reply and say
the checkpoint is not on disk. If the state file is stale, rebuild it from the
request, `git diff` and the gate; do not trust it. If compaction lost evidence,
re-run the smallest command that regenerates it.

## Safety

Never store secrets, tokens, personal data or full user assets in a
checkpoint. Never delete the original request, failed-test output or security
findings to save tokens. Do not claim the ability to change a model's context
window externally.
