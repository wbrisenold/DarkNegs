#!/usr/bin/env python3
"""Prepare deterministic, disposable hard-link catalogs for the Negs grid benchmark."""

import argparse
import os
import shutil
from pathlib import Path


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "photo",
        type=Path,
        help="known-good JPEG, TIFF, or RAW used as each catalog entry",
    )
    parser.add_argument(
        "--output",
        type=Path,
        default=Path("target/macos-app/intel-grid-catalogs"),
        help="generated output root (default: target/macos-app/intel-grid-catalogs)",
    )
    args = parser.parse_args()
    photo = args.photo.expanduser().resolve(strict=True)
    if not photo.is_file() or not photo.suffix:
        parser.error("photo must be an existing file with a supported extension")

    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    extension = photo.suffix.lower()
    catalogs = [(count, output / f"catalog-{count}") for count in (1_000, 5_000)]
    seed = output / f"source{extension}"
    for _, catalog in catalogs:
        if catalog.exists() and any(catalog.iterdir()):
            parser.error(f"refusing to overwrite non-empty catalog: {catalog}")
    if seed.exists():
        parser.error(f"refusing to overwrite existing benchmark source: {seed}")

    shutil.copy2(photo, seed)

    for count, catalog in catalogs:
        catalog.mkdir(exist_ok=True)
        for index in range(count):
            os.link(seed, catalog / f"{index:05d}{extension}")
        print(f"{count} entries: {catalog}")
        print(f"SPEKTRAFILM_BENCHMARK_PHOTO={catalog / f'00000{extension}'}")


if __name__ == "__main__":
    main()
