#!/usr/bin/env python3
"""Fail the push if a `.negs` sidecar can be written bigger than it can be read.

Background masks live inside a photograph's edits as base64 PNGs, including the
inpainted patch, so a masked photograph's sidecar runs to tens of megabytes
(observed in the wild: 29 MB and 69 MB). The reader's cap once sat at 1 MiB,
which made the app reject its own files as "too large": the photograph opened
with the defaults and the saved edits were never seen, on every open.

`MAXIMUM_SIZE` is the single number that keeps writer and reader in
agreement. This check holds it above any realistic mask payload so lowering it
back under one fails here instead of silently resetting a user's edits.
"""

import pathlib
import re
import sys

SIDECAR = pathlib.Path("crates/negs-library/src/sidecar.rs")
FLOOR = 32 * 1024 * 1024


def fail(message: str) -> None:
    print(f"sidecar size guard: {message}", file=sys.stderr)
    sys.exit(1)


def main() -> None:
    if not SIDECAR.is_file():
        fail(f"{SIDECAR} is missing; update this check with the file move")
    source = SIDECAR.read_text()
    match = re.search(r"pub const MAXIMUM_SIZE: usize = ([0-9_]+);", source)
    if match is None:
        fail(
            f"no `pub const MAXIMUM_SIZE: usize` in {SIDECAR}; update this check with the format"
        )
    limit = int(match.group(1).replace("_", ""))
    if limit < FLOOR:
        fail(
            f"MAXIMUM_SIZE is {limit} bytes, below the {FLOOR}-byte floor. Masks "
            "ride in the edits, so a smaller cap makes the app reject its own "
            "sidecars as too large and photographs open with the defaults."
        )
    if not re.search(r"bytes\.len\(\)\s*>\s*MAXIMUM_SIZE", source):
        fail(
            f"{SIDECAR} no longer bounds the bytes it accepts by MAXIMUM_SIZE; keep one "
            "limit for both writer and reader, or this check cannot guard them."
        )
    if not re.search(r"take\(MAXIMUM_SIZE as u64 \+ 1\)", source):
        fail(
            f"{SIDECAR} no longer caps the read at MAXIMUM_SIZE; an unbounded read can "
            "load a file that the guard refuses."
        )
    start = source.find("pub fn write_bytes")
    write_body = source[start : start + 700] if start >= 0 else ""
    if "MAXIMUM_SIZE" not in write_body:
        fail(
            f"{SIDECAR} no longer refuses to write a sidecar above MAXIMUM_SIZE; "
            "the app could write a file it then refuses to reopen."
        )
    print(
        f"sidecar size guard: MAXIMUM_SIZE {limit} bytes (floor {FLOOR}) with masks inline"
    )


if __name__ == "__main__":
    main()
