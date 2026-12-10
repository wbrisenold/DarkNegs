#!/usr/bin/env python3
"""Validate model-neutral role prompts without third-party packages."""

from __future__ import annotations

import re
import sys
from pathlib import Path

REQUIRED = ("role", "purpose", "inputs", "outputs", "tools", "level")
HEADINGS = ("## Procedure", "## Output contract", "## Failure handling", "## Safety")
FORBIDDEN = re.compile(r"^\s*(model|model_id|provider)\s*:", re.IGNORECASE)


def fail(message: str) -> None:
    print(message, file=sys.stderr)


def check(path: Path) -> list[str]:
    errors: list[str] = []
    text = path.read_text(encoding="utf-8")
    if not text.startswith("---\n"):
        return [f"{path}: missing frontmatter"]
    end = text.find("\n---\n", 4)
    if end < 0:
        return [f"{path}: unclosed frontmatter"]
    front = text[4:end].splitlines()
    fields: dict[str, str] = {}
    for line in front:
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        match = re.match(r"^([A-Za-z_]+):\s*(.+)$", line)
        if not match:
            errors.append(f"{path}: malformed frontmatter line: {line}")
            continue
        key, value = match.group(1), match.group(2).strip()
        if key in fields:
            errors.append(f"{path}: duplicate field {key}")
        fields[key] = value
    for key in REQUIRED:
        if not fields.get(key):
            errors.append(f"{path}: missing or empty {key}")
    expected = path.stem
    if fields.get("role") != expected:
        errors.append(f"{path}: role must be {expected}")
    for line_no, line in enumerate(text.splitlines(), 1):
        if FORBIDDEN.match(line):
            errors.append(f"{path}:{line_no}: forbidden model/provider binding")
    for heading in HEADINGS:
        if heading not in text:
            errors.append(f"{path}: missing {heading}")
    return errors


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: check-roles.py ROLES_DIR", file=sys.stderr)
        return 2
    root = Path(sys.argv[1])
    files = sorted(root.glob("*.md"))
    errors: list[str] = []
    for path in files:
        errors.extend(check(path))
    if len(files) < 9:
        errors.append(f"{root}: need at least 9 roles, found {len(files)}")
    if errors:
        for error in errors:
            fail(error)
        return 1
    print(f"role check: {len(files)} roles, no model binding")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
