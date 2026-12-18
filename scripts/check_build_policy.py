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
warm = (ROOT / "scripts/warm_app_build.sh").read_text(encoding="utf-8")
if "flock -n 9" not in warm:
    raise SystemExit("build policy regression: warm build lock missing")
if 'exporter_bin="target/release/spektrafilm"' not in warm:
    raise SystemExit("build policy regression: Fast exporter missing from warm build")
if "check_runtime_freshness.py" not in warm:
    raise SystemExit("build policy regression: runtime freshness gate missing")
if "check_launch_artifacts.py" not in warm:
    raise SystemExit("build policy regression: launch artifact gate missing")
if "launcher_contract.sh" not in warm:
    raise SystemExit("build policy regression: launcher contract gate missing")
if "check_no_running_negs.py" not in warm:
    raise SystemExit("build policy regression: running Negs gate missing")

print("build policy: serialized, one Cargo worker")
