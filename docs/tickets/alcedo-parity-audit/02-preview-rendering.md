# 02: Make preview and JPEG rendering fast and high quality

**What to build:** GPU-cached, coalesced preview rendering with visible-region computation, correct JPEG dimensions/quality, export progress, and understandable failure explanations.

**Blocked by:** None

**Status:** ready-for-agent

- [ ] Audit against AlcedoStudio GPU-cached DAG rendering, visible-region computation, preview fallback, and export queue behavior.
- [ ] Measure engine and end-to-end timings with dimensions and build mode.
- [ ] Repeat audit/fix until every audit section scores 10/10; do not close earlier.

