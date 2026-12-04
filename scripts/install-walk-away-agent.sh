#!/usr/bin/env bash
# scripts/install-walk-away-agent.sh — run the unattended loop as a user agent.
#
# A chat session ends; a launchd user agent does not. This installs a per-user
# LaunchAgent that keeps `scripts/launch-agent.sh` alive across terminal
# closes, chat sessions and logins. It never installs itself: the default
# action prints the plist, and --install is explicit.
#
# Usage:
#   bash scripts/install-walk-away-agent.sh            # print the plist
#   bash scripts/install-walk-away-agent.sh --install  # write and load it
#   bash scripts/install-walk-away-agent.sh --status
#   bash scripts/install-walk-away-agent.sh --uninstall

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LABEL="com.negs.walk-away"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"

plist() {
    cat <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>$LABEL</string>
	<key>ProgramArguments</key>
	<array>
		<string>/bin/bash</string>
		<string>-lc</string>
		<string>cd '$REPO_ROOT' &amp;&amp; exec bash scripts/launch-agent.sh</string>
	</array>
	<key>WorkingDirectory</key>
	<string>$REPO_ROOT</string>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<true/>
	<key>ThrottleInterval</key>
	<integer>60</integer>
	<key>StandardOutPath</key>
	<string>$REPO_ROOT/logs/walk-away-agent.log</string>
	<key>StandardErrorPath</key>
	<string>$REPO_ROOT/logs/walk-away-agent.log</string>
	<key>EnvironmentVariables</key>
	<dict>
		<key>FREEBUFF_FRESH_CHATS</key>
		<string>1</string>
	</dict>
	<key>ProcessType</key>
	<string>Background</string>
</dict>
</plist>
PLIST
}

case "${1:-}" in
    --install)
        mkdir -p "$(dirname "$PLIST")" "$REPO_ROOT/logs"
        plist > "$PLIST"
        plutil -lint "$PLIST" >/dev/null
        launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
        launchctl bootstrap "gui/$(id -u)" "$PLIST"
        echo "installed $LABEL; log: $REPO_ROOT/logs/walk-away-agent.log"
        ;;
    --uninstall)
        launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
        rm -f "$PLIST"
        echo "removed $LABEL"
        ;;
    --status)
        info="$(launchctl print "gui/$(id -u)/$LABEL" 2>/dev/null)" || {
            echo "not loaded"
            exit 0
        }
        printf '%s\n' "$info" | grep -E "state|pid|last exit code"
        case "$info" in
            *"last exit code = 126"*)
                cat <<'REMEDY'
blocked: macOS refuses this checkout to a launchd process (126, "Operation not
permitted"). Grant the agent Full Disk Access, or move the checkout out of a
protected folder:
  System Settings > Privacy & Security > Full Disk Access > + > /bin/bash
then: bash scripts/install-walk-away-agent.sh --install
REMEDY
                ;;
        esac
        ;;
    "")
        plist
        ;;
    *)
        echo "usage: $0 [--install|--uninstall|--status]" >&2
        exit 2
        ;;
esac
