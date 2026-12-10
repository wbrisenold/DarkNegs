# macOS app source and build contract

## One source, one build host

- `/Users/A1990/Downloads/negs-main-source-truth` on `main` is the macOS source checkout. On the Linux layer host, `/home/ken/Work/DarkNegs` is the canonical root; `scripts/ensure_canonical_checkout.py` accepts the host root. The local gate rejects another path, another branch, or more than one Git worktree.
- GitHub Actions is the only packaging host. A local `swift build` is allowed as a compile check, but local Cargo, package and app launches are not the gate. `scripts/run_cached_debug_app.sh` and `scripts/package_macos_app.sh` refuse to build outside GitHub Actions; `scripts/run_cached_debug_app.sh` opens the CI artifact instead.
- The commit is the durable source record. Every push to `main` runs `.github/workflows/source-of-truth-macos.yml` on `macos-15-intel`, which lints, runs the regression gates, packages the app, verifies it, and uploads `negs-macos-intel-<commit-sha>` for 90 days.
- The only app users should open is the verified downloaded CI bundle. Do not launch an app from `target/`, a sibling checkout, or a stale local package.

## Opening the CI build

After pushing:

```sh
rtk scripts/open_ci_app.sh
```

The script finds the `source-of-truth-macos.yml` run for the pushed `main` commit, waits for it when it is still building, downloads the `negs-macos-intel-<sha>` artifact into `dist/ci`, checks the bundle's recorded `source_revision` and `x86_64` slice, quits any running Negs, and opens the verified app. `rtk scripts/open_ci_app.sh <sha>` opens a specific revision. `NEGS_CI_NO_WAIT=1` fails instead of waiting.

If CI fails, read the failing step and push a fix:

```sh
gh run view <run-id> -R wbrisenold/DarkNegs --log-failed
```

Do not package or launch the app from a local build. The workflow is the packaging gate; a local `swift build` only proves the Swift sources compile.

## UI acceptance (the user runs it)

For every user-visible UI change:

1. Push the commit, then run `rtk scripts/open_ci_app.sh` from the canonical checkout. Confirm it reports the expected source SHA, `x86_64`, and the downloaded app path.
2. Ask the user to open the affected screen in that CI build and try each changed control or workflow.
3. Record their verdict. Report the parts they could not try as unverified; a compile, a process launch, or a screenshot the agent took is not visual acceptance.

For the fork's GitHub README, every fork-specific user-facing feature needs its own current screenshot of the CI app, supplied by the user. Store these documentation images in `docs/readme/`, embed each beside its feature description, and use repository sample photos rather than private library photos. Keep the sample's attribution with the screenshots. The capture format and the `docs/readme/captures.tsv` manifest rule are in [`agents/readme-captures.md`](agents/readme-captures.md).

## Local disk

- Build output belongs to GitHub, not this workstation. Reclaim local compiler trees with `python3 scripts/cleanup_storage.py --build-caches --apply` after stopping any download or open. The script removes `target/macos-app`, `target/x86_64-apple-darwin` and `target/debug` while preserving `target/release` and `dist/`.
- Keep only the downloaded CI bundle under `dist/ci` while it is in use. App bundles, archives and screenshots are generated output and stay out of Git.

## Regression gate and retained build

`.github/workflows/source-of-truth-macos.yml` runs on every push to `main` on a native Intel macOS runner. It runs `cargo clippy --workspace --all-targets`, the Rust RAW meter and interactive preview-quality regression tests, the catalog schema test, and the Intel package verification. It uploads the ZIP, DMG, build manifest and package report under `negs-macos-intel-<commit-sha>` for 90 days.

The app manifest records the exact source SHA, source branch, build mode, and `x86_64` architecture. The package gate checks the Intel executable and all four feature markers: `Saturation overlay`, `Skin tone overlay`, `Depth map preview`, and `Create Depth Mask`.

The Git commit remains after the Actions artifact expires, so the matching app can always be rebuilt from the exact source revision. The app bundle itself is never committed.

## Swift tests

CI builds the Swift app and packages it; it runs no `swift test`. The selected Command Line Tools do not ship XCTest, so the older XCTest target cannot run on this workstation. They do ship Swift Testing; the Statistics and Library file-operation checks run locally without launching the UI:

```sh
scripts/check_stats.sh
```

The script uses a separate `target/macos-stats` scratch tree so test compilation cannot invalidate the cached packaging build. `NEGS_STATS_ONLY=1` leaves the XCTest target out of that focused run; the target remains in `macos/Package.swift` for a full Xcode toolchain. Do not report an XCTest run as missing or pending verification.
