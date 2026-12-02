#!/usr/bin/env python3
"""Validate local fork README screenshots and distinct screenshot assets."""

from collections import defaultdict
import hashlib
from pathlib import Path
import re
import sys


ROOT = Path(__file__).resolve().parents[1]
DOCUMENTS = (ROOT / "README.md", ROOT / "docs/upstream-fork-feature-comparison.md")
SCREENSHOTS = ROOT / "docs/readme"
MARKDOWN_IMAGE = re.compile(r"!\[[^\]]*\]\(([^)\s]+)(?:\s+[^)]*)?\)")
# Temporary issue #62 baseline; remove after both files hold fresh app captures.
KNOWN_DUPLICATE = (
    "15533e6a484febb866d05a33c95811cf510e50bf9b11d6790e57c25f3b61d07c",
    frozenset({"editable-masks.webp", "object-removal.webp"}),
)


def check() -> int:
    errors = []
    referenced = set()
    for document in DOCUMENTS:
        for match in MARKDOWN_IMAGE.finditer(document.read_text(encoding="utf-8")):
            target = match.group(1).split("#", 1)[0]
            if "://" in target or target.startswith("data:"):
                continue
            path = (document.parent / target).resolve()
            if not path.is_relative_to(ROOT) or not path.is_file():
                errors.append(f"{document.relative_to(ROOT)} image link missing or outside repository: {target}")
                continue
            if path.suffix.lower() == ".webp":
                referenced.add(path)

    for path in sorted(referenced):
        data = path.read_bytes()
        if len(data) < 12 or data[:4] != b"RIFF" or data[8:12] != b"WEBP":
            errors.append(f"invalid WebP signature: {path.relative_to(ROOT)}")

    hashes = defaultdict(list)
    for path in sorted(SCREENSHOTS.glob("*.webp")):
        hashes[hashlib.sha256(path.read_bytes()).hexdigest()].append(path.name)
    for digest, names in hashes.items():
        if len(names) < 2:
            continue
        pair = frozenset(names)
        if (digest, pair) == KNOWN_DUPLICATE:
            print(f"KNOWN DUPLICATE (issue #62 remains open): {', '.join(sorted(names))} ({digest})")
        else:
            errors.append(f"duplicate screenshot bytes: {', '.join(sorted(names))} ({digest})")

    if errors:
        print("\n".join(f"ERROR: {error}" for error in errors), file=sys.stderr)
        return 1
    print(f"Validated {len(referenced)} linked WebP screenshots and signatures across the README and feature comparison.")
    return 0


if __name__ == "__main__":
    raise SystemExit(check())
