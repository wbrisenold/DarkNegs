# Validation

Status of the template layer. Checks are in `scripts/validate.sh`; run them with
`./bin/tpl check`. A row is Verified when its check passed on a commit that
contains the code it describes.

Last local run: 2026-12-10, Linux (Omarchy, x86_64): 15 of 15.

## Requirement status

| Requirement | Status | Evidence |
| --- | --- | --- |
| One command interface | Verified | C06; `./bin/tpl help` |
| Default policy names RTK, Ponytail and Caveman | Verified | C03 |
| Policy skills installed and pinned | Verified | C04, C05 |
| Structural gate | Verified | C01, C06, C08 |
| Ralph cannot push or hard-reset | Verified | C09 static check |
| Ralph refuses a dirty tree | Verified | C11 sandbox run |
| Ralph closes each ticket and leaves a clean tree | Verified | C13 sandbox run: two tickets, two commits, two closes |
| New documentation links resolve | Verified | C10 |
| No secrets in the new layer | Verified | C12 |
| Vendored skill licence notice | Verified | C14 |
| `AGENTS.md` points at the layer | Verified | C15 |
| Fast CI gate | Verified | Runs 48626859734 (`d68dd6ac`) and 48628036920 (`3b8b75a3`) |

## Known limitations

- The gate is structural. It does not build or package the app; a green check
  says nothing about app behaviour. The macOS CI workflow owns that.
- `./bin/tpl test` runs the Swift statistics check only on macOS. Elsewhere it
  reports the check as not run, never as passed.
- Lint and format checks run in CI (`ruff`, `clippy`); the local command says so
  instead of faking a pass.
- The RTK harness hook is optional here. `scripts/rtk.sh ensure` installs the
  binary; `scripts/rtk.sh hook` changes harness configuration and is left to a
  person.
- Ralph's happy path ran against a stubbed `gh`, not this repository's tracker:
  two iterations, two tickets, two commits, two closes. A real issue was not
  closed by this session.
- No UI behaviour was checked. The user verifies the screen.

## Run log

| Date | Where | Result |
| --- | --- | --- |
| 2026-12-10 | local, Linux x86_64 | 13 passed, 0 failed at `d68dd6ac` |
| 2026-12-10 | GitHub Actions, Ubuntu | Template checks passed, run 48626859734 at `d68dd6ac` |
| 2026-12-10 | local, Linux x86_64 | 15 passed, 0 failed after the audit fixes |
| 2026-12-10 | GitHub Actions, Ubuntu | Template checks passed, run 48628036920 at `3b8b75a3` |
