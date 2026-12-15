# 11: Stop canvas dragging on pointer release

**What to build:** Releasing the mouse always ends image movement, including focus loss, cancellation, rapid motion, multi-button input, zoom, and comparison.

**Blocked by:** None

**Status:** ready-for-agent

- [ ] Audit against AlcedoStudio comparison shared zoom/pan and pointer lifecycle behavior.
- [ ] Add regression coverage for every pointer exit path.
- [ ] Repeat audit/fix until every audit section scores 10/10; do not close earlier.

