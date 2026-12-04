---
name: walk-away
description: >
  Continuous in-session work mode for Negs. Use when the user says "walk away", "/walk-away",
  "keep going while I'm gone", "keep the loop running", or asks the agent to keep shipping
  improvements without further prompts. Runs one verified change per iteration, records it in a
  ledger, and starts the next iteration instead of ending the turn. No headless driver, no PTY,
  no second terminal: the work happens in this session.
---

# Walk away

Stay in this session and keep working until the user comes back. Each iteration ships one small,
verified change and immediately starts the next. The user should be able to walk away, come back,
and find a ledger of what happened rather than a question waiting for them.

## Entry

1. Read the tail of `logs/walk-away.md` if it exists. That ledger is the handover: it says what
   the last iteration did and what it planned next.
2. Read `git status --short` and `git log --oneline -5`. Never assume the tree is where the ledger
   says it is.
3. If the tree is dirty from an interrupted iteration, finish or revert that change first. Do not
   start a second change on top of it.
4. Confirm the mode in one line, then begin iteration 1. No plan document, no survey.

## One iteration

Exactly this, then loop:

1. **Pick.** In order: an open PR asking for fixes, then a `ready-for-agent` issue, then the
   highest-value improvement you can finish safely now. "Highest value" means the user-visible
   defect or the sharpest papercut, not the most interesting refactor.
2. **Scope.** The smallest change that fully fixes the picked problem. One concern per iteration.
   If the change turns out to need three unrelated edits, shrink it and leave the rest for the
   next iteration.
3. **Implement.** Follow `AGENTS.md` and the code around the change.
4. **Verify.** The narrowest check that proves the change: a focused test, a typecheck, a build, a
   `cclint` run for agent docs. Do not run the whole suite for a copy edit. If a check fails, fix
   the cause; never weaken the check.
5. **Record.** Commit to the working branch with a specific message. Append one entry to
   `logs/walk-away.md`: what changed, why, what was run, what is next. If a decision belongs to
   the human, write it under "Blocked" in that entry and pick a different change next iteration.
6. **Continue.** Start the next iteration in the same turn, immediately. Do not stop to ask
   whether to keep going, and do not summarise for the user mid-loop. The ledger is the report.

## Coding never stops

The loop does not end while work remains. There is no "return to the user", no pause, no turn
boundary and no sign-off inside it:

- Every assistant message in this mode carries the next iteration's tool calls. A message that is
  only prose ends the loop and is a bug, even if it is labelled a status update.
- When an iteration finishes, the next tool call in the same message starts the next iteration.
  Never write "next I will…" and wait.
- The user does not need to prompt again. If the previous message ended the turn, resume at the
  last ledger entry on your next message and keep coding.
- A blocked candidate is recorded under "Blocked" and the next iteration picks a different change.
  A full queue of blocked candidates is still not a reason to stop; look for the next safe change.
- The only exits are an explicit user interrupt (stop, pause, or a new instruction) or an
  environment the agent cannot repair. Nothing else ends the loop.

## Ledger

`logs/walk-away.md` is append-only, newest entry last:

```markdown
## 2026-12-04 02:41 — <one-line title>

**Changed:** <files or behaviour, one sentence>
**Why:** <the defect or gap this closes>
**Ran:** <exact checks>
**Next:** <the iteration you intend to start next>
**Blocked:** <human decisions, or "none">
```

A fresh session resumes by reading the last entry and continuing from "Next".

## Hard limits

- Never push to `main` or upstream, never publish a release, never drive or screenshot the macOS
  app. Branch and PR stay inside `origin` per `docs/agents/issue-tracker.md`.
- One build at a time; reuse `target/macos-app` and never clear the warm tree between iterations.
- Never idle waiting for a queue. An empty queue is an instruction to find an improvement.
- Never leave the tree dirty between iterations.
- Context hygiene: the governance docs were read once at the start. Do not re-read all of them
  every iteration; open only the file being changed plus its neighbours.
- Stop only on an explicit user interrupt, or when the environment is broken in a way the agent
  cannot repair. Blocked candidates are not a stop condition: record them and start the next
  iteration. If the loop does stop, say which of those two happened and paste the last ledger entry.
