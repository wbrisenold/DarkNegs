# 02: Owner preview-speed check

Spec: [`docs/specs/preview-develop-speed.md`](../../specs/preview-develop-speed.md)

**What to build:** Nothing. The owner opens the built Linux app and judges the
first preview on screen.

**Blocked by:** 01

**Status:** ready-for-human

- [ ] Open a large RAW photograph. The first preview appears quickly, without
      the multi-second wait.
- [ ] Lower Settings › Preview quality and open another large RAW. The first
      preview is faster than at full preview quality.
- [ ] The inspector still shows the photograph's true pixel size.
- [ ] Move an Adjust slider. The frame follows with no new decode wait.
- [ ] Export one photograph. The file keeps full resolution and looks as it did
      before the change.

**Notes:** The agent must not drive, click or screenshot the app. Record the
owner's result here when it is known.
