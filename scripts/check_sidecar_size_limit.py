#!/usr/bin/env python3
"""Fail the push if a `.negs` sidecar can be written bigger than it can be read.

Background masks live inside a photograph's edits as base64 PNGs, including the
inpainted patch, so a masked photograph's sidecar runs to tens of megabytes
(observed in the wild: 29 MB and 69 MB). The reader's cap once sat at 1 MiB,
which made the app reject its own files as "too large": the photograph opened
with the defaults and the saved edits were never seen, on every open.

`PhotoSidecar.maximumSize` is the single number that keeps writer and reader in
agreement. This check holds it above any realistic mask payload so lowering it
back under one fails here instead of silently resetting a user's edits.
"""

import pathlib
import re
import sys

SIDECAR = pathlib.Path("macos/Sources/NegsApp/Sidecar.swift")
FLOOR = 32 * 1024 * 1024
MASK_KEYS = ("inpaint_patch_png_base64", "mask_png_base64")


def fail(message: str) -> None:
    print(f"sidecar size guard: {message}", file=sys.stderr)
    sys.exit(1)


def main() -> None:
    if not SIDECAR.is_file():
        fail(f"{SIDECAR} is missing; update this check with the file move")
    source = SIDECAR.read_text()
    match = re.search(r"static let maximumSize\s*=\s*([0-9_]+)", source)
    if match is None:
        fail(
            f"no `static let maximumSize` in {SIDECAR}; update this check with the format"
        )
    limit = int(match.group(1).replace("_", ""))
    if limit < FLOOR:
        fail(
            f"PhotoSidecar.maximumSize is {limit} bytes, below the {FLOOR}-byte floor. "
            "Masks ride in the edits, so a smaller cap makes the app reject its own "
            "sidecars as too large and photographs open with the defaults."
        )
    if not re.search(r"data\.count\s*<=\s*Self\.maximumSize", source):
        fail(
            f"{SIDECAR} no longer bounds the read by maximumSize; keep one limit for "
            "both writer and reader, or this check cannot guard them."
        )
    print(
        f"sidecar size guard: maximumSize {limit} bytes (floor {FLOOR}) with masks inline"
    )


if __name__ == "__main__":
    main()
