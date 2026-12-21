#!/usr/bin/env python3
"""Block local Cargo work outside scripts/warm_app_build.sh.

Reads a PreToolUse hook payload on stdin (Claude Code and Freebuff both put the
shell command at ``tool_input.command``). Exit 2 blocks the call and shows the
reason to the agent. Every other command passes untouched.

Only the warm app build is local; CI owns tests, clippy, examples, benchmarks
and debug profiles. See AGENTS.md "Local warm build gate".
"""

from __future__ import annotations

import json
import re
import sys

ALLOWED = "warm_app_build.sh"
BLOCKED_SUBCOMMANDS = {
    "build",
    "check",
    "clippy",
    "test",
    "run",
    "bench",
    "fix",
    "doc",
    "install",
    "package",
}
# `cargo build ...` at the start of a segment, after `cd x &&`, or after a
# leading env assignment such as `CARGO_PROFILE_DEV_DEBUG=2 cargo test`.
CARGO = re.compile(r"(?:^|[\s;&|(])cargo\s+([a-z-]+)")
SEGMENT_SPLIT = re.compile(r"&&|\|\||[;|\n]")

MESSAGE = (
    "Blocked: local Cargo work goes through scripts/warm_app_build.sh only "
    "(dev-fast app, spektrafilm-native, and Fast spektrafilm exporter, skipped when warm). "
    "Tests, clippy, examples, benchmarks and debug profiles are CI's. "
    "Run scripts/warm_app_build.sh, or push for CI."
)


def command_of(payload: object) -> str:
    if not isinstance(payload, dict):
        return ""
    tool_input = payload.get("tool_input")
    if isinstance(tool_input, dict):
        command = tool_input.get("command")
        if isinstance(command, str):
            return command
    command = payload.get("command")
    return command if isinstance(command, str) else ""


def blocked(command: str) -> bool:
    if ALLOWED in command:
        return False
    for segment in SEGMENT_SPLIT.split(command):
        for match in CARGO.finditer(segment):
            if match.group(1) in BLOCKED_SUBCOMMANDS:
                return True
    return False


def main() -> int:
    raw = sys.stdin.read()
    try:
        payload = json.loads(raw) if raw.strip() else {}
    except json.JSONDecodeError:
        return 0
    if blocked(command_of(payload)):
        print(MESSAGE, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
