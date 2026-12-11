# Campaign scoreboard

One owner for the campaign's numbers. The audit ticket writes this file; the epic
links it; the reports under `docs/audit/` hold the evidence. Charter:
[`docs/automation/ralph-photo-editor.md`](../automation/ralph-photo-editor.md).

Scores are 0 to 10 per axis. A 10 needs attached evidence, no open finding on the
axis and every check run. The same commit is required for the two clean passes.

## Stage 1: score 10/10 twice

- Commit: `5c9902aa` (audit pass 1, 2026-12-11)
- Clean audits in a row: 0 of 2
- Pass 1 is **partial and not counted**: four axes, focused source reading, no
  build or UI evidence, and it inherited findings #105–#108 instead of filing
  new ones. Result and Workflow are unscored. Pass 2 completes the six-axis
  baseline.
- Open findings: #105–#107; #108 is fixed in `f9952233` and tested in CI

| Axis | Score | Evidence | Report |
| --- | --- | --- | --- |
| Spec | 7 | Pass 1 report; limited coverage | [audit 1](2026-12-11-audit-1.md) |
| Design | 7 | Pass 1 report; limited coverage | [audit 1](2026-12-11-audit-1.md) |
| Correctness | 5 | Findings #105–#107; #108 fixed and tested in CI | [audit 1](2026-12-11-audit-1.md) |
| Quality | 6 | Pass 1 did not score the gate it later ran | [audit 1](2026-12-11-audit-1.md) |
| Result | - | not scored | - |
| Workflow | - | not scored | - |

## Stage 2: presentation-ready

- Commit:
- Clean audits in a row: 0 of 2
- Open findings: none filed yet

| Axis | Score | Evidence | Report |
| --- | --- | --- | --- |
| Reliability | - | - | - |
| Trust | - | - | - |
| Legibility | - | - | - |
| Provenance | - | - | - |
| Story | - | - | - |

## Stage 3: audit the audit

- Commit:
- Agreeing audits: 0 of 2
- Open disagreements: none

## Decisions waiting on the owner

None.
