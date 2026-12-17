# Ralph campaign: the photo editor

Destination: `app/` is the best desktop photo editor we can evidence, and it can be
shown to OpenAI's leadership or to a head of state without an excuse. Work runs in
three stages, and each stage ends on an audit, not on a feeling.

"Best" is the direction, not a claim. A 10 on an axis means no finding worth filing
on that axis at that commit, with the evidence attached. It does not mean the best
in the world, and no stage score is shown to an audience; Stage 2 is the gate for
that.

The loop is [`scripts/ralph.sh`](../../scripts/ralph.sh), mechanics in
[`ralph.md`](ralph.md). It takes one open `ready-for-agent` issue whose native
blockers are closed, implements it, runs `./bin/tpl check`, commits and closes it.
It never pushes. The campaign epic holds the state and links the scoreboard;
[`progress.md`](progress.md) holds the iteration log.

An **audit** reads code and evidence, changes nothing, and files findings as
tickets ([issue tracker](../agents/issue-tracker.md)). A **score** is one axis,
0 to 10, and names its evidence: a command and its result, a file and line, or
"owner's look, pending".

## Stage 1: score 10/10 twice

| Axis | A 10 means |
| --- | --- |
| Spec | Every requirement in the audited scope is met, and nothing unasked was added. |
| Design | The right owner does the work, existing code is reused, the change is the smallest that works, and no dependency arrived without a reason. |
| Correctness | A command the owner can rerun proves the behaviour; local isolated headless Sway UI testing covers the screen; no failure is silent. |
| Quality | House comment style, no dead code, no debug leftovers, `./bin/tpl check` green, and app code built by CI or by an owner-run `./bin/tpl build`. |
| Result | A fixed sample set develops and exports to the expected pixels: a named test or hash, correct depth, colour space and metadata, and no clipping the reference does not have. |
| Workflow | Open to export takes a counted number of steps and a measured time on this host; the keyboard alone reaches the same result; undo and redo hold. |

Calibration. A 10 is no finding worth filing on the axis. An open finding on the
axis caps it at 9. A check that was not run caps it at 8. A defect a person would
notice in the first five minutes, or a missing requirement, caps it at 7. No
evidence means 0. Scores never round up.

Gate: 10 on all six axes, on one commit, in two audits in a row. The second audit
starts in a fresh session and must state that it read no earlier audit report; it
writes its own report file. Fresh context is not independent review, and the report
says which one it was.

Loop, and it advances by itself:

1. An audit ticket names one or more areas and the commit.
2. The audit scores, writes `docs/audit/<date>-audit-<n>.md`, updates
   [`docs/audit/scoreboard.md`](../../docs/audit/scoreboard.md), and files every
   finding from the audit template with evidence and a runnable acceptance check.
3. The same audit files the next audit ticket: Stage 1 again after one clean pass,
   or Stage 2 after two. It sets a native blocker from that ticket to every finding
   it filed, so the loop cannot pick the audit before the findings close:

   ```bash
   audit=$(gh issue create --repo wbrisenold/DarkNegs --title "Audit pass N: …" \
     --body-file /tmp/audit.md --label ready-for-agent | sed 's|.*/||')
   for finding in 120 121; do
     gh api graphql -f query='mutation($i:ID!,$b:ID!){addBlockedBy(input:{issueId:$i,blockingIssueId:$b}){issue{number}}}' \
       -F i="$(gh issue view "$audit" --repo wbrisenold/DarkNegs --json id -q .id)" \
       -F b="$(gh issue view "$finding" --repo wbrisenold/DarkNegs --json id -q .id)" >/dev/null
   done
   ```

4. Ralph drains the findings, then the next audit becomes startable. Repeat until
   the scoreboard shows two clean audits on one commit.

A queue with no startable ticket and no filed audit is a stopped campaign; the epic
says which stage it stopped in and why.

## Stage 2: presentation-ready

Two audiences: a demo to OpenAI's leadership, and a briefing to a head of state.
Both need the same properties, and the second needs them proven.

| Axis | A 10 means |
| --- | --- |
| Reliability | Cold start from the documented command, no crash, no network needed, and two exports of the same photograph produce the same `sha256sum`. |
| Trust | No telemetry and no outbound request; a demo run with networking down completes; originals are untouched; the only writes are sidecars and exports the person asked for. |
| Legibility | Readable on a 1080p screen share: no debug overlay, bench surface, placeholder text or unlicensed asset on screen; the type and the labels survive compression. |
| Provenance | Every LUT, model and font has its licence in the repo; `git ls-files` holds no user photo; CI builds the artifact that is shown, and its commit is named. |
| Story | A timed five-minute script, cull then develop then export, whose result a non-photographer can see is better. The script lives in `docs/audit/` and survives a cold run. |

Gate: 10 on all five, on one commit, evidence per axis. The screen is tested
locally in isolated headless Sway with `tidynest/headless-wayland-harness`;
record the commands and screenshots.

## Stage 3: audit the audit

Run Stage 2 again from a different fresh session, against the same rubric and the
same commit, and read no Stage 2 report first. Compare axis by axis. A disagreement
is a defect in the audit: settle it with evidence and run the stage again. Gate:
both audits score 10/10, or one written disagreement names the evidence that settled
it. The Stage 3 ticket is filed by the second clean Stage 2 audit.

## Rules for every stage

- The audit files tickets and changes no code.
- A finding without evidence and a runnable acceptance check is dropped.
- `ready-for-human` for decisions only a person can settle.
- `needs-decision` stops the loop for the owner.
- Ralph iterations do not build or package the app; its prompt forbids it. App
  evidence is CI, or `./bin/tpl build` run by a person, and the report says which.
- Ralph never pushes, merges, rebases or resets. The owner pushes, tags and demos.
- These scores are judgment. The evidence list is the guard, so a score without
  evidence is a zero.

## Run it

```bash
scripts/ralph.sh --agent "codex exec" --iterations 12 --max-minutes 600
```

`--agent` is any command that reads the prompt on stdin, for example `codex exec`
or `claude -p`. The loop takes the next startable ticket; the audit tickets keep
the queue fed.

## Stop

- No startable ticket and no audit to file: stop, and say why in the epic.
- Three failed iterations, or a failure left uncommitted changes: stop for a person.
- Two clean audits of a stage: the next audit ticket moves to the following stage.
- Presentation gate passed twice: the campaign is done. The owner decides what to
  tag, publish or demo.
