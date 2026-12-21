#!/usr/bin/env bash
# Canonical no-argument launch restores valid session before fallback RAW.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/negs-launcher-session.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

mkdir -p "$tmp/home/Pictures/PIC Imports" "$tmp/profile" "$tmp/bin" "$tmp/repo/scripts" "$tmp/repo/app/target/release"
cp "$root/scripts/launch_negs_bridge.sh" "$tmp/repo/scripts/launch_negs_bridge.sh"
chmod +x "$tmp/repo/scripts/launch_negs_bridge.sh"
printf raw >"$tmp/home/Pictures/PIC Imports/fallback.CR3"
printf photo >"$tmp/session.CR3"
cat >"$tmp/repo/app/target/release/Negs" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >"${NEGS_TEST_ARGS_FILE:?}"
EOF
chmod +x "$tmp/repo/app/target/release/Negs"

run_launcher() {
  HOME="$tmp/home" \
  NEGS_PROFILE_DIR="$tmp/profile" \
  NEGS_TEST_ARGS_FILE="$tmp/args" \
  "$tmp/repo/scripts/launch_negs_bridge.sh" "$@"
  sed -n '1p' "$tmp/args"
}

cat >"$tmp/profile/session.json" <<EOF
{"schema":7,"source":"$tmp/session.CR3"}
EOF
test -z "$(run_launcher)"

rm "$tmp/profile/session.json"
test "$(run_launcher)" = "$tmp/home/Pictures/PIC Imports/fallback.CR3"

printf '%s\n' '{not-json}' >"$tmp/profile/session.json"
test "$(run_launcher)" = "$tmp/home/Pictures/PIC Imports/fallback.CR3"

printf '%s\n' 'launcher session restore passed'
