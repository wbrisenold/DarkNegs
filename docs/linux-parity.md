# Linux parity: what is shared, what has to be replaced

Goal: the Linux build behaves like the macOS app. Because the UI and the engine are
one shared codebase, most of that is free; the work is the OS edges Apple gave us
for nothing.

- One UI: `app/` (GPUI), built for macOS, Windows and Linux.
- One app core: `crates/negs-app`, `negs-library`, `negs-marks` — no AppKit, Win32 or GTK.
- One film engine: `crates/spektrafilm-*`, linked into the app. There is no helper
  binary to ship, so exports and previews are identical on every platform.

That is why "1:1" is the right target here rather than a rewrite: a feature added
above `platform/` lands on Linux the same day it lands on the Mac.

## Build gates (both must stay green)

| Gate | Runner | What it proves |
|---|---|---|
| `GPUI Linux` | Ubuntu 24.04, Xvfb | `cargo check` + the `app/` unit tests |
| `GPUI Linux` (manual run) | Ubuntu 24.04 | The release app, three engine executables and `data/` as the runnable `negs-gpui-linux` artifact |
| `GPUI Arch` | `archlinux:base-devel` container | The same on Arch's own glibc, clang and library versions |

Both run `--locked`, so a change that needs a new crate also has to come with an
`app/Cargo.lock` update in the same commit.

## Where the Apple-only pieces are, and what replaces them

Read from `crates/negs-app/src/platform/unix.rs`, which is the macOS/Linux platform
layer.

| Area | macOS | Linux today | Replacement |
|---|---|---|---|
| Window, canvas, marks, inspector | GPUI on Metal | Same GPUI on Vulkan (mesa) | Nothing to port — same code |
| Display colour management | `CGDisplayCopyColorSpace` + `CGColorSpaceCopyICCData` per display | X11: the root window's `_ICC_PROFILE` blob, loaded through `libX11` with `dlopen` (no build dependency, no new crate). Wayland: still untagged | Wayland needs colord over D-Bus, which means a real dependency decision |
| Culling / on-device analysis | Vision + Core ML in the Swift app | — | Already replaced in-tree: `crates/negs-cull` (OpenPhotoCull analysis) is described in its manifest as "the only cull model the app uses". Pure Rust, so Linux inherits it |
| Film simulation, printing, borders, exports | Engine | Engine | Pure Rust, linked in — byte-identical output |
| Typography | Newsreader embedded | Same embedded TTFs | Nothing to port |
| File deletion | `NSFileManager` trash | Unverified: no unix trash helper is in `platform/unix.rs` | freedesktop.org Trash spec (`$XDG_DATA_HOME/Trash`), via gio or by hand |
| Hiding a sidecar | `UF_HIDDEN` flag | `hide_file` is a no-op on Linux; only the dot-prefix convention applies | Dot files, or `user.xdg.tags`-style xattrs (the vendored `xattr` already builds here) |
| Low-memory callback | `dispatch_source` | Polls `MemAvailable` in `/proc/meminfo` every 5 s; low under 10%, re-arms above 15% | Nothing to port |
| Display-config change | CoreGraphics callback | `display_reset_since` returns `false`: Linux logs no driver-reset record, and a lost Vulkan device surfaces as a render error | Nothing to port until a GPU-reset source exists |
| Updates | Sparkle | — | Deliberately not ported: the package manager owns updates for a distro install. Windows uses WinSparkle |
| Menus | System menu bar | In-window menu bar (already used off the Mac) | Nothing to port |
| Packaging | `.app` + DMG | `packaging/arch/PKGBUILD` (this commit) | RPackage now; Flatpak/AppImage later |

## Order of work

1. ~~**Display ICC on X11.**~~ Done: `platform/unix.rs` reads the root window's
   `_ICC_PROFILE` through a run-time `libX11` load.
2. **Trash.** Find the deletion path first, then follow the freedesktop spec.
3. **Wayland colour management.** Decide on colord and a D-Bus client as one change,
   together with the lockfile update the gates demand.
4. Low-severity: hidden sidecars. Memory pressure is done (`/proc/meminfo` poll);
   display reset stays `false`, since Linux logs no driver-reset record.
5. Retire `linux/` (the GTK4 app) once `app/` has been seen running on both X11 and
   Wayland on real hardware.

The first GPUI window was opened on 2026-12-07, from the CI artifact, on Arch
(Omarchy) under Wayland: it starts, maps its `negs` window and logs no errors.
Nothing else in this list has been checked on real hardware yet. The gates prove
compile and unit tests only.
