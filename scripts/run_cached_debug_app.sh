#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

source_branch="main"
python3 scripts/ensure_canonical_checkout.py
branch="$(git branch --show-current)"
[[ "$branch" == "$source_branch" ]] || {
    echo "Build refused: Negs app builds must use branch $source_branch (current: ${branch:-detached})." >&2
    exit 2
}

source_revision="$(git rev-parse HEAD)"
source_tree_dirty=0
if [[ -n "$(git status --porcelain)" ]]; then source_tree_dirty=1; fi

if pgrep -f '[s]wift build --package-path macos' >/dev/null \
    || pgrep -f '[c]argo build' >/dev/null \
    || pgrep -f '[p]ackage_macos_app.sh' >/dev/null; then
    echo "Build refused: another local app build is already running." >&2
    exit 3
fi

# A cold Intel app build (Cargo plus SwiftPM from scratch) needs about 6 GiB
# free; an incremental relink over warm artifacts needs about 1 GiB. Keep the
# warm trees under target/macos-app so the smaller floor applies. The floor is
# a minimum, not a target: NEGS_MIN_BUILD_FREE_GIB may raise it and never lower
# it, because a build that runs the disk out evicts the warm trees it needs.
if [[ -x "$repo_root/target/macos-app/x86_64-apple-darwin/intel-debug/spektrafilm-native" \
    && -x "$repo_root/target/macos-app/swift-x86_64-apple-macosx14.0/x86_64-apple-macosx/debug/NegsApp" ]]; then
    adaptive_free_gib=1
else
    adaptive_free_gib=6
fi
min_free_gib=$adaptive_free_gib
if [[ -n "${NEGS_MIN_BUILD_FREE_GIB:-}" ]]; then
    if [[ ! "$NEGS_MIN_BUILD_FREE_GIB" =~ ^[0-9]+$ ]]; then
        echo "Build refused: NEGS_MIN_BUILD_FREE_GIB must be a whole number of GiB." >&2
        exit 2
    fi
    if ((NEGS_MIN_BUILD_FREE_GIB < adaptive_free_gib)); then
        echo "Ignoring NEGS_MIN_BUILD_FREE_GIB=$NEGS_MIN_BUILD_FREE_GIB: ${adaptive_free_gib} GiB is the floor for this tree, not an overridable target." >&2
    else
        min_free_gib=$NEGS_MIN_BUILD_FREE_GIB
    fi
fi
available_kib="$(df -Pk "$repo_root" | awk 'END {print $4}')"
required_kib=$((min_free_gib * 1024 * 1024))
# Cargo caches are the one thing here that the build itself grows without
# bound, so a full disk must not be what stops a rebuild. No build is running
# (refused above), so reclaim caches and re-measure before giving up.
if ((available_kib < required_kib)); then
    echo "Disk: $((available_kib / 1024)) MiB free, under the ${min_free_gib} GiB floor; reclaiming build caches."
    python3 scripts/cleanup_storage.py --apply \
        || echo "Cache reclaim failed; continuing to the disk check." >&2
    available_kib="$(df -Pk "$repo_root" | awk 'END {print $4}')"
fi
if ((available_kib < required_kib)); then
    available_mib=$((available_kib / 1024))
    echo "Build refused: ${available_mib} MiB free; needs at least ${min_free_gib} GiB." >&2
    echo "Build caches are already reclaimed: non-build data is filling the disk." >&2
    echo "Free space outside target/ (python3 scripts/cleanup_storage.py --build-caches --apply frees the rest of the tree)." >&2
    exit 3
fi
echo "Disk: $((available_kib / 1024)) MiB free; floor ${min_free_gib} GiB."

arch="x86_64"
triple="x86_64-apple-macosx14.0"
scratch="$repo_root/target/macos-app/swift-$triple"
build_bin="$scratch/x86_64-apple-macosx/debug/NegsApp"
rust_target="x86_64-apple-darwin"
native_helper="$repo_root/target/macos-app/$rust_target/intel-debug/spektrafilm-native"
canonical_app="$repo_root/dist/negs-macos/Negs.app"
dist_root="$repo_root/dist"
running_app="$canonical_app"
mkdir -p "$(dirname "$canonical_app")" "$repo_root/target/macos-app"
[[ -d "$canonical_app" ]] || {
    echo "Missing canonical app bundle: $canonical_app. Run the package script once to seed the app resources." >&2
    exit 2
}

echo "Building local $source_branch source $source_revision for Intel (dirty=$source_tree_dirty)..."
cargo build --locked --profile intel-debug -p spektrafilm-native --target "$rust_target" --target-dir "$repo_root/target/macos-app"
[[ -x "$native_helper" ]] || { echo "Rust build did not produce $native_helper" >&2; exit 2; }
# Exporters are part of the app: Export runs them from the bundle, so a copy
# left over from an older package rejects params this tree already writes
# (a new output look, for one). Build both, as the package script does.
exporter_dir="$repo_root/target/macos-app/$rust_target/intel-debug"
cargo build --locked --profile intel-debug -p spektrafilm-cli --bin spektrafilm --target "$rust_target" --target-dir "$repo_root/target/macos-app"
cargo build --locked --profile intel-debug -p spektrafilm-cli --bin spektrafilm-f64 --features precision-f64 --target "$rust_target" --target-dir "$repo_root/target/macos-app"
for exporter in spektrafilm spektrafilm-f64; do
    [[ -x "$exporter_dir/$exporter" ]] || { echo "Rust build did not produce $exporter_dir/$exporter" >&2; exit 2; }
