# App audit — 2026-12-04

## Pass 0 — removal surfaces

Run right after the unattended loop was removed. Checked: `make help` lists only the
remaining targets (help, test, lint, format, ci, docs-gate, clean); every shell script parses
(`bash -n`); `ruff check scripts tools`; `cclint --type context` on `AGENTS.md` and
`CLAUDE.md`; no instruction file or Makefile target still names the removed launcher, headless
driver or launchd host.

Findings, all filed and drained:

- **#95** the cost script sourced a removed `agent.config` and lost its cap: now reads
  `AGENT_MAX_DAILY_USD` only and says so when unset.
- **#96** `.claude/commands/review-prs.md` pointed three times at the removed
  `docs/unattended-rules.md`: references replaced with the surviving checks and label rules.
- **#97** `STATUS.md` still advertised a working loop: the row now says removed.

Historical plan files that mention the removed driver stay as records.

## Pass 1 — core conversion and pipeline

Read `convert.rs`, the convert entry points in `pipeline.rs` and the convert params in
`params.rs`; ran the crate's library tests.

**#100 — a broken calibration string silently became the identity matrix.** `FilmConverter::new`
parsed `film_render.convert.calibration` with a lenient parser whose own test asserted
`"a b c"` → identity, so a typo converted with no calibration and no error. Shipped presets are
all valid (a scan of `data/**/*.json` found 2 calibration strings, 0 invalid). Fixed in
`16bbc87c`: a strict parse in `FilmConverter::new` returns an error naming the field, with a
unit test that a broken string is rejected. The lenient public parser keeps its documented
identity fallback.

Checked, no finding:

- `parse_calibration_matrix` itself behaves as documented (nine finite numbers, else identity).
- `sample_base_rgb` clamps the percentile and falls back to all finite pixels when none clear
  the threshold; an empty or all-NaN frame yields zero rather than a panic.
- `convert_image` converts in parallel chunks and allocates nothing per pixel.
- `density_range` falls back to 3.0 when a film's curves are flat instead of dividing by zero.
- The NaN saturation in `forward_jac` keeps the solve finite instead of propagating NaN.

Verification: `cargo test -p spektrafilm-core --lib --target x86_64-apple-darwin
--target-dir target/macos-app` — 167 passed, 0 failed, 1 ignored, including the new test.

## Areas still to audit

Film edge, tiling and tiled export; IO, metadata and CLI; web workspace and native helper;
SwiftUI library and editor; docs, guidance, tests and fixtures.
