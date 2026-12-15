#!/usr/bin/env python3
"""Keep audit findings fixed until every score is 10/10.

PostToolUse: after an audit, send a fix-and-re-audit instruction.
Stop: block turn end while the latest audit is below 10/10.
Stops nagging after three audits with no score progress.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCORE = re.compile(
    r"\b(SPEC|DESIGN|CORRECTNESS|QUALITY)\b[^\n\r]{0,80}?(\d+(?:\.\d+)?)\s*/\s*10",
    re.I,
)
AUDIT_TOOLS = {"agent", "task", "freebuff_auditor", "freebuff-auditor", "spawn_agents"}
STALL_LIMIT = 3
STALE_SECONDS = 6 * 60 * 60


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for item in value.values():
            yield from strings(item)
    elif isinstance(value, list):
        for item in value:
            yield from strings(item)


def payload_text(data):
    parts = []
    for key in ("tool_response", "last_assistant_message"):
        if key in data:
            parts.extend(strings(data[key]))
    return "\n".join(parts)


def scores(text):
    found = {}
    for match in SCORE.finditer(text):
        found[match.group(1).upper()] = float(match.group(2))
    return found if len(found) >= 2 else {}


def low_scores(found):
    return {name: value for name, value in found.items() if value < 10}


def is_audit(data):
    name = str(data.get("tool_name", "")).lower()
    if name in {"freebuff_auditor", "freebuff-auditor"}:
        return True
    if name not in AUDIT_TOOLS:
        return False
    blob = json.dumps(data.get("tool_input", {}), ensure_ascii=False).lower()
    return "audit" in blob or "freebuff-auditor" in blob


def under_root(data):
    cwd = data.get("cwd")
    if not cwd:
        return True
    try:
        cwd = Path(str(cwd)).resolve()
    except OSError:
        return False
    return cwd == ROOT or ROOT in cwd.parents


def state_dir():
    runtime = os.environ.get("XDG_RUNTIME_DIR")
    if runtime and Path(runtime).is_dir():
        return Path(runtime)
    return Path(tempfile.gettempdir())


def state_file(data):
    key = str(data.get("session_id") or data.get("cwd") or ROOT)
    safe = re.sub(r"[^A-Za-z0-9_.-]+", "_", key)[:80]
    return state_dir() / f"negs-audit-loop-{safe}.json"


def read_state(path):
    try:
        state = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    if not isinstance(state, dict):
        return {}
    if time.time() - float(state.get("created", 0)) > STALE_SECONDS:
        clear_state(path)
        return {}
    return state


def save_state(path, state):
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(
            "w", dir=path.parent, prefix=f".{path.name}.", suffix=".tmp", delete=False
        ) as handle:
            temporary = Path(handle.name)
            json.dump(state, handle, sort_keys=True)
        temporary.replace(path)
    except OSError:
        if temporary:
            try:
                temporary.unlink()
            except OSError:
                pass


def clear_state(path):
    try:
        path.unlink()
    except OSError:
        pass


def instruction(low, rounds):
    scores_text = ", ".join(f"{name} {value:g}/10" for name, value in sorted(low.items()))
    return (
        f"AUDIT LOOP: audit scores are not 10/10 ({scores_text}). "
        "Fix every finding the audit names now. Do not stop or summarize. "
        "Run the relevant checks, then run the audit again. "
        "Repeat until all scores are 10/10. "
        "If a finding cannot be fixed, say exactly what blocks it. "
        f"Round {rounds}."
    )


def self_test():
    sample = (
        "| SPEC | 9/10 |\n| DESIGN | 10/10 |\n"
        "| CORRECTNESS | 8/10 |\n| QUALITY | 10/10 |"
    )
    found = scores(sample)
    assert found == {"SPEC": 9.0, "DESIGN": 10.0, "CORRECTNESS": 8.0, "QUALITY": 10.0}
    assert low_scores(found) == {"SPEC": 9.0, "CORRECTNESS": 8.0}
    assert scores("10/10") == {}
    assert is_audit({"tool_name": "spawn_agents", "tool_input": {"agents": [{"agent_type": "freebuff-auditor"}]}})
    assert not is_audit({"tool_name": "read_files", "tool_input": {"paths": ["a"]}})
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "state.json"
        state = {"created": time.time(), "round": 1, "best": 39, "scores": {"SPEC": 9.0}}
        save_state(path, state)
        assert read_state(path) == state
        clear_state(path)
        assert read_state(path) == {}
    print("self-test ok")
    return 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--event", default="")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--reset", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()

    try:
        data = json.load(sys.stdin)
    except (OSError, ValueError):
        data = {}
    if not isinstance(data, dict):
        data = {}
    if args.reset and not data.get("cwd"):
        data["cwd"] = str(Path.cwd())
    if not under_root(data):
        return 0

    event = args.event or str(data.get("hook_event_name", ""))
    path = state_file(data)
    state = read_state(path)

    if args.reset:
        clear_state(path)
        print(f"cleared {path}")
        return 0

    if event == "Stop":
        found = scores(payload_text(data))
        if found:
            low = low_scores(found)
            if not low:
                clear_state(path)
                return 0
            if not low_scores(state.get("scores", {})):
                state = {
                    "created": time.time(),
                    "scores": low,
                    "best": sum(found.values()),
                    "stalls": 0,
                    "round": 1,
                }
                save_state(path, state)
        low = low_scores(state.get("scores", {}))
        if low and not state.get("stalled"):
            reason = instruction(low, int(state.get("round", 0)))
            print(json.dumps({"decision": "block", "reason": reason}), flush=True)
        return 0

    if not is_audit(data):
        low = low_scores(state.get("scores", {}))
        if low and not state.get("stalled"):
            print(instruction(low, int(state.get("round", 0))), file=sys.stderr)
            return 2
        return 0

    found = scores(payload_text(data))
    if not found:
        return 0
    low = low_scores(found)
    if not low:
        clear_state(path)
        return 0

    total = sum(found.values())
    best = float(state.get("best", 0))
    progress = total > best
    stalls = 0 if progress else int(state.get("stalls", 0)) + 1
    rounds = int(state.get("round", 0)) + 1
    next_state = {
        "created": state.get("created") or time.time(),
        "scores": low,
        "best": max(best, total),
        "stalls": stalls,
        "round": rounds,
    }
    if progress:
        save_state(path, next_state)
        print(instruction(low, rounds), file=sys.stderr)
        return 2
    if stalls >= STALL_LIMIT:
        next_state["stalled"] = True
        save_state(path, next_state)
        print(
            f"AUDIT LOOP: no score progress after {stalls} audits. "
            "Fix the remaining finding or report exactly what blocks it. "
            "The hook will stop asking after this.",
            file=sys.stderr,
        )
        return 2
    save_state(path, next_state)
    print(instruction(low, rounds), file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