done
helper_architectures="$(lipo -archs "$native_helper")"
[[ " $helper_architectures " == *" $arch "* ]] || {
    echo "Native helper has unexpected architectures: $helper_architectures" >&2
    exit 2
}
swift build --package-path macos --scratch-path "$scratch" -c debug --triple "$triple"
[[ -x "$build_bin" ]] || { echo "Swift build did not produce $build_bin" >&2; exit 2; }
architectures="$(lipo -archs "$build_bin")"
[[ " $architectures " == *" $arch "* ]] || {
    echo "Debug app has unexpected architectures: $architectures" >&2
    exit 2
}

stage="$(mktemp -d "$repo_root/target/macos-app/promotion.XXXXXX")"
staged_app="$stage/Negs.app"
previous_app="$stage/previous-Negs.app"
promoted=0
launch_verified=0
cleanup() {
    if (( promoted && ! launch_verified )) && [[ -d "$previous_app" ]]; then
        rm -rf "$canonical_app"
        mv "$previous_app" "$canonical_app"
    fi
    rm -rf "$stage"
}
trap cleanup EXIT

# APFS clone: the staged bundle shares unchanged blocks with the canonical app
# instead of copying 300 MB per iteration.
cp -cR "$canonical_app" "$staged_app" 2>/dev/null || cp -R "$canonical_app" "$staged_app"
cp "$build_bin" "$staged_app/Contents/MacOS/NegsApp"
cp "$native_helper" "$staged_app/Contents/MacOS/spektrafilm-native"
cp "$exporter_dir/spektrafilm" "$staged_app/Contents/MacOS/spektrafilm"
cp "$exporter_dir/spektrafilm-f64" "$staged_app/Contents/MacOS/spektrafilm-f64"
# The app's data is part of the build, not a one-off seed: a stale snapshot
# silently drops resources the code now expects (a newer sidecar defaults
# table, for one), which reads as every photograph opening unedited.
# Copy only changed data (and drop stale entries) rather than rewriting all
# 1,390 files. `profile-sources` is build-time input the app never reads.
mkdir -p "$staged_app/Contents/Resources/data"
rsync -a --delete --delete-excluded --exclude 'profile-sources/' \
    "$repo_root/data/" "$staged_app/Contents/Resources/data/"
mkdir -p "$staged_app/Contents/Resources/ThirdPartyLicenses"
rm -rf "$staged_app/Contents/Resources/RapidRetouch"
python3 scripts/verify_macos_app.py stamp --app "$staged_app" \
    --build-mode debug --architectures "$arch"
# Sign the five executables and the outer bundle, as packaging does: --deep
# re-signed every Sparkle file on each iteration for no gain.
for binary in spektrafilm-native spektrafilm spektrafilm-f64 da3-cli NegsApp; do
    codesign --force --sign - "$staged_app/Contents/MacOS/$binary"
done
codesign --force --sign - "$staged_app"
python3 scripts/verify_macos_app.py verify --app "$staged_app" \
    --architectures "$arch" --source-revision "$source_revision" --source-branch "$source_branch" --allow-dirty

# Keep the active canonical app until the staged build has passed its gates.
osascript -e 'tell application id "dev.negs.app" to quit' >/dev/null 2>&1 || true
for _ in {1..20}; do
    pgrep -x NegsApp >/dev/null || break
    sleep 0.25
done
if pgrep -x NegsApp >/dev/null; then
    echo "NegsApp is still running; refusing to replace the canonical app." >&2
    exit 3
fi

mv "$canonical_app" "$previous_app"
if ! mv "$staged_app" "$canonical_app"; then
    mv "$previous_app" "$canonical_app"
    echo "Could not promote the verified debug app." >&2
    exit 1
fi
promoted=1
python3 scripts/verify_macos_app.py clean-legacy-dist-apps \
    --dist-root "$dist_root" --canonical-app "$canonical_app"
python3 scripts/verify_macos_app.py verify --app "$canonical_app" \
    --architectures "$arch" --source-revision "$source_revision" \
    --source-branch "$source_branch" --dist-root "$dist_root" --allow-dirty

open -na "$running_app"
for _ in {1..30}; do
    pid="$(pgrep -x NegsApp | head -1 || true)"
    [[ -n "$pid" ]] && break
    sleep 0.25
done
[[ -n "${pid:-}" ]] || { echo "NegsApp did not start from $running_app" >&2; exit 4; }
running_command="$(ps -p "$pid" -o command=)"
[[ "$running_command" == "$running_app/Contents/MacOS/NegsApp"* ]] || {
    echo "Unexpected NegsApp process: $running_command" >&2
    exit 4
}
launch_verified=1
rm -rf "$previous_app"
echo "Disk: $(( $(df -Pk "$repo_root" | awk 'END {print $4}') / 1024 )) MiB free after the build."
echo "Running canonical app: pid $pid ($architectures, source $source_revision)"
