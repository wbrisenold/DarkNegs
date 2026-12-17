# 11 — Identify unreadable edits and missing variants before export

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 11

## What to build

Distinguish an unedited photo from an unreadable sidecar or an unavailable requested variant. Resolve the exact variant for every non-open item. Report each failure before export begins.

## Acceptance criteria

- [ ] Try a clean photograph, a malformed sidecar, unknown defaults, an unreadable edit group and a removed duplicate. Only the clean photograph receives defaults. Identify each affected item and reason. Skip only by explicit choice. Preserve the stored bytes.
- [ ] In a mixed Export set, Cancel writes nothing. Explicit Skip exports the remaining valid photographs only. Test a set with no valid items.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
