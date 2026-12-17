# 29 — Apply Develop's RAW preview limits to Compare and versions

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 29

## What to build

Use the current Preview quality and bounded RAW decode for Compare and version previews. Keep full export independent of those limits.

## Acceptance criteria

- [ ] Exercise Compare and saved versions on a large RAW. Check the requested decode and rendered dimensions against the same quality setting and 38 percent ceiling as Develop. Export still develops at its requested resolution.
- [ ] Compare decoded and rendered dimensions at standard and reduced quality on the same RAW. Check the export dimensions separately.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
