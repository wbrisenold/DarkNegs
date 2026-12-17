# 17 — Show the resulting count for each filter command

## Parent

[Protect originals, preserve edits and deliver the intended photographs](https://github.com/wbrisenold/DarkNegs/issues/141) · Review 17

## What to build

Predict the matches after the actual rating choice, flag toggle or edited-state toggle. Keep other dimensions intact and show the same hints from both menus.

## Acceptance criteria

- [ ] With 40 Picks, 10 Rejected and 10 Unflagged, enabling Rejected alongside Picks predicts 50. Removing Picks then predicts 10. Clearing the last flag predicts 60. Toggle the current edited state off, change minimum rating and repeat in combination. Compare every hint with the ordered matches after the real menu command. Exclude any nonmatching frame pinned only for editing.
- [ ] For each menu entry, apply its action to a copy of the starting selection of filters. Check the hint against the resulting matches, including zero.
- [ ] Run a focused regression check using isolated fixtures. Record the result and any outstanding isolated Sway screen checks separately.

## Blocked by

None
