#!/usr/bin/env python3
"""Block artifact handoff while an old Negs process is still running."""

from pathlib import Path
import os
import sys

root = Path(__file__).resolve().parents[1]
hits = []
for entry in Path("/proc").glob("[0-9]*"):
    try:
        pid = int(entry.name)
        exe = os.readlink(entry / "exe")
        cmdline = (entry / "cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace").strip()
    except (OSError, ValueError):
        continue
    if not cmdline or pid == os.getpid():
        continue
    if Path(exe).name in {"Negs", "Negs.bin", "Negs.core", "Negs.runtime"} and (
        str(root) in exe or "Negs" in cmdline
    ):
        hits.append((pid, exe, cmdline))
if hits:
    print("running Negs gate failed: close old app before build handoff", file=sys.stderr)
    for pid, exe, cmdline in hits:
        print(f"PID {pid}: {exe} :: {cmdline}", file=sys.stderr)
    raise SystemExit(1)
print("running Negs gate passed: no app process holds stale code")
