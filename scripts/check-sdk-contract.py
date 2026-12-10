#!/usr/bin/env python3
"""Check the SDK adapter's role-to-tool map against the actual role pack."""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROLES = ROOT / ".agents" / "roles"
DOC = ROOT / "docs" / "agents" / "sdk-adapter.md"
WRITE_TOOLS = {
    "write_file",
    "str_replace",
    "apply_patch",
    "propose_write_file",
    "propose_str_replace",
}


def main() -> int:
    errors: list[str] = []
    doc = DOC.read_text(encoding="utf-8")
    rows = {}
    for line in doc.splitlines():
        match = re.match(r"^\|\s*`?([a-z-]+)`?\s*\|\s*(.*?)\s*\|$", line)
        if match and match.group(1) != "---":
            rows[match.group(1)] = set(re.findall(r"`([a-z_]+)`", match.group(2)))
    roles = {path.stem for path in ROLES.glob("*.md")}
    if set(rows) != roles:
        missing = sorted(roles - set(rows))
        extra = sorted(set(rows) - roles)
        if missing:
            errors.append(f"missing SDK tool rows: {', '.join(missing)}")
        if extra:
            errors.append(f"unknown SDK tool rows: {', '.join(extra)}")
    for role in sorted(roles):
        tools = rows.get(role, set())
        if not tools and role != "thinker":
            errors.append(f"{role}: no tools mapped")
        if role in {
            "auditor",
            "reviewer",
            "researcher",
            "librarian",
            "explorer",
            "thinker",
        }:
            bad = sorted(tools & WRITE_TOOLS)
            if bad:
                errors.append(
                    f"{role}: read-only role maps write tools: {', '.join(bad)}"
                )
    for needle in (
        "Pinned package: `0.10.7`",
        "toolNames",
        "AgentDefinition",
        "includeHomeSkills",
        "disableAgentRegistry",
    ):
        if needle not in doc:
            errors.append(f"adapter doc lacks {needle}")
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        return 1
    print(f"SDK contract: {len(roles)} roles mapped, read-only tools constrained")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
