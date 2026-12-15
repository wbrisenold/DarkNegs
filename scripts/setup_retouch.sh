#!/usr/bin/env bash
# Retouch engine installer. RapidRetouch is AGPL-3.0-only and lives outside
# the Negs source tree; its four model weights download into the user's data.
# The engine is optional: Negs runs and exports without it.
set -euo pipefail

root="${NEGS_RETOUCH_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/negs/retouch}"
repo="$root/RapidRetouch"
engine="$repo/engine"
commit="${RAPIDRETOUCH_COMMIT:-d6f9a848fa5ba5628239b568777c5be3e7851a8e}"

cat <<'NOTICE'
Retouch uses RapidRetouch, AGPL-3.0-only, installed separately from Negs
(AGPL-3.0-only). The model weights are permissive: BiRefNet HR (MIT), LaMa
(Apache-2.0), MediaPipe Face Landmarker (Apache-2.0) and MediaPipe selfie
multiclass (Apache-2.0). See docs/retouch.md.
NOTICE

command -v uv >/dev/null 2>&1 || { echo "uv is required: https://docs.astral.sh/uv/" >&2; exit 1; }
command -v git >/dev/null 2>&1 || { echo "git is required." >&2; exit 1; }

if [[ ! -d "$repo/.git" ]]; then
    mkdir -p "$root"
    git clone https://github.com/crispin81/RapidRetouch.git "$repo"
fi
git -C "$repo" fetch --depth 1 origin "$commit" || true
git -C "$repo" checkout --detach "$commit"

cd "$engine"
group=cpu
if command -v nvidia-smi >/dev/null 2>&1; then
    group=cuda
fi
echo "Installing the retouch engine ($group)…"
uv sync --frozen --no-default-groups --group "$group" --python 3.12
echo "Downloading the four models…"
uv run --no-sync rapidretouch-engine prepare
echo "Retouch is ready: $engine"
