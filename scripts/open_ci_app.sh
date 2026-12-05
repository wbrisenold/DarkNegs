#!/usr/bin/env bash
# Download the CI-built Intel app for a commit and open it.
#
# The Intel package workflow uploads `negs-macos-intel-<sha>` on every push to
# main, so a build no longer needs local Cargo/SwiftPM trees. This is the
# local half of that loop: find the run for a commit (waiting for it when it is
# still building), download the artifact, check what it says about itself, and
# replace the running Negs with it.
#
#   rtk scripts/open_ci_app.sh              # the pushed HEAD
#   rtk scripts/open_ci_app.sh <sha>        # a specific commit
#   NEGS_CI_NO_WAIT=1 rtk scripts/open_ci_app.sh   # fail instead of waiting
#
# `gh` resolves the repository from the branch's upstream, which here is the
# fork's `upstream` (noahhaasis/negs), so every call names the repository.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

ci_repo="${NEGS_CI_REPO:-wbrisenold/DarkNegs}"
ci_workflow="${NEGS_CI_WORKFLOW:-source-of-truth-macos.yml}"
ci_branch="${NEGS_CI_BRANCH:-main}"
dest="${NEGS_CI_DIR:-$repo_root/dist/ci}"
# Artifact names and `headSha` carry the full 40-character revision, so a
# short sha has to be resolved before it is matched.
if ! revision="$(git rev-parse --verify "${1:-HEAD}^{commit}" 2>/dev/null)"; then
    echo "open_ci_app: ${1:-HEAD} is not a commit in this checkout." >&2
    exit 1
fi

if ! command -v gh >/dev/null 2>&1; then
    echo "open_ci_app: gh is required (GitHub CLI, authenticated)." >&2
    exit 1
fi

run_field() {
    gh run list -R "$ci_repo" --workflow "$ci_workflow" --branch "$ci_branch" \
        --limit 50 --json databaseId,headSha,status,conclusion \
        --jq "[.[] | select(.headSha == \"$revision\")][0].$1" 2>/dev/null || true
}

run_id="$(run_field databaseId)"
[[ "$run_id" == "null" ]] && run_id=""
if [[ -z "$run_id" ]]; then
    echo "open_ci_app: no CI run for $revision on $ci_branch yet." >&2
    echo "             push the commit first; this script never builds locally." >&2
    exit 1
fi

status="$(run_field status)"
if [[ "$status" != "completed" ]]; then
    if [[ "${NEGS_CI_NO_WAIT:-0}" == "1" ]]; then
        echo "open_ci_app: run $run_id is $status; not waiting (NEGS_CI_NO_WAIT=1)." >&2
        exit 1
    fi
    echo "open_ci_app: waiting for run $run_id (${status:0:1})..."
    gh run watch "$run_id" -R "$ci_repo" --exit-status --interval 30 >/dev/null
fi

conclusion="$(run_field conclusion)"
if [[ "$conclusion" != "success" ]]; then
    echo "open_ci_app: run $run_id finished $conclusion; nothing to open." >&2
    echo "             gh run view $run_id -R $ci_repo --log-failed" >&2
    exit 1
fi

available_kib="$(df -Pk "$repo_root" | awk 'END {print $4}')"
if ((available_kib < 1024 * 1024)); then
    echo "open_ci_app: under 1 GiB free; the download and unpack need room." >&2
    exit 1
fi

mkdir -p "$dest"
echo "open_ci_app: downloading negs-macos-intel-$revision from run $run_id"
# `gh run download` refuses to overwrite, and this script is meant to be run
# after every build, so clear the previous artifact first.
rm -rf "$dest/releases" "$dest/negs-macos"
gh run download "$run_id" -R "$ci_repo" -n "negs-macos-intel-$revision" -D "$dest"

archive="$(ls -t "$dest"/releases/*.zip 2>/dev/null | head -1)"
[[ -n "$archive" ]] || {
    echo "open_ci_app: the artifact has no .zip under $dest/releases." >&2
    exit 1
}
rm -rf "$dest/unpacked"
mkdir -p "$dest/unpacked"
unzip -q -o "$archive" -d "$dest/unpacked"
app="$(find "$dest/unpacked" -maxdepth 2 -name '*.app' -print -quit)"
[[ -n "$app" ]] || {
    echo "open_ci_app: no .app inside $archive." >&2
    exit 1
}

# The bundle records what it was built from; refuse to open something else.
built="$(python3 - "$app" <<'PY'
import json, sys
from pathlib import Path

info = Path(sys.argv[1]) / "Contents/Resources/NegsBuildInfo.json"
print(json.loads(info.read_text())["source_revision"] if info.is_file() else "")
PY
)"
if [[ "$built" != "$revision" ]]; then
    echo "open_ci_app: bundle reports source ${built:-unknown}, expected $revision." >&2
    exit 1
fi
architectures="$(lipo -archs "$app/Contents/MacOS/NegsApp")"
[[ " $architectures " == *" x86_64 "* ]] || {
    echo "open_ci_app: bundle has no x86_64 slice: $architectures" >&2
    exit 1
}

# One Negs at a time: two copies share `dev.negs.app` and its defaults.
osascript -e 'tell application id "dev.negs.app" to quit' >/dev/null 2>&1 || true
for _ in {1..20}; do
    pgrep -x NegsApp >/dev/null || break
    sleep 0.25
done
open -n "$app"
for _ in {1..30}; do
    pid="$(pgrep -x NegsApp | head -1 || true)"
    [[ -n "$pid" ]] && break
    sleep 0.25
done
[[ -n "${pid:-}" ]] || {
    echo "open_ci_app: Negs did not start from $app." >&2
    exit 1
}
echo "open_ci_app: opened $app (pid $pid, $revision, $architectures)"
