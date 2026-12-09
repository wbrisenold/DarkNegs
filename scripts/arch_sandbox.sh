#!/usr/bin/env bash
# Arch Linux sandbox for unattended checks: rootless Podman, official Arch
# image, same packages and toolchain as `.github/workflows/gpui-arch.yml`.
#
#   scripts/arch_sandbox.sh                     # xvfb-run cargo test, app crate
#   scripts/arch_sandbox.sh cargo test -p negs-library
#   scripts/arch_sandbox.sh cargo clippy --manifest-path app/Cargo.toml --locked
#   scripts/arch_sandbox.sh bash                # shell in the sandbox
#
# The repo is mounted read-write at /src. Build output and the cargo registry
# live in named volumes, so the host's `target/` and the warm build stay as
# they are. No root, no daemon: everything runs as this user.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
image=negs-arch-test

if ! podman image exists "$image"; then
    echo "arch-sandbox: building $image (first run, several minutes)" >&2
    podman build -t "$image" -f "$root/scripts/arch-sandbox.Containerfile" "$root/scripts"
fi

if [ $# -eq 0 ]; then
    set -- xvfb-run -a cargo test --manifest-path app/Cargo.toml --locked
fi

tty=()
[ -t 0 ] && [ -t 1 ] && tty=(-it)

# No `--userns=keep-id`: rootless Podman already maps container root to this
# user, so `/src` and the cargo caches stay writable and owned by them.
exec podman run --rm "${tty[@]}" \
    --network=host \
    -e CARGO_TERM_COLOR=never \
    -v "$root":/src \
    -v negs-arch-target:/src/target \
    -v negs-arch-registry:/opt/cargo/registry \
    -v negs-arch-git:/opt/cargo/git \
    -w /src \
    "$image" "$@"
