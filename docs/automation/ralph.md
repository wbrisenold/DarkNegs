# Ralph: bounded autonomous loop

`scripts/ralph.sh` runs a coding agent repeatedly, one ticket at a time, with a
fresh context each iteration and a persistent progress file. It never pushes,
merges, rebases or resets.

## Run it

```bash
scripts/ralph.sh --agent "codex exec" --iterations 3 --max-minutes 90
scripts/ralph.sh --agent "claude -p" --ticket 42
```

`--agent` is any command that reads a prompt on stdin. The loop picks one open
`ready-for-agent` issue on `wbrisenold/DarkNegs` whose blockers are closed.

## One iteration

1. The loop refuses to start on a dirty working tree. `.work/` and
   `web/sample/` are ignored here because they hold user assets that must
   never be committed.
2. Before the agent starts, the loop writes a local checkpoint with
   `scripts/checkpoint.sh` and ignores `docs/automation/state.md`.
3. The prompt names `AGENTS.md`, `docs/engineering/template-layer.md`,
   `docs/agents/audit.md`, `docs/agents/routing.md`,
   `docs/agents/context-management.md`, the default policy, the audit,
   context and discovery skills, and one startable `ready-for-agent` issue.
4. The agent runs a proportionate audit, implements and runs
   `./bin/tpl check`; it does not build or package the app and does not commit.
5. The loop runs the gate again, stages tracked edits plus new source files,
   commits with the issue number and title, then closes the issue with the
   commit in a comment. New user photos and LUTs (`.cube`, raw formats, JPEG,
   TIFF, HEIC, video) are never staged.

## Safeguards

| Limit | Default | Effect |
| --- | --- | --- |
| Iterations | 1 | Stops after N |
| Minutes | 60 | Stops when the budget is spent |
| Consecutive failures | 3 | Stops on the third |
| Free disk | 2 GB | Refuses to start below it |
| Clean tree | required | Refuses to start with uncommitted changes outside `.work/` and `web/sample/` |
| Exit status | - | Non-zero when any iteration failed |

A failed gate leaves the agent's changes in the tree. The next run refuses to
start until a person commits or reverts them. The loop uses RTK when it is
available and never installs a harness hook.

## Campaigns

One campaign at a time, tracked in a parent issue: destination, rubric, stage and open
findings. The running campaign for the GPUI app is
[`ralph-photo-editor.md`](ralph-photo-editor.md). It defines what "10/10" must prove
before the campaign advances.

## Progress and resumption

`docs/automation/progress.md` records iteration, issue and result. `git log` is
the commit record. `docs/automation/state.md` is the local checkpoint from the
start of the latest iteration; it is ignored by Git and is not an instruction.
Another session resumes from those records, not from a chat.
