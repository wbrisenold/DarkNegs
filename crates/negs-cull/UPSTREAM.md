# Keeping the port in step with Facet

The crate mirrors [Facet](https://github.com/ncoevoet/facet) at the commit in
`FACET_COMMIT` (`src/lib.rs`). Upstream moves; the port is expected to follow.

## Check for drift

```sh
python3 scripts/facet_upstream_check.py          # compares against main
python3 scripts/facet_upstream_check.py <branch>
```

Exit 0: no mirrored file changed. Exit 1: upstream changed something the port
mirrors; the script names the files and the compare URL.

## Porting an upstream change

1. Read the upstream diff for each named file.
2. Change the matching Rust module, keeping Facet's names, formulas and
   constants; no reinterpretation.
3. Bump `FACET_COMMIT` in `src/lib.rs` and the source line in `README.md`.
4. If a displayed number can change, extend `tests/fixtures/facet_parity.json`
   by running Facet's own analyzer on the new case, never by transcribing it.
5. `cargo test -p negs-cull` and `cargo clippy -p negs-cull --all-targets -D warnings`.

The default configuration's categories, weights and modifiers are data from
`config/scoring_config.default.json`; take a change there value for value.

## What the app must keep supplying

Facet's model-backed metrics (`aesthetic` from CLIP/SigLIP, `liqe`,
`aesthetic_iaa`, `face_quality_iqa`, face analysis, subject placement) are
inputs, never recomputed here. An input the app cannot measure stays absent,
which leaves its weight contributing nothing; it is never replaced by a
different model's number.
