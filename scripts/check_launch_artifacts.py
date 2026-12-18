#!/usr/bin/env python3
"""Fail when user launch artifacts differ from freshly built app."""

from hashlib import sha256
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
app = ROOT / "app/target/release/Negs"
artifacts = [ROOT / "dist/Negs-x86_64.AppImage", ROOT / "bin/Negs-x86_64.AppImage"]
direct = ROOT / "bin/Negs-direct"
failures = []
if not app.is_file():
    failures.append("app binary missing")
for artifact in artifacts:
    if not artifact.is_file() or not artifact.stat().st_mode & 0o111:
        failures.append(f"missing launch artifact: {artifact.relative_to(ROOT)}")
    elif app.is_file() and artifact.stat().st_mtime < app.stat().st_mtime:
        failures.append(f"launch artifact older than app: {artifact.relative_to(ROOT)}")
if all(artifact.is_file() for artifact in artifacts):
    hashes = {sha256(artifact.read_bytes()).hexdigest() for artifact in artifacts}
    if len(hashes) != 1:
        failures.append("dist and bin AppImages differ")
for name in ("Negs", "Negs.bin", "Negs.runtime", "Negs.core", "spektrafilm-native", "spektrafilm-worker", "spektrafilm"):
    path = direct / name
    if not path.is_file() or not path.stat().st_mode & 0o111:
        failures.append(f"missing direct bundle file: {path.relative_to(ROOT)}")
    elif app.is_file() and path.stat().st_mtime < app.stat().st_mtime:
        failures.append(f"direct bundle file older than app: {path.relative_to(ROOT)}")
if failures:
    print("launch artifact gate failed:\n" + "\n".join(failures), file=sys.stderr)
    raise SystemExit(1)
print("launch artifact gate passed: dist and bin AppImages match")
