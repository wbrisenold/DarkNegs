#!/usr/bin/env python3
"""Fail when app runtime binaries are missing or older than source."""

from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
BINARIES = {
    "app": ROOT / "app/target/dev-fast/Negs",
    "helper": ROOT / "target/dev-fast/spektrafilm-native",
    "exporter": ROOT / "target/dev-fast/spektrafilm",
}

def newer_source(binary: Path) -> Path | None:
    if not binary.is_file() or not binary.stat().st_mode & 0o111:
        return Path("missing")
    roots = [ROOT / "crates", ROOT / "Cargo.toml", ROOT / "Cargo.lock"]
    if binary == BINARIES["app"]:
        roots += [ROOT / "app/src", ROOT / "app/build.rs", ROOT / "app/Cargo.toml", ROOT / "app/Cargo.lock"]
    for root in roots:
        files = [root] if root.is_file() else root.rglob("*")
        for path in files:
            if any(part == "target" for part in path.parts):
                continue
            if path.is_file() and path.stat().st_mtime > binary.stat().st_mtime:
                return path.relative_to(ROOT)
    return None

failures = []
for name, binary in BINARIES.items():
    source = newer_source(binary)
    if source is not None:
        failures.append(f"{name}: {binary.relative_to(ROOT)} stale ({source})")
if failures:
    print("runtime freshness failed:\n" + "\n".join(failures), file=sys.stderr)
    raise SystemExit(1)
print("runtime freshness passed: dev-fast app, helper, exporter")
