# Validation

Status of the template layer. Checks are in `scripts/validate.sh`; run them with
`./bin/tpl check`. A row is Verified when its check passed on a commit that
contains the code it describes.

Last local run: 2026-12-10, Linux (Omarchy, x86_64): 27 of 27.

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
| No secrets in the layer | Verified | C12 |
| Vendored skill licence notice | Verified | C14 |
| `AGENTS.md` points at the layer | Verified | C15 |
| Audit, context and routing docs exist | Verified | C16, C21 |
| Model-neutral role pack | Verified | C17 negative fixture |
| Capability probe reports its level | Verified | C18 JSON checks |
| Checkpoint preserves task state | Verified | C19 sandbox run |
| Eval runner isolates the fixture | Verified | C20 stub run |
| Ralph loads audit and writes a checkpoint | Verified | C21 captured prompt and state |
| SDK adapter matches the roles | Verified | C22 contract checker |
| Markdown-only agent surface | Verified | C23 |
| Upstream and support record | Verified | C24 |
| Optional tmux helper | Verified | C25 |
| Validation map is current | Verified | C26 |
| Handoff, ledger and code map | Verified | C27 sandbox run |
| Fast CI gate | Verified | Template checks run 48650845925 at `0e6b3155` |

## Known limitations

- The gate is structural. It does not build or package the app; a green check
  says nothing about app behaviour. The app workflows record their own result.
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
- No model ran for the eval or SDK contract. CI tests the runner with a stub.
  The SDK adapter is documentation, not an installed runtime.
- UI behaviour is tested locally in isolated headless Sway with
  `tidynest/headless-wayland-harness` virtual pointer and keyboard input; GitHub
  CI does not run UI checks. A build or test result does not prove the screen.
- The code map is a bounded structural outline, not a call graph or impact
  analysis. Use the code graph for callers.

## Run log

| Date | Where | Result |
| --- | --- | --- |
| 2026-12-10 | local, Linux x86_64 | 13 passed, 0 failed at `d68dd6ac` |
| 2026-12-10 | GitHub Actions, Ubuntu | Template checks passed, run 48626859734 at `d68dd6ac` |
| 2026-12-10 | local, Linux x86_64 | 15 passed, 0 failed after the audit fixes |
| 2026-12-10 | GitHub Actions, Ubuntu | Template checks passed, run 48628036920 at `3b8b75a3` |
| 2026-12-10 | local, Linux x86_64 | 26 passed, 0 failed after the agent-layer alignment |
| 2026-12-10 | local, Linux x86_64 | 27 passed, 0 failed after adding handoff, ledger and code map |
| 2026-12-10 | GitHub Actions, Ubuntu | Template checks passed, run 48639837311 at `b90a8f6` |
| 2026-12-10 | GitHub Actions, Ubuntu | Template checks passed, run 48650845925 at `0e6b3155` |
| 2026-12-10 | GitHub Actions, all release targets | Release package build passed, run 48650845847 at `0e6b3155` |
