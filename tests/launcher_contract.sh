#!/usr/bin/env bash
# Canonical local launch must stay repo-root app plus upstream f32 exporter.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
launcher="$root/bin/negs"
script="$root/scripts/launch_negs_bridge.sh"
grep -q 'exec "\$root/app/target/release/Negs"' "$script"
grep -q 'SPEKTRAFILM_ROOT="\$root"' "$script"
grep -q 'SPEKTRAFILM_F32_CLI="\$root/target/release/spektrafilm"' "$script"
grep -q 'session.json' "$script"
! grep -q 'AppImage\|Negs-direct\|Negs.runtime\|Negs.bin' "$launcher" "$script"
printf '%s\n' 'launcher contract passed: bin/negs -> repo app + upstream f32 exporter'

tmpdir=$(mktemp -d)
trap 'rm -rf "$tmpdir"' EXIT
mkdir -p "$tmpdir/app/target/release" "$tmpdir/target/release" "$tmpdir/home/Pictures/PIC Imports" "$tmpdir/scripts"
cp "$script" "$tmpdir/scripts/launch_negs_bridge.sh"
cat >"$tmpdir/app/target/release/Negs" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >"$NEGS_TEST_ARGS"
EOF
chmod +x "$tmpdir/app/target/release/Negs"
touch "$tmpdir/home/Pictures/PIC Imports/fallback.CR3"

run_launcher() {
  NEGS_PROFILE_DIR="$tmpdir/profile" HOME="$tmpdir/home" \
    NEGS_TEST_ARGS="$tmpdir/args" "$tmpdir/scripts/launch_negs_bridge.sh" "$@"
  sed -n '1p' "$tmpdir/args"
}

[[ "$(run_launcher /explicit/photo.CR3)" == "/explicit/photo.CR3" ]]

mkdir -p "$tmpdir/profile"
touch "$tmpdir/session-photo.CR3"
cat >"$tmpdir/profile/session.json" <<EOF
{"schema":2,"source":"$tmpdir/session-photo.CR3"}
EOF
[[ -z "$(run_launcher)" ]]

printf '%s\n' '{"schema":2,"source":"/missing/photo.CR3"}' >"$tmpdir/profile/session.json"
[[ "$(run_launcher)" == "$tmpdir/home/Pictures/PIC Imports/fallback.CR3" ]]

printf '%s\n' 'launcher session restore cases passed'
