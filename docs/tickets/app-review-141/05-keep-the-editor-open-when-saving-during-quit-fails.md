# 05 — Keep the editor open when saving during quit fails

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 05

## What to build

Apply the same save decision to Quit and window close. Name the photograph and failure. Offer retry, stay and deliberate discard before teardown starts.

## Acceptance criteria

- [ ] Force a persistent write failure and try both Quit and window close. Keep the editor, history and pending edit available. Restore permission, retry, restart and verify the edit. Separately verify an explicit discard.
- [ ] Cancelling quit preserves a crop in progress and the undo history. A successful retry permits exactly one shutdown.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
