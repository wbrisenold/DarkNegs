#!/usr/bin/env python3
"""Regenerate Blender's AgX/PBR colour data and the reference fixtures.

Not used by the build or CI: the checked-in tables and fixtures make the tests
offline and deterministic. Run this to refresh them, or to prove the recorded
values still come from the pinned Blender configuration.

Requires PyOpenColorIO (``pip install opencolorio``) and numpy; they are the
independent reference processor, not part of the Rust implementation.

    python3 scripts/generate_blender_agx_reference.py

Writes the binary tables in ``crates/spektrafilm-core/data/agx`` and the JSON
fixtures beside them. Every download is verified against the pinned SHA-256
values below.
"""

import json
import struct
from hashlib import sha256
from pathlib import Path
from urllib.request import urlopen

import numpy as np
import PyOpenColorIO as ocio

BLENDER = "v4.5.0"
BASE = (
    "https://raw.githubusercontent.com/blender/blender/"
    f"{BLENDER}/release/datafiles/colormanagement"
)
ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "crates/spektrafilm-core/data/agx"

SHAS = {
    "config.ocio": "aa4142b29b5a472aa5cb895020aa8cb673c95a31660eeee451f8a820694d3b16",
    "AgX_Base_sRGB.cube": "e707a36f3e90ee79bc342332febf91334c02ce3974cac700ece00ca9d4507491",
    "pbrNeutral.cube": "cc177eeaa09e43a7d1a3e59e0745beba09a5190764259db58a485513a143f0b9",
    "luminance_compensation_bt2020.cube": "e3f5adcd8c08f77a96be141e8d504d58125cc80216a7a641abc970c85840cfd2",
    "xyz_E_to_D65.spimtx": "24c1d78b42022f9a996b0f568b3fd6ceadb70a41e58520bc720fd618559c5301",
}

LOG2_MIN = -12.47393
LOG2_MAX = 12.5260688117
LOOK_SIZE = 45
# The two strongest contrast looks need a finer grid: their knee is steep
# enough that the AgX formation amplifies a 45³ interpolation error.
LOOK_SIZES = {"very_high_contrast": 65, "high_contrast": 65}

# Linear Rec.709 to FilmLight E-Gamut, the same matrix the Rust modules use.
TO_E_GAMUT = np.array(
    [
        [0.559463064919659, 0.30477582028409733, 0.1358129409288712],
        [0.0762332697583705, 0.787952455290544, 0.13577485341553902],
        [0.06553751347742068, 0.16454273821484988, 0.7697415798719154],
    ]
)

LOOKS = {
    "punchy": "AgX - Punchy",
    "greyscale": "AgX - Greyscale",
    "very_high_contrast": "AgX - Very High Contrast",
    "high_contrast": "AgX - High Contrast",
    "medium_high_contrast": "AgX - Medium High Contrast",
    "base_contrast": "AgX - Base Contrast",
    "medium_low_contrast": "AgX - Medium Low Contrast",
    "low_contrast": "AgX - Low Contrast",
    "very_low_contrast": "AgX - Very Low Contrast",
}

CASES = [
    [0.0, 0.0, 0.0],
    [1e-6] * 3,
    [1e-4] * 3,
    [0.001] * 3,
    [0.005] * 3,
    [0.01] * 3,
    [0.02] * 3,
    [0.05] * 3,
    [0.1] * 3,
    [0.18] * 3,
    [0.25] * 3,
    [0.5] * 3,
    [0.75] * 3,
    [1.0] * 3,
    [1.5] * 3,
    [2.0] * 3,
    [4.0] * 3,
    [8.0] * 3,
    [16.0] * 3,
    [0.18, 0.02, 0.02],
    [0.02, 0.18, 0.02],
    [0.02, 0.02, 0.18],
    [0.8, 0.1, 0.05],
    [0.05, 0.6, 0.1],
    [0.05, 0.1, 0.7],
    [0.9, 0.6, 0.1],
    [0.5, 0.2, 0.05],
    [0.2, 0.5, 0.8],
    [0.7, 0.9, 0.2],
    [0.9, 0.2, 0.7],
    [0.003, 0.002, 0.001],
    [0.04, 0.9, 0.02],
]

