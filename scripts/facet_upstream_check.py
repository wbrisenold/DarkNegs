#!/usr/bin/env python3
"""Report drift between the Facet port and upstream.

Reads the pinned commit from `crates/negs-cull/src/lib.rs`, asks GitHub what
changed since it, and lists the files the port mirrors. Run before bumping the
commit; the crate itself never touches the network.
"""

from __future__ import annotations

import json
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIB = ROOT / "crates/negs-cull/src/lib.rs"
API = "https://api.github.com/repos/ncoevoet/facet"
MIRRORED = (
    "analyzers/technical.py",
    "analyzers/aesthetic_clip.py",
    "processing/scorer.py",
    "processing/burst_score.py",
    "config/category_filter.py",
    "config/percentile_normalizer.py",
    "config/scoring_config.default.json",
)


def pinned() -> str:
    match = re.search(r'FACET_COMMIT: &str = "([0-9a-f]{40})"', LIB.read_text())
    if not match:
        raise SystemExit("no FACET_COMMIT in crates/negs-cull/src/lib.rs")
    return match.group(1)


def get(url: str) -> dict:
    request = urllib.request.Request(
        url, headers={"Accept": "application/vnd.github+json"}
    )
    with urllib.request.urlopen(request, timeout=30) as reply:
        return json.load(reply)


def main() -> int:
    base = pinned()
    branch = sys.argv[1] if len(sys.argv) > 1 else "master"
    try:
        compare = get(f"{API}/compare/{base}...{branch}")
    except urllib.error.HTTPError as error:
        raise SystemExit(f"GitHub API error {error.code} for {branch}") from error
    files = [entry["filename"] for entry in compare.get("files", [])]
    mirrored = [name for name in files if name in MIRRORED]
    print(f"pinned   {base}")
    print(f"upstream {branch}: {compare.get('ahead_by', 0)} commits ahead")
    if not files:
        print("no upstream change")
        return 0
    print("mirrored files changed:")
    for name in mirrored:
        print(f"  {name}")
    if mirrored:
        print(
            f"port the change, then bump FACET_COMMIT ({API}/compare/{base}...{branch})"
        )
        return 1
    print("no mirrored file changed; the pinned commit can stay")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
