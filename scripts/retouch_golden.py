#!/usr/bin/env python3
"""Record or check Retouch JSON-lines protocol and preview fixtures.

Protocol mode compares replies. Preview mode opens a JPEG or TIFF with
`open`, renders the default look, and records or compares the preview JPEGs.

Ping device fields are normalized because GPU and CPU differ.

Usage:
  python3 scripts/retouch_golden.py --engine ".work/RapidRetouch/engine/.venv/bin/rapidretouch-engine" --record retouch-native/tests/golden/protocol.json
  python3 scripts/retouch_golden.py --engine "retouch-native/target/release/negs-retouch-native" --check retouch-native/tests/golden/protocol.json
  python3 scripts/retouch_golden.py --engine ".work/RapidRetouch/engine/.venv/bin/rapidretouch-engine" --preview app/assets/samples/"Window Portrait.jpg" --record-preview /tmp/retouch-preview-python
  python3 scripts/retouch_golden.py --engine "retouch-native/target/release/negs-retouch-native" --preview app/assets/samples/"Window Portrait.jpg" --check-preview /tmp/retouch-preview-python
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

REQUESTS = [
    {"id": 1, "method": "ping", "params": {}},
    {"id": 2, "method": "models", "params": {}},
    {"id": 3, "method": "accept_licence", "params": {"model_id": "lama"}},
    {"id": 4, "method": "forget", "params": {"path": "/tmp/negs-golden.jpg"}},
    {"id": 5, "method": "does_not_exist", "params": {}},
]


def normalize(reply: dict) -> dict:
    result = reply.get("result")
    if isinstance(result, dict) and "device" in result:
        result = dict(result)
        result["device"] = "<device>"
        result["cuda"] = "<bool>"
        reply = dict(reply)
        reply["result"] = result
    return reply


PREVIEW_EDGE = 2048
PREVIEW_META_KEYS = (
    "width",
    "height",
    "bit_depth",
    "removals",
    "removal_kinds",
    "mask_edits",
    "region_edits",
)


def preview_meta(opened: dict, turns: int) -> dict:
    meta = {key: opened.get(key) for key in PREVIEW_META_KEYS}
    meta["turns"] = turns
    return meta


def read_reply(process: subprocess.Popen[str]) -> dict:
    while True:
        line = process.stdout.readline()
        if not line:
            try:
                process.wait(timeout=2)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
            stderr = process.stderr.read().strip() if process.stderr else ""
            raise RuntimeError(
                f"engine stopped before a reply (exit {process.returncode}): {stderr[-500:]}"
            )
        message = json.loads(line)
        if "event" not in message:
            return message


def run(engine: str, requests: list[dict]) -> list[dict]:
    with tempfile.TemporaryDirectory(prefix="negs-retouch-golden-") as root:
        env = dict(os.environ)
        env["XDG_DATA_HOME"] = str(Path(root) / "data")
        env["XDG_CONFIG_HOME"] = str(Path(root) / "config")
        return run_with_env(engine, requests, env)


def run_with_env(engine: str, requests: list[dict], env: dict[str, str]) -> list[dict]:
    process = subprocess.Popen(
        [*shlex.split(engine), "serve"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
        env=env,
    )
    try:
        ready = json.loads(process.stdout.readline())
        if ready != {"event": "ready"}:
            raise RuntimeError(f"expected ready event, got {ready!r}")
        replies = []
        for request in requests:
            assert process.stdin is not None
            process.stdin.write(json.dumps(request) + "\n")
            process.stdin.flush()
            replies.append(normalize(read_reply(process)))
        process.stdin.close()
        code = process.wait(timeout=120)
        if code != 0:
            stderr = process.stderr.read().strip().splitlines()
            detail = stderr[-1] if stderr else f"exit {code}"
            raise RuntimeError(detail)
        return replies
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()


def preview(engine: str, image: Path, turns: int) -> tuple[dict, bytes, bytes]:
    replies = run(
        engine,
        [
            {"id": 1, "method": "open", "params": {"path": str(image), "turns": turns}},
            {"id": 2, "method": "render", "params": {}},
        ],
    )
    opened = replies[0].get("result")
    rendered = replies[1].get("result")
    if not isinstance(opened, dict) or not isinstance(rendered, dict):
        raise RuntimeError(f"open or render failed: {replies!r}")
    return opened, decode(opened), decode(rendered)


def decode(reply: dict) -> bytes:
    preview = reply.get("preview")
    if not isinstance(preview, str):
        raise RuntimeError("reply has no preview")
    return base64.b64decode(preview, validate=True)


def record_preview(engine: str, image: Path, folder: Path, turns: int) -> int:
    opened, open_jpeg, render_jpeg = preview(engine, image, turns)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "open.jpg").write_bytes(open_jpeg)
    (folder / "render.jpg").write_bytes(render_jpeg)
    meta = preview_meta(opened, turns)
    (folder / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")
    print(f"recorded previews in {folder}")
    return 0


def compare_preview(
    engine: str,
    image: Path,
    folder: Path,
    turns: int,
    max_delta: int,
) -> int:
    from io import BytesIO

    from PIL import Image, ImageChops, ImageStat

    opened, open_jpeg, render_jpeg = preview(engine, image, turns)
    meta = preview_meta(opened, turns)
    expected_meta = json.loads((folder / "meta.json").read_text())
    if meta != expected_meta:
        print(f"retouch preview: meta differs: {meta} != {expected_meta}", file=sys.stderr)
        return 1
    long_edge = max(opened.get("width") or 0, opened.get("height") or 0)
    limit = 0 if long_edge <= PREVIEW_EDGE else max_delta
    failed = False
    for name, current_jpeg in (("open.jpg", open_jpeg), ("render.jpg", render_jpeg)):
        with Image.open(folder / name) as reference, Image.open(BytesIO(current_jpeg)) as current:
            reference = reference.convert("RGB")
            current = current.convert("RGB")
            if reference.size != current.size:
                print(
                    f"retouch preview: {name} size {current.size} != {reference.size}",
                    file=sys.stderr,
                )
                failed = True
                continue
            difference = ImageChops.difference(reference, current)
            stats = ImageStat.Stat(difference)
            largest = max(max(band) for band in stats.extrema)
            mean = max(stats.mean)
            print(f"{name}: max delta {largest} (limit {limit}), mean delta {mean:.3f}")
            if largest > limit:
                failed = True
    if failed:
        print("retouch preview: previews differ", file=sys.stderr)
        return 1
    print("retouch preview: previews match")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--engine", required=True, help="command that accepts 'serve'")
    parser.add_argument("--record", type=Path)
    parser.add_argument("--check", type=Path)
    parser.add_argument("--preview", type=Path)
    parser.add_argument("--record-preview", type=Path)
    parser.add_argument("--check-preview", type=Path)
    parser.add_argument("--turns", type=int, default=0)
    parser.add_argument(
        "--max-delta",
        type=int,
        default=3,
        help="max channel delta for previews larger than 2048 px",
    )
    args = parser.parse_args()

    try:
        if args.preview:
            if bool(args.record_preview) == bool(args.check_preview):
                parser.error("use one of --record-preview or --check-preview")
            if args.record_preview:
                return record_preview(
                    args.engine, args.preview, args.record_preview, args.turns
                )
            return compare_preview(
                args.engine,
                args.preview,
                args.check_preview,
                args.turns,
                args.max_delta,
            )
        if bool(args.record) == bool(args.check):
            parser.error("use --record, --check, or --preview")
        replies = run(args.engine, REQUESTS)
    except (ImportError, OSError, RuntimeError, ValueError) as error:
        print(f"retouch golden: {error}", file=sys.stderr)
        return 1

    current = [
        {"request": request, "response": reply}
        for request, reply in zip(REQUESTS, replies, strict=True)
    ]
    if args.record:
        args.record.parent.mkdir(parents=True, exist_ok=True)
        args.record.write_text(json.dumps(current, indent=2) + "\n")
        print(f"recorded {len(current)} replies in {args.record}")
        return 0

    expected = json.loads(args.check.read_text())
    if expected != current:
        print(f"retouch golden: {args.check} differs", file=sys.stderr)
        for want, got in zip(expected, current, strict=False):
            if want != got:
                print(f" want {json.dumps(want)}", file=sys.stderr)
                print(f"  got {json.dumps(got)}", file=sys.stderr)
        return 1
    print(f"retouch golden: {len(current)} replies match {args.check}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
