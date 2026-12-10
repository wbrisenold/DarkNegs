#!/usr/bin/env bash
# Optional tmux harness for TUI sessions. Not required by the template.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
tmux_bin=${TMUX_BIN:-tmux}
prefix=tpl-agent

usage() {
  cat <<'TXT'
usage: tmux-agent.sh start --name NAME [--command CMD] [--cwd DIR]
       tmux-agent.sh send NAME TEXT [--no-enter]
       tmux-agent.sh capture NAME [--lines N] [--save]
       tmux-agent.sh stop NAME
       tmux-agent.sh list

Sessions are named tpl-agent-NAME. Bracketed paste prevents TUI input loss.
TXT
}

need_tmux() {
  command -v "$tmux_bin" >/dev/null 2>&1 || { printf 'tmux not found: %s\n' "$tmux_bin" >&2; exit 2; }
}

valid_name() {
  case "$1" in ''|*[!A-Za-z0-9._-]*) printf 'invalid session name: %s\n' "$1" >&2; exit 2 ;; esac
}

session_name() {
  valid_name "$1"
  printf '%s-%s\n' "$prefix" "$1"
}

case "${1:-}" in
  start)
    need_tmux
    shift
    name=""
    command="bash"
    cwd=$PWD
    while [ $# -gt 0 ]; do
      case "$1" in
        --name) [ $# -ge 2 ] || { usage >&2; exit 2; }; name=$2; shift 2 ;;
        --command) [ $# -ge 2 ] || { usage >&2; exit 2; }; command=$2; shift 2 ;;
        --cwd) [ $# -ge 2 ] || { usage >&2; exit 2; }; cwd=$2; shift 2 ;;
        *) printf 'unknown start option: %s\n' "$1" >&2; exit 2 ;;
      esac
    done
    [ -n "$name" ] || { printf 'start needs --name\n' >&2; exit 2; }
    session=$(session_name "$name")
    [ -d "$cwd" ] || { printf 'cwd not found: %s\n' "$cwd" >&2; exit 2; }
    if "$tmux_bin" has-session -t "$session" 2>/dev/null; then
      printf 'session already exists: %s\n' "$session" >&2
      exit 2
    fi
    "$tmux_bin" new-session -d -s "$session" -c "$cwd" bash -lc "$command"
    printf '%s\n' "$session"
    ;;
  send)
    need_tmux
    [ $# -ge 3 ] || { usage >&2; exit 2; }
    session=$(session_name "$2")
    text=$3
    shift 3
    enter=1
    while [ $# -gt 0 ]; do
      case "$1" in
        --no-enter) enter=0; shift ;;
        *) printf 'unknown send option: %s\n' "$1" >&2; exit 2 ;;
      esac
    done
    "$tmux_bin" has-session -t "$session" 2>/dev/null || { printf 'no session: %s\n' "$session" >&2; exit 2; }
    "$tmux_bin" send-keys -t "$session" C-u
    "$tmux_bin" send-keys -t "$session" $'\e[200~'"$text"$'\e[201~'
    if [ "$enter" -eq 1 ]; then
      sleep 0.05
      "$tmux_bin" send-keys -t "$session" Enter
    fi
    ;;
  capture)
    need_tmux
    [ $# -ge 2 ] || { usage >&2; exit 2; }
    session=$(session_name "$2")
    shift 2
    lines=200
    save=0
    while [ $# -gt 0 ]; do
      case "$1" in
        --lines) [ $# -ge 2 ] || { usage >&2; exit 2; }; lines=$2; shift 2 ;;
        --save) save=1; shift ;;
        *) printf 'unknown capture option: %s\n' "$1" >&2; exit 2 ;;
      esac
    done
    case "$lines" in ''|*[!0-9]*) printf 'lines must be a number\n' >&2; exit 2 ;; esac
    "$tmux_bin" has-session -t "$session" 2>/dev/null || { printf 'no session: %s\n' "$session" >&2; exit 2; }
    output=$("$tmux_bin" capture-pane -p -t "$session" -S "-$lines")
    printf '%s\n' "$output"
    if [ "$save" -eq 1 ]; then
      dir="$root/debug/tmux-sessions/$session"
      mkdir -p "$dir"
      file="$dir/capture-$(date -u +%Y%m%dT%H%M%SZ).txt"
      printf '%s\n' "$output" > "$file"
      printf 'saved: %s\n' "$file" >&2
    fi
    ;;
  stop)
    need_tmux
    [ $# -eq 2 ] || { usage >&2; exit 2; }
    session=$(session_name "$2")
    "$tmux_bin" kill-session -t "$session"
    ;;
  list)
    need_tmux
    "$tmux_bin" list-sessions -F '#{session_name}' 2>/dev/null | sed -n "s/^$prefix-//p" || true
    ;;
  help|-h|--help) usage ;;
  *) usage >&2; exit 2 ;;
esac
