#!/usr/bin/env python3
"""Refuse local Negs app builds from any checkout but the canonical one."""

import subprocess
import sys
from pathlib import Path

if sys.platform == "darwin":
    EXPECTED_ROOT = Path.home() / "Downloads" / "negs-main-source-truth"
else:
    EXPECTED_ROOT = Path.home() / "Work" / "DarkNegs"
EXPECTED_BRANCH = "main"
# Agent worktrees are scratch copies of this same checkout; the human tree stays
# the only build target, so they must not make the gate refuse every build.
AGENT_WORKTREES = Path.home() / ".freebuff" / "worktrees"


def git(root: Path, *args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(root), *args],
        check=True,
        text=True,
        capture_output=True,
    ).stdout.strip()


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    if root != EXPECTED_ROOT.resolve():
        print(
            f"Build refused: use the canonical Negs checkout at {EXPECTED_ROOT} (got {root}).",
            file=sys.stderr,
        )
        return 2

    branch = git(root, "branch", "--show-current")
    if branch != EXPECTED_BRANCH:
        print(
            f"Build refused: use branch {EXPECTED_BRANCH} (current: {branch or 'detached'}).",
            file=sys.stderr,
        )
        return 2

    worktrees = git(root, "worktree", "list", "--porcelain").split("\n\n")
    paths = [block.splitlines()[0][9:] for block in worktrees if block.strip()]
    agent_worktrees = AGENT_WORKTREES.resolve()
    paths = [
        path
        for path in paths
        if not Path(path).resolve().is_relative_to(agent_worktrees)
    ]
    if paths != [str(root)]:
        print(
            "Build refused: Negs must have exactly one Git worktree, at "
            f"{root}; found: {', '.join(paths) or 'none'}.",
            file=sys.stderr,
        )
        return 2

    print(f"Canonical checkout verified: {root} ({branch}; one worktree)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
