#!/usr/bin/env bash
# Optional tmux helper: sessions are namespaced and input uses bracketed paste.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
cat > "$sandbox/tmux" <<'FAKE'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  has-session) [ -f "$FAKE_STATE" ] ;;
  new-session) touch "$FAKE_STATE" ;;
  capture-pane) printf 'pane output' ;;
  list-sessions) printf 'tpl-agent-demo\nother-session\n' ;;
  kill-session) : ;;
esac
FAKE
chmod +x "$sandbox/tmux"
export FAKE_LOG="$sandbox/log" FAKE_STATE="$sandbox/state" TMUX_BIN="$sandbox/tmux"
"$root/scripts/tmux-agent.sh" start --name demo --cwd "$sandbox" --command "echo hi" >"$sandbox/start.out"
test "$(cat "$sandbox/start.out")" = "tpl-agent-demo"
"$root/scripts/tmux-agent.sh" send demo "hello" 
grep -q 'C-u' "$FAKE_LOG"
grep -q '200~hello' "$FAKE_LOG"
"$root/scripts/tmux-agent.sh" capture demo --lines 50 | grep -q 'pane output'
"$root/scripts/tmux-agent.sh" list | grep -qx 'demo'
"$root/scripts/tmux-agent.sh" stop demo
printf 'tmux agent tests passed\n'
