# Codebase docs

One page per crate in `docs/codebase/<crate>.md`. `make docs-gate` fails when a
crate's Rust files change without its page changing in the same branch, so the
pages stay honest as the engine moves.

Crates are grouped by job:

| Group | Crates |
|---|---|
| Image processing | `spektrafilm-core`, `spektrafilm-math`, `spektrafilm-model`, `spektrafilm-gpu`, `spektrafilm-shaders`, `spektrafilm-io` |
| Editor features | `negs-relight`, `negs-cull`, `negs-marks`, `negs-scopes`, `negs-borders-wasm` |
| Library and app support | `negs-library`, `negs-libraw`, `negs-app`, `spektrafilm-native` |
| Front-ends | `spektrafilm-cli`, `spektrafilm-wasm` |

A page records the crate's responsibility, its public surface, and what it must
not own. Keep it short enough to read before touching the crate.
