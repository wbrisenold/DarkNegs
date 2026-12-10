# Code map

`./bin/tpl map [path]` prints a short structural outline of tracked files under
`path` (default: the repository). It borrows the TLDR idea of a small map
before reading: files, module docs, entry points, public types and tests.

The map is a breadth pass, not a source of truth and not a call graph. It does
not show callers, data flow, control flow or impact. Use `graphify`, the
codebase-memory graph or `rg` for those questions. Read the named file before
editing it; the map may be stale after a move.

Output is capped: 120 files, 40 module notes, 20 entry points, 60 public types
and 40 tests. A large path needs a narrower target. No network access and no
new dependency are required; `rg` and `git` must exist.

```bash
./bin/tpl map crates/spektrafilm-core
./bin/tpl map app/src > /tmp/negs-app-map.md
```

The map answers "where is the shape of this area?" It does not replace the
discovery skill's search, caller checks or tests.