LOOK_CASES = [
    [0.0, 0.0, 0.0],
    [1e-4] * 3,
    [0.001] * 3,
    [0.01] * 3,
    [0.02] * 3,
    [0.05] * 3,
    [0.1] * 3,
    [0.18] * 3,
    [0.25] * 3,
    [0.5] * 3,
    [1.0, 1.0, 1.0],
    [2.0] * 3,
    [4.0] * 3,
    [8.0] * 3,
    [0.5, 0.2, 0.05],
    [0.2, 0.5, 0.8],
    [0.9, 0.1, 0.05],
    [0.05, 0.6, 0.1],
]


def fetch(directory: Path, name: str) -> None:
    url = f"{BASE}/{'luts/' if name != 'config.ocio' else ''}{name}"
    with urlopen(url) as response:
        data = response.read()
    digest = sha256(data).hexdigest()
    if digest != SHAS[name]:
        raise SystemExit(f"{url} has SHA-256 {digest}, expected {SHAS[name]}")
    (directory / name).write_bytes(data)


def write_3d(name: str, table: np.ndarray) -> None:
    size = table.shape[0]
    # `.cube` order: red varies fastest.
    values = np.transpose(table, (2, 1, 0, 3)).astype("<f4").tobytes()
    with open(DATA / name, "wb") as handle:
        handle.write(b"NEGSLUT3")
        handle.write(struct.pack("<I", size))
        handle.write(values)
    print(f"wrote {name} ({size}³)")


def read_cube(path: Path) -> np.ndarray:
    size = None
    values = []
    for line in path.read_text().splitlines():
        text = line.strip()
        if not text or text.startswith(("#", "TITLE", "DOMAIN")):
            continue
        if text.startswith("LUT_3D_SIZE"):
            size = int(text.split()[1])
            continue
        fields = text.split()
        if len(fields) == 3:
            values.extend(float(field) for field in fields)
    # Raw `.cube` order is red-fastest; return axes [r, g, b] for write_3d.
    raw = np.array(values, dtype=np.float32).reshape(size, size, size, 3)
    return np.transpose(raw, (2, 1, 0, 3))


def allocate(linear: np.ndarray) -> np.ndarray:
    return np.clip(
        (np.log2(np.maximum(linear, 1e-10)) - LOG2_MIN) / (LOG2_MAX - LOG2_MIN),
        0.0,
        1.0,
    )


def srgb_encode(linear: np.ndarray) -> np.ndarray:
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(
        linear <= 0.0031308,
        12.92 * linear,
        1.055 * np.power(linear, 1 / 2.4) - 0.055,
    )


def bake_look(config: ocio.Config, blender_name: str, size: int) -> np.ndarray:
    """E-Gamut lg2 allocation -> AgX Log look -> E-Gamut lg2 allocation."""
    to_log = config.getProcessor(
        "Linear FilmLight E-Gamut", "AgX Log"
    ).getDefaultCPUProcessor()
    to_gamut = config.getProcessor(
        "AgX Log", "Linear FilmLight E-Gamut"
    ).getDefaultCPUProcessor()
    transform = ocio.LookTransform()
    transform.setSrc("AgX Log")
    transform.setDst("AgX Log")
    transform.setLooks(blender_name)
    look = config.getProcessor(transform).getDefaultCPUProcessor()

    axis = np.linspace(0.0, 1.0, size)
    grid = np.stack(np.meshgrid(axis, axis, axis, indexing="ij"), axis=-1).reshape(
        -1, 3
    )
    table = np.empty_like(grid)
    for index, encoded in enumerate(grid):
        value = np.array(
            np.exp2(encoded * (LOG2_MAX - LOG2_MIN) + LOG2_MIN), dtype=np.float32
        )
        to_log.applyRGB(value)
        look.applyRGB(value)
        to_gamut.applyRGB(value)
        table[index] = allocate(np.array(value, dtype=np.float64))
    return table.reshape(size, size, size, 3)


