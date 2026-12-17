# 03 — Protect unrelated files during Carousel re-export

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 03 · Critical

## What to build

Track which outputs belong to this Carousel project. Preserve ambiguous files, including older exports whose ownership cannot be established. Report collisions and keep Caption output subject to the same rules.

## Acceptance criteria

- [ ] Export two Wedding Slides beside an unrelated 03-wedding-archive.raw, a matching numbered copy, another project's output and an existing unrelated captions file. Re-export fewer Slides and an empty Caption. Preserve all unrelated bytes. Retire only verified obsolete outputs after success. Cancel midway and verify there is no cleanup of earlier files.
- [ ] Two projects with the same normalized name cannot remove or overwrite each other's files.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
