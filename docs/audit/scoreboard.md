# Campaign scoreboard

One owner for the campaign's numbers. The audit ticket writes this file; the epic
links it; the reports under `docs/audit/` hold the evidence. Charter:
[`docs/automation/ralph-photo-editor.md`](../automation/ralph-photo-editor.md).

Scores are 0 to 10 per axis. A 10 needs attached evidence, no open finding on the
axis and every check run. The same commit is required for the two clean passes.

## Stage 1: score 10/10 twice

- Commit: `5c9902aa` (baseline audit, 2026-12-11)
- Clean audits in a row: 0 of 2
- Open findings: #105–#108

| Axis | Score | Evidence | Report |
| --- | --- | --- | --- |
| Spec | 7 | Baseline report | [2026-12-11 baseline](2026-12-11-baseline.md) |
| Design | 7 | Baseline report | [2026-12-11 baseline](2026-12-11-baseline.md) |
| Correctness | 5 | Findings #105–#108 | [2026-12-11 baseline](2026-12-11-baseline.md) |
| Quality | 6 | No gate yet | [2026-12-11 baseline](2026-12-11-baseline.md) |
| Result | - | - | - |
| Workflow | - | - | - |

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
