#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

# The selected Command Line Tools ship Swift Testing but not XCTest. The
# package's NEGS_STATS_ONLY switch leaves the older XCTest target out of this
# focused run; the full target remains available with a complete Xcode.
developer_dir="$(xcode-select -p)"
frameworks="$developer_dir/Library/Developer/Frameworks"
if [[ ! -d "$frameworks/Testing.framework" ]]; then
    echo "check_stats: Swift Testing.framework not found under $frameworks" >&2
    echo "check_stats: install the full Swift toolchain or run this in an Xcode toolchain" >&2
    exit 1
fi

# Some Command Line Tools installs ship a dangling _Testing_Foundation
# cross-import overlay. Swift Testing still runs without the Foundation
# overlay; a full Xcode has the module and keeps the default search.
extra_flags=()
if [[ ! -e "$frameworks/_Testing_Foundation.framework/Versions/Current/Modules/_Testing_Foundation.swiftmodule" ]]; then
    echo "check_stats: _Testing_Foundation module is missing; disabling cross-import overlays"
    extra_flags=(-Xswiftc -Xfrontend -Xswiftc -disable-cross-import-overlays)
fi

# A separate scratch tree: test flags must not invalidate the packaging build
# cache.
NEGS_STATS_ONLY=1 swift test \
    --package-path macos \
    --scratch-path target/macos-stats/swift-x86_64-apple-macosx14.0 \
    -c debug \
    --triple x86_64-apple-macosx14.0 \
    --filter NegsStatsTests \
    --enable-swift-testing \
    "${extra_flags[@]}" \
    -Xswiftc -F -Xswiftc "$frameworks" \
    -Xlinker -F -Xlinker "$frameworks" \
    -Xlinker -rpath -Xlinker "$frameworks"
