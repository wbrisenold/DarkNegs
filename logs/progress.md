# Negs — progress log

Plain-English record of what the agent shipped. Newest last.

## 2026-12-04 — Culling ported from Facet

**What it does:** The library can score photos the way Facet does and sort them
into Facet's categories.
**How:** Facet's scorer was ported into a Rust crate; the app sends measurements
to it and shows the result.
**Why:** Culling now behaves like the tool the workflow already uses.
**Status:** Merged locally, not pushed.
**PR:** none

## 2026-12-04 — Relight depth mapping fixed

**What it does:** The Relight depth slider now moves the lamp where RapidRAW
moves it instead of collapsing halfway.
**How:** Matched RapidRAW's depth curve and kept the sign for Negs' normals.
**Why:** Relight was behaving unlike the reference tool.
**Status:** Merged locally, app rebuilt.
**PR:** none

## 2026-12-04 — Unattended agent scaffolding

**What it does:** Adds the headless-agentic-codebase loop, governance docs and
command surface, wired to Freebuff.
**How:** Host-native (no Docker); Freebuff has no headless mode yet, so the loop
refuses rather than pretending.
**Why:** Sets up 24/7 work without breaking the Intel macOS build.
**Status:** Scaffolding only, runtime blocked upstream.
**PR:** none
