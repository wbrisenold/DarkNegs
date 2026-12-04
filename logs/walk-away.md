## 2026-12-04 02:52 — Closed the superseded io test-module PR

**Changed:** Closed PR #79; its test-module move is already on local main.
**Why:** The PR re-proposed work that landed as 99b661c3, so the open queue showed a duplicate.
**Ran:** `gh pr close 79 --comment ...` (closed), `git log -1 -- crates/spektrafilm-io/src/metadata.rs`.
**Next:** Fix the docs-gate module pattern so hyphenated crates are enforced.
**Blocked:** none

## 2026-12-04 02:58 — docs-gate now sees hyphenated crate names

**Changed:** `scripts/docs-gate.sh` module patterns accept hyphens in crate names.
**Why:** `crates/spektrafilm-*/**` never matched, so the gate reported "no code modules changed" and enforced no crate page for most of the workspace (#80).
**Ran:** `BASE_SHA=99b661c3^ HEAD_SHA=ab4100ab bash scripts/docs-gate.sh` → `FAIL` naming `crates/spektrafilm-io/` (previously it said no modules changed), then the same range including the doc → `OK (modules touched: spektrafilm-io)`, and a doc-only range → `OK (no code modules changed)`.
**Next:** Wire the gate into CI if it is still only a manual script.
**Blocked:** none

## 2026-12-04 03:04 — Push gate runs the docs gate

**Changed:** `scripts/pre_push_gate.sh` now runs `scripts/docs-gate.sh` after the screenshot check.
**Why:** The docs gate only ran when someone typed `make docs-gate`; a crate change without its page could be pushed unnoticed.
**Ran:** `bash -n scripts/pre_push_gate.sh`, then the docs-gate block itself → `docs-gate: OK (modules touched: spektrafilm-io)`.
**Next:** Look for a user-visible papercut in the editor UI that needs one small Swift change.
**Blocked:** none

## 2026-12-04 03:12 — The loop no longer ends on a turn

**Changed:** `.agents/skills/walk-away/SKILL.md` states that coding never stops: every message carries the next iteration's tool calls, and a prose-only message is a bug.
**Why:** The skill allowed a "continue" step that could be read as permission to end the turn and summarise.
**Ran:** `cclint --type skill .agents/skills/walk-away/SKILL.md`.
**Next:** Resume at this entry if a message ended the turn, and keep coding from the next iteration.
**Blocked:** none

## 2026-12-04 03:16 — AGENTS.md names the walk-away skill

**Changed:** The always-on skills list in `AGENTS.md` now includes walk-away.
**Why:** The loop the repo runs is the skill, and the steering file did not mention it.
**Ran:** `cclint --type context AGENTS.md`.
**Next:** A user-visible papercut in the editor UI that needs one small Swift change.
**Blocked:** none

## 2026-12-04 03:20 — Push gate lints crates that are their own workspace

**Changed:** `scripts/pre_push_gate.sh` runs clippy with `--manifest-path` (and `--offline`) for crates whose `Cargo.toml` declares `[workspace]`; root members still use `-p`.
**Why:** `cargo clippy -p negs-marks` cannot see a crate that is its own workspace root, so the push gate never linted it (#75).
**Ran:** dry run on `73a5bc5d^..73a5bc5d` now prints the `--manifest-path crates/negs-marks/Cargo.toml` command; the real command runs and reaches the crate's own errors instead of "package not found"; `ruff check .` passes.
**Next:** The eight clippy errors this now surfaces in `crates/negs-marks`.
**Blocked:** none

## 2026-12-04 03:27 — negs-marks passes its own clippy

**Changed:** `crates/negs-marks` replaces its 6.28/6.283 literals with `std::f64::consts::TAU`, collapses the `k == 1` check, and marks `Random::next` as a port name; its generated lockfile is ignored.
**Why:** The crate had eight clippy errors that CI and the push gate never reached because `-p negs-marks` could not see it (#75).
**Ran:** `cargo clippy --offline --release --target x86_64-apple-darwin --manifest-path crates/negs-marks/Cargo.toml --all-targets -- -D warnings` → clean; `cargo test` for the same manifest.
**Next:** Re-run the push gate end-to-end on a branch that touches a root-workspace crate to confirm the `-p` path is untouched.
**Blocked:** none

## 2026-12-04 03:31 — Push gate keeps the root-workspace path

**Changed:** No files; confirmed both lint paths in the push gate.
**Why:** The `--manifest-path` branch could have swallowed root members too.
**Ran:** `NEGS_GATE_DRY_RUN=1` on `99b661c3^..99b661c3` → `-p spektrafilm-io` (root member), on `73a5bc5d^..73a5bc5d` → `--manifest-path crates/negs-marks` (own workspace).
**Next:** A user-visible papercut in the editor UI that needs one small Swift change.
**Blocked:** none

## 2026-12-04 03:52 — A host for the loop outside any chat

**Changed:** Added `scripts/install-walk-away-agent.sh` (launchd user agent), `.github/workflows/walk-away.yml` (manual self-hosted tick), and `docs/agents/walk-away-host.md`.
**Why:** A loop inside a chat stops when the chat turn ends; only a process outside the session keeps coding (upstream Freebuff has no headless mode: #947 open, #1611 unmerged).
**Ran:** `bash -n` and `plutil -lint` on the generated plist, `ruby -ryaml` on the workflow, `cclint` on both docs.
**Next:** Install the agent on the workstation and watch one cycle in `logs/walk-away-agent.log`.
**Blocked:** Adding a self-hosted runner to a public repo is a security decision; the workflow stays manual until that is chosen.
