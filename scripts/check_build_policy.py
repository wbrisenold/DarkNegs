#!/usr/bin/env python3
"""Regression gate for serialized, single-worker local builds."""

from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
config = (ROOT / ".cargo/config.toml").read_text(encoding="utf-8")
agents = (ROOT / "AGENTS.md").read_text(encoding="utf-8")

if "jobs = 1" not in config:
    raise SystemExit("build policy regression: .cargo/config.toml must set jobs = 1")
if "Builds are strictly serialized" not in agents:
    raise SystemExit("build policy regression: AGENTS.md must require serialized builds")
if "flock -n 9" not in (ROOT / "scripts/warm_app_build.sh").read_text(encoding="utf-8"):
    raise SystemExit("build policy regression: warm build lock missing")

print("build policy: serialized, one Cargo worker")
