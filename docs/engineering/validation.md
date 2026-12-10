# Validation

Status of the template layer. Checks are in `scripts/validate.sh`; run them with
`./bin/tpl check`. A row is Verified when its check passed on a commit that
contains the code it describes.

Last local run: 2026-12-10, Linux (Omarchy, x86_64): 13 of 13.

## Requirement status

| Requirement | Status | Evidence |
| --- | --- | --- |
| One command interface | Verified | C06; `./bin/tpl help` |
| Default policy names RTK, Ponytail and Caveman | Verified | C03 |
| Policy skills installed and pinned | Verified | C04, C05 |
| Structural gate | Verified | C01, C06, C08 |
| Ralph is bounded and safe | Verified | C09, C11 |
| Ralph refuses a dirty tree | Verified | C11 sandbox run |
| New documentation links resolve | Verified | C10 |
| No secrets in the new layer | Verified | C12 |
| `AGENTS.md` points at the layer | Verified | C13 |
| Fast CI gate | Verified after push | `.github/workflows/template-checks.yml` |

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
- Ralph was tested for the dirty-tree refusal only. Its happy path and issue
  closing have not run against this repository's issue tracker.
- No UI behaviour was checked. The user verifies the screen.

## Run log

| Date | Where | Result |
| --- | --- | --- |
| 2026-12-10 | local, Linux x86_64 | 13 passed, 0 failed |