def cases_for(processor) -> list[dict]:
    cases = []
    for linear in CASES:
        pixel = np.array(linear, dtype=np.float32)
        processor.applyRGB(pixel)
        cases.append(
            {
                "linear_rec709": [float(value) for value in linear],
                "srgb": [float(value) for value in pixel],
            }
        )
    return cases


def main() -> None:
    DATA.mkdir(parents=True, exist_ok=True)
    scratch = DATA / "luts"
    scratch.mkdir(exist_ok=True)
    fetch(DATA, "config.ocio")
    for name in SHAS:
        if name != "config.ocio":
            fetch(scratch, name)

    config = ocio.Config.CreateFromFile(str(DATA / "config.ocio"))

    write_3d("agx_base_srgb_57.bin", read_cube(scratch / "AgX_Base_sRGB.cube"))
    write_3d("khronos_pbr_neutral_57.bin", read_cube(scratch / "pbrNeutral.cube"))

    for slug, name in LOOKS.items():
        write_3d(
            f"agx_look_{slug}.bin",
            bake_look(config, name, LOOK_SIZES.get(slug, LOOK_SIZE)),
        )

    base = cases_for(
        config.getProcessor(
            "Linear Rec.709", "sRGB", "AgX", ocio.TRANSFORM_DIR_FORWARD
        ).getDefaultCPUProcessor()
    )
    fixture = {
        "reference": (
            "Blender v4.5.0 release/datafiles/colormanagement/config.ocio, "
            "view 'AgX', display 'sRGB', source 'Linear Rec.709'"
        ),
        "config_sha256": SHAS["config.ocio"],
        "lut_sha256": SHAS["AgX_Base_sRGB.cube"],
        "generator": "scripts/generate_blender_agx_reference.py",
        "cases": base,
    }
    (DATA / "ocio_reference_v4_5_0.json").write_text(
        json.dumps(fixture, indent=1) + "\n"
    )

    looks = []
    for slug, name in LOOKS.items():
        view = ocio.DisplayViewTransform()
        view.setSrc("Linear Rec.709")
        view.setDisplay("sRGB")
        view.setView("AgX")
        pipeline = ocio.LegacyViewingPipeline()
        pipeline.setDisplayViewTransform(view)
        pipeline.setLooksOverrideEnabled(True)
        pipeline.setLooksOverride(name)
        cases = cases_for(pipeline.getProcessor(config).getDefaultCPUProcessor())
        looks.append({"look": slug, "blender_name": name, "cases": cases})
    (DATA / "agx_looks.json").write_text(
        json.dumps(
            {
                "reference": (
                    "Blender v4.5.0 OCIO AgX view with look override, "
                    "display sRGB, source Linear Rec.709"
                ),
                "looks": looks,
            },
            indent=1,
        )
        + "\n"
    )

    for view, filename in (("Khronos PBR Neutral", "pbr_neutral.json"),):
        processor = config.getProcessor(
            "Linear Rec.709", "sRGB", view, ocio.TRANSFORM_DIR_FORWARD
        ).getDefaultCPUProcessor()
        processor_cases = cases_for(processor)
        for extra in ([0.01] * 3, [0.9, 0.9, 0.1], [0.1, 0.9, 0.9], [0.9, 0.5, 0.2]):
            pixel = np.array(extra, dtype=np.float32)
            processor.applyRGB(pixel)
            processor_cases.append(
                {
                    "linear_rec709": [float(value) for value in extra],
                    "srgb": [float(value) for value in pixel],
                }
            )
        (DATA / filename).write_text(
            json.dumps(
                {
                    "reference": (
                        f'Blender v4.5.0 OCIO view "{view}", '
                        "display sRGB, source Linear Rec.709"
                    ),
                    "cases": processor_cases,
                },
                indent=1,
            )
            + "\n"
        )

    for temporary in [DATA / "config.ocio", *scratch.iterdir()]:
        temporary.unlink(missing_ok=True)
    scratch.rmdir()
    print(f"wrote fixtures and tables in {DATA}")


if __name__ == "__main__":
    main()
