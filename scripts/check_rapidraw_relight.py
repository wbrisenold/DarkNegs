#!/usr/bin/env python3
"""Track RapidRAW's Relight as the upstream of `crates/negs-relight`.

RapidRAW is AGPL-3.0: this script only reads its two Relight files over the
network to notice changes. Nothing is downloaded into the repository, and no
upstream code is compiled. See `docs/agents/rapidraw-relight.md`.

Without arguments it checks the local port's anchors: the constants and
formulas that are meant to stay 1:1 with upstream. With `--fetch` it also
hashes the pinned upstream files and reports whether they moved.

    python3 scripts/check_rapidraw_relight.py
    python3 scripts/check_rapidraw_relight.py --fetch

Exit status is non-zero when a local anchor is missing, or (with `--fetch`)
when upstream's files no longer match the pin.
"""

from __future__ import annotations

import argparse
import hashlib
import pathlib
import sys
import urllib.error
import urllib.request

# The pin: what the port was written against. Update this and
# docs/agents/rapidraw-relight.md together.
PIN = {
    "repository": "https://github.com/CyberTimon/RapidRAW",
    "commit": "38903c114ae2f5fbea81e8a4a8b6b51919af3291",
    "files": {
        "src-tauri/src/effects/relight.rs": "2c240c7fcc52db748f91ad5e914bce03bdbadbf8091b7be4944aac3a752229d5",
        "src-tauri/src/shaders/relight.wgsl": "fbecae225a3be65ce3584c361317a2f762efd20453bddb2fbd0814dd1458de07",
    },
}

ROOT = pathlib.Path(__file__).resolve().parent.parent
GAIN = ROOT / "crates/negs-relight/src/gain.rs"
PARAMS = ROOT / "crates/negs-relight/src/params.rs"
COLOUR = ROOT / "crates/negs-relight/src/color.rs"

# Each anchor is a formula the port shares with RapidRAW. A missing anchor
# means someone changed the shading without revisiting the upstream mapping.
ANCHORS = {
    GAIN: [
        ("radius 0.05 + 1.45 * falloff/100", "0.05 + 1.45"),
        (
            "attenuation r^2 / (r^2 + d^2)",
            "radius * radius / (radius * radius + distance * distance)",
        ),
        (
            "wrapped Lambert",
            "(dot(normal, shade.toward) + softness) / (1.0 + softness)",
        ),
        ("specular exponent 8 + 56 * (1 - softness)", "8.0 + 56.0 * (1.0 - softness)"),
        ("specular gain shine * 2", "shine * 2.0"),
        ("intensity 0..100 maps to 4.0", "* 4.0 * (light.intensity / 100.0)"),
        (
            "lamp depth front 0.25 to 1.0 behind",
            "FRONT_DEPTH - DEPTH_REACH * (light.depth / 100.0)",
        ),
        ("spot half angle 5..85 degrees", "5.0 + 80.0 * (light.cone / 100.0)"),
        ("spot cone smoothstep", "smoothstep(outer, inner, cos_angle)"),
        ("shadow near band", "SHADOW_NEAR"),
    ],
    PARAMS: [
        ("default ambient -50", "ambient: -50.0"),
        ("default intensity 40", "intensity: 40.0"),
        ("default falloff 30", "falloff: 30.0"),
        ("default softness 25", "softness: 25.0"),
        ("spot cone default 40", "cone: 40.0"),
        ("spot feather default 50", "feather: 50.0"),
        ("directional angle default 135", "angle: 135.0"),
        ("directional elevation default 60", "elevation: 60.0"),
    ],
    COLOUR: [
        ("light colour normalised by luminance", "luminance"),
    ],
}


def check_local() -> list[str]:
    problems = []
    for path, anchors in ANCHORS.items():
        try:
            text = path.read_text()
        except FileNotFoundError:
            problems.append(f"missing {path.relative_to(ROOT)}")
            continue
        for name, needle in anchors:
            if needle not in text:
                problems.append(f"{path.relative_to(ROOT)}: {name} (`{needle}`)")
    return problems


def fetch(url: str) -> bytes:
    with urllib.request.urlopen(url, timeout=60) as response:  # noqa: S310 - fixed https URLs
        return response.read()


def check_upstream() -> list[str]:
    problems = []
    for path, pinned in PIN["files"].items():
        url = f"https://raw.githubusercontent.com/CyberTimon/RapidRAW/{PIN['commit']}/{path}"
        try:
            digest = hashlib.sha256(fetch(url)).hexdigest()
        except (urllib.error.URLError, TimeoutError) as error:
            problems.append(f"could not read {path} at the pin: {error}")
            continue
        if digest == pinned:
            print(f"pin ok    {path}")
        else:
            problems.append(
                f"upstream changed {path}\n"
                f"          pinned {pinned}\n"
                f"          now    {digest}"
            )
    return problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--fetch",
        action="store_true",
        help="also hash the pinned RapidRAW files (reads upstream over the network)",
    )
    args = parser.parse_args()

    problems = check_local()
    if not problems:
        print(
            f"local port mirrors {len(PIN['files'])} pinned upstream file(s)"
            f" at {PIN['commit'][:12]}"
        )
    if args.fetch:
        problems += check_upstream()
    for problem in problems:
        print(f"FAIL {problem}", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
