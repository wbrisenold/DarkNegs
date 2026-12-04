# spektrafilm-native

The macOS app's engine sidecar: a private, serial JSON-lines protocol on stdout
(diagnostics on stderr; EOF releases every cache) that renders, saves, reports
print balance, scores culls and writes scopes for the SwiftUI client.

- **Owns** the command set in `src/main.rs`, the render pipelines in
  `pipelines.rs` and the scope writer in `scopes.rs`.
- **Depends on** `spektrafilm-core`, `spektrafilm-gpu`, `spektrafilm-io`,
  `spektrafilm-math`, `negs-relight`, `negs-cull`, `negs-scopes`.
- The protocol is a public interface for the app: add fields, never repurpose
  one. Inputs only Facet's models could supply (CLIP aesthetic, IQA, face
  analysis) stay absent rather than becoming a guessed value.

`make docs-gate` requires this page in the same branch as any
`crates/spektrafilm-native/**/*.rs` change.
