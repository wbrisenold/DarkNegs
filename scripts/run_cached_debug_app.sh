#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

# Local builds are disabled. This name stays as a compatibility shim for
# existing instructions; it now always opens the CI-built app.
exec "$repo_root/scripts/open_ci_app.sh" "$@"
