# Ralph campaign: the photo editor

Destination: `app/` is the best desktop photo editor we can evidence, not claim, and
it can be shown to OpenAI's leadership or to a head of state without an excuse.
The work runs in three stages. Each stage ends on a clean audit, not on a feeling.

The loop is [`scripts/ralph.sh`](../../scripts/ralph.sh); its mechanics are in
[`ralph.md`](ralph.md). It takes one open `ready-for-agent` issue, implements it,
runs `./bin/tpl check`, commits and closes the issue. It never pushes. The campaign
epic holds the state; [`progress.md`](progress.md) holds the iteration log.

An **audit** reads code and evidence, changes nothing, and files findings as tickets
([issue tracker](../agents/issue-tracker.md)). A **score** is one axis, 0 to 10, and
names its evidence: a command and its result, a file and line, or "owner's look,
pending".

## Stage 1: score 10/10 twice

The four axes are the reviewer's:

| Axis | A 10 means |
| --- | --- |
| Spec | Every requirement in the audited scope is met, and nothing unasked was added. |
| Design | The right owner does the work, existing code is reused, the change is the smallest that works, and no dependency arrived without a reason. |
| Correctness | A command the owner can rerun proves the behaviour; anything only a screen can settle says so; no failure is silent. |
| Quality | House comment style, no dead code, no debug leftovers, `./bin/tpl check` green and the app build green when app code changed. |

Gate: 10 on all four axes, on one commit, twice in a row. The second audit starts
from a fresh context and re-reads the code; it does not read the first report.

Loop:

1. File one audit ticket. One area per ticket: startup, canvas, library, develop,
   export, settings, docs. The ticket says which area and which commit.
2. Run the audit. File every finding from the audit template, with evidence and a
   runnable acceptance check. Update the epic. Change no code.
3. Drain the findings with Ralph, one ticket per iteration.
4. Audit again. Repeat until two consecutive clean audits sit on the same HEAD.

The aim is the best editor, not a high score. When a 10 would mean "good enough",
the audit files the finding that makes it better and the score stays below 10.

## Stage 2: presentation-ready

Two audiences: a demo to OpenAI's leadership, and a briefing to a head of state.
Both need the same properties, and the second needs them proven.

| Axis | A 10 means |
| --- | --- |
| Reliability | Cold start from the documented command, no crash, no network needed, and an export that is byte-identical when repeated. |
| Trust | No telemetry, no outbound request, no photograph or sidecar leaves the machine; originals untouched; the only writes are sidecars and exports the person asked for. |
| Legibility | Readable on a 1080p screen share, with no debug overlay, bench surface, placeholder text or unlicensed asset on screen. |
| Provenance | Licences for every LUT, model and font are in the repo, no user photo is committed, and CI builds the artifact that is shown. |
| Story | A five-minute script, cull then develop then export, whose result a non-photographer can see is better. |

Gate: 10 on all five axes, on one commit, evidence listed per axis. The screen stays
the owner's to confirm; an agent never drives or screenshots the app.

## Stage 3: audit the audit

Run Stage 2 again from a different fresh context, against the same rubric and the same
commit, without reading the first Stage 2 report. Compare axis by axis. A disagreement
is a defect in the audit: settle it with evidence and run the stage again. Gate: both
audits score 10/10, or one written disagreement names the evidence that settled it.

## Rules for every stage

- The audit files tickets and changes no code.
- A finding without evidence and a runnable acceptance check is dropped.
- `ready-for-human` for anything only a screen can settle.
- `needs-decision` stops the loop for the owner.
- Every iteration runs `./bin/tpl check`; app code also runs `./bin/tpl build`.
  CI is the release gate after a push.
- Ralph never pushes, merges, rebases or resets.
- These scores are judgment. The evidence list is the guard, so a score without
  evidence is a zero.

## Run it

```bash
scripts/ralph.sh --agent "codex exec" --iterations 12 --max-minutes 600
```

`--agent` is any command that reads the prompt on stdin, for example `codex exec`
or `claude -p`. A run takes the next startable `ready-for-agent` issue. After it
drops the queue, file the next audit ticket from the epic.

## Stop

- No startable ticket, and no audit to file: stop.
- Three failed iterations, or a failure left uncommitted changes: stop for a person.
- Two clean audits of a stage: move to the next stage.
- Presentation gate passed twice: the campaign is done. The owner decides what to
  tag, publish or demo.
