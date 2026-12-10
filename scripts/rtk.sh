#!/usr/bin/env bash
# RTK: check, install, or add the harness hook for rtk-ai/rtk.
# The official installer verifies the SHA-256 checksum and archive paths.
set -euo pipefail
action=${1:-ensure}
agent_arg=${2:-}
install_dir=${RTK_INSTALL_DIR:-$HOME/.local/bin}
installer_url=${RTK_INSTALLER_URL:-https://raw.githubusercontent.com/rtk-ai/rtk/refs/heads/master/install.sh}
caller_path=$PATH

usable() {
  command -v rtk >/dev/null 2>&1 && rtk gain >/dev/null 2>&1
}

report() {
  local bin dir
  bin=$(command -v rtk)
  dir=$(dirname "$bin")
  printf 'rtk usable: %s\n' "$(rtk --version 2>/dev/null | head -1)"
  printf 'rtk path: %s\n' "$bin"
  printf 'RTK_DIR=%s\n' "$dir"
  case ":$caller_path:" in
    *":$dir:"*) ;;
    *) printf 'rtk is not on PATH; add this directory to PATH: %s\n' "$dir" ;;
  esac
}

check() {
  if usable; then
    report
    return 0
  fi
  if command -v rtk >/dev/null 2>&1; then
    printf 'refusing: rtk on PATH is not rtk-ai/rtk (rtk gain failed); not replacing it\n' >&2
    return 3
  fi
  printf 'rtk not installed\n'
  return 2
}

install() {
  if command -v brew >/dev/null 2>&1 && [ -z "${RTK_INSTALLER_URL:-}" ]; then
    brew install rtk
  elif command -v winget >/dev/null 2>&1 && [ -z "${RTK_INSTALLER_URL:-}" ]; then
    winget install --id rtk-ai.rtk -e --accept-source-agreements --accept-package-agreements
  else
    command -v curl >/dev/null 2>&1 || { printf 'need curl to install rtk\n' >&2; return 1; }
    mkdir -p "$install_dir"
    if [ -n "${RTK_VERSION:-}" ]; then
      curl --max-time 120 --connect-timeout 15 -fsSL "$installer_url" \
        | RTK_INSTALL_DIR="$install_dir" RTK_VERSION="$RTK_VERSION" sh
    else
      curl --max-time 120 --connect-timeout 15 -fsSL "$installer_url" \
        | RTK_INSTALL_DIR="$install_dir" sh
    fi
  fi
  PATH="$install_dir:$PATH"
  export PATH
  usable
}

ensure_rtk() {
  local status=0
  check || status=$?
  [ "$status" -eq 0 ] && return 0
  [ "$status" -eq 3 ] && return 3
  printf 'installing rtk into %s\n' "$install_dir"
  install || {
    printf 'rtk install failed; run verification commands raw and say so once\n' >&2
    return 1
  }
  check
}

hook() {
  local agent=${1:-${RTK_AGENT:-}}
  if [ -z "$agent" ]; then
    if [ -d "$HOME/.claude" ]; then
      agent=claude
    elif [ -d "$HOME/.codex" ]; then
      agent=codex
    elif [ -d "$HOME/.gemini" ]; then
      agent=gemini
    elif [ -d "$HOME/.config/opencode" ]; then
      agent=opencode
    else
      printf 'no harness detected; pass one: claude, codex, gemini, copilot, opencode, cursor\n' >&2
      return 2
    fi
  fi
  case "$agent" in
    claude) rtk init -g --hook-only --auto-patch ;;
    codex) rtk init -g --codex ;;
    gemini) rtk init -g --gemini --auto-patch ;;
    copilot) rtk init -g --copilot --auto-patch ;;
    opencode) rtk init -g --opencode --auto-patch ;;
    cursor) rtk init -g --agent cursor --hook-only --auto-patch ;;
    *)
      printf 'unsupported harness: %s (use rtk init manually)\n' "$agent" >&2
      return 2
      ;;
  esac
  printf 'rtk hook installed for %s; restart it so the hook loads\n' "$agent"
}

case "$action" in
  check) check ;;
  ensure) ensure_rtk ;;
  hook)
    status=0
    ensure_rtk || status=$?
    [ "$status" -eq 0 ] || exit "$status"
    hook "$agent_arg"
    ;;
  *)
    printf 'usage: scripts/rtk.sh [check|ensure|hook [claude|codex|gemini|copilot|opencode|cursor]]\n' >&2
    exit 2
    ;;
esac
