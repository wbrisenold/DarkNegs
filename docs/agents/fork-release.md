# Fork release procedure

This fork ships the CI-built app. The owning rules are in
[`../macos-app-build.md`](../macos-app-build.md); this file is the publishing
half.

## Opening the CI build

The Intel package workflow uploads `negs-macos-intel-<sha>` on every push to
`main`. `rtk scripts/open_ci_app.sh [sha]` finds that run (watching it when it is
still building), downloads the artifact into `dist/ci`, checks the bundle's
recorded revision and its `x86_64` slice, then quits the running Negs and opens
the new one. `NEGS_CI_NO_WAIT=1` fails instead of waiting; `NEGS_CI_REPO`,
`NEGS_CI_WORKFLOW` and `NEGS_CI_DIR` override the defaults. Every `gh` call in it
names the fork repository, because this checkout's upstream is `noahhaasis/negs`.

## Before packaging

- Open the CI artifact with `rtk scripts/open_ci_app.sh` and run the owner's
  manual checks in that app. Do not build or repackage locally.
- The CI bundle's manifest records the source revision, branch, build mode and
  `x86_64`. The release needs a clean, pushed commit whose CI run succeeded.

## Building the assets

```sh
app="$(find dist/ci/unpacked -maxdepth 2 -name 'Negs.app' -print -quit)"
version=$(python3 -c 'import tomllib,pathlib;print(tomllib.loads(pathlib.Path("Cargo.toml").read_text())["workspace"]["package"]["version"])')
ditto -c -k --keepParent "$app" "DarkNegs-$version-macos-intel-debug.zip"

stage=$(mktemp -d)
cp -R "$app" "$stage/Negs.app"
ln -s /Applications "$stage/Applications"
hdiutil create -volname Negs -srcfolder "$stage" -ov -format UDZO "DarkNegs-$version-macos-intel-debug.dmg"
rm -rf "$stage"

git archive --format=tar.gz --prefix="DarkNegs-$version/" -o "DarkNegs-$version-source.tar.gz" HEAD
shasum -a 256 DarkNegs-"$version"-* > "SHA256SUMS-DarkNegs-$version.txt"
```

## Publishing

- Always name the repository: `gh release create … --repo wbrisenold/DarkNegs`.
  This checkout has an `upstream` remote, so `gh` resolves bare release and
  API commands to `noahhaasis/negs` (confirm with `gh repo view`). `GH_REPO=wbrisenold/DarkNegs`
  in the environment is the alternative.
- Publish as a pre-release for `0.*` versions, with a tag that names the fork
  (for example `v0.21.0-darknegs.1`).
- The notes must say the build is **macOS Intel only**, that it is a debug
  build, how to allow it past Gatekeeper, and how to build the other
  platforms from source ([`../macos-app-build.md`](../macos-app-build.md) for
  macOS on Apple silicon, [`../windows-app.md`](../windows-app.md),
  [`../linux-app.md`](../linux-app.md), [`../web-wasm.md`](../web-wasm.md)).
- Verify after publishing: the asset list and sizes on the release page, and
  that the DMG mounts and the app launches from it. A published release that
  was never opened is reported as unverified, not as working.
