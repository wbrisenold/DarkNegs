#!/usr/bin/env python3
"""Remove stray hairs from a retouch preview (beta).

Runs inside the RapidRetouch engine's venv. The engine's flyaways tool finds
thin strands over a smooth background near the head; LaMa repaints them. The
app runs this once after the engine's render, only when the hair slider is up.
"""

import argparse

import cv2
import numpy as np
from rapidretouch_engine.server import Engine
from rapidretouch_engine.tools import flyaways, inpaint


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--amount", type=float, default=0.5)
    args = parser.parse_args()

    engine = Engine(lambda message: None)
    engine.open(args.input)
    engine._ensure_mask()
    faces = engine._ensure_faces()
    rgb = engine._edited_preview()
    model = engine._inpaint_model()
    amount = float(np.clip(args.amount, 0.0, 1.0))
    out = flyaways.remove(
        rgb,
        engine.alpha_preview,
        faces,
        amount,
        lambda image, hole: inpaint.fill(image, hole, model, lambda message: None),
    )
    bgr = cv2.cvtColor(
        (np.clip(out, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8), cv2.COLOR_RGB2BGR
    )
    if not cv2.imwrite(args.output, bgr, [cv2.IMWRITE_JPEG_QUALITY, 92]):
        raise SystemExit(f"could not write {args.output}")


if __name__ == "__main__":
    main()
