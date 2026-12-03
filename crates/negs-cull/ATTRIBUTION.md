# Facet port attribution

The culling engine in this crate is a 1:1 port of Facet:

- Source: <https://github.com/ncoevoet/facet>
- Commit: `5ef9b43e9e4ba49ee5a382a5dbe62614330dc15d`
- Licence: MIT (reproduced below)

Ported files:

- `analyzers/technical.py`, `analyzers/image_cache.py` → `src/technical.rs`
- `processing/scorer.py` (`build_metric_vector`, `calculate_aggregate_logic`,
  `_calculate_scoring_penalties`, `fold_quality_weight`,
  `weighted_metric_contribution`, `normalise_percent_weights`) → `src/score.rs`
- `config/category_filter.py` → `src/category.rs`
- `config/percentile_normalizer.py` → `src/normalize.rs`
- `processing/burst_score.py` → `src/burst.rs`
- `analyzers/aesthetic_clip.py` → `src/aesthetic.rs`
- `config/scoring_config.default.json` (`categories`, `thresholds`,
  `penalties`, `normalization`, `scoring`, `burst_scoring`, `cull_profiles`) →
  the embedded defaults in `src/score.rs`, `src/normalize.rs` and
  `src/profiles.rs`

The OpenCV behaviour these formulas depend on (8-bit `BGR2GRAY` fixed point,
`BORDER_REFLECT_101`, the 3×3 Laplacian, 256-bin percentile arithmetic, the
Immerkaer noise kernel, HSV quantisation) is reproduced in `src/technical.rs`
so the port has no OpenCV dependency. `tests/fixtures/facet_parity.json` was
produced by running Facet's own analyzer at the commit above on synthetic
frames, and `tests/facet_parity.rs` compares this crate against it.

## MIT licence

MIT License

Facet — original project: https://github.com/ncoevoet/facet

Copyright (c) 2026 Nicolas Coevoet

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
