#!/usr/bin/env python3
"""One ONNX pass for a Masks tab selection.

Reads the preview as raw RGB (`--side` square), writes one raw gray byte per
pixel. Kept dependency-light: numpy and onnxruntime only.
"""

import argparse
import sys

import numpy as np
import onnxruntime as ort


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", required=True)
    parser.add_argument("--kind", choices=("segmentation", "depth"), required=True)
    parser.add_argument("--side", type=int, default=512)
    args = parser.parse_args()

    side = args.side
    raw = sys.stdin.buffer.read(side * side * 3)
    if len(raw) != side * side * 3:
        print("short RGB input", file=sys.stderr)
        return 2
    rgb = np.frombuffer(raw, dtype=np.uint8).reshape(side, side, 3).astype(np.float32)

    session = ort.InferenceSession(args.model, providers=["CPUExecutionProvider"])
    inputs = session.get_inputs()
    if not inputs:
        print("model has no input", file=sys.stderr)
        return 3
    spec = inputs[0]
    shape = list(spec.shape)
    height = shape[2] if isinstance(shape[2], int) else side
    width = shape[3] if isinstance(shape[3], int) else side

    image = rgb
    if (height, width) != (side, side):
        # Nearest is enough for a preview mask and keeps numpy the only dep.
        ys = (np.arange(height) * side / height).astype(np.int32)
        xs = (np.arange(width) * side / width).astype(np.int32)
        image = rgb[ys][:, xs]

    if args.kind == "segmentation":
        tensor = image / 255.0
        mean = np.array([0.485, 0.456, 0.406], dtype=np.float32)
        std = np.array([0.229, 0.224, 0.225], dtype=np.float32)
        tensor = (tensor - mean) / std
    else:
        mean = np.array([0.485, 0.456, 0.406], dtype=np.float32)
        std = np.array([0.229, 0.224, 0.225], dtype=np.float32)
        tensor = (image / 255.0 - mean) / std

    tensor = np.transpose(tensor, (2, 0, 1))[None].astype(np.float32)
    name = spec.name
    output = session.run(None, {name: tensor})[0]
    mask = np.squeeze(output)
    if mask.ndim == 3:
        mask = mask[0]
    if mask.ndim != 2:
        print(f"unexpected output shape {output.shape}", file=sys.stderr)
        return 4

    lo = float(mask.min())
    hi = float(mask.max())
    if hi - lo > 1e-6:
        mask = (mask - lo) / (hi - lo)
    else:
        mask = np.zeros_like(mask)
    mask = (mask * 255.0).round().clip(0, 255).astype(np.uint8)

    if mask.shape != (side, side):
        ys = (np.arange(side) * mask.shape[0] / side).astype(np.int32)
        xs = (np.arange(side) * mask.shape[1] / side).astype(np.int32)
        mask = mask[ys][:, xs]

    sys.stdout.buffer.write(mask.tobytes())
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except ModuleNotFoundError as error:
        print(f"missing python module: {error.name}", file=sys.stderr)
        raise SystemExit(3) from None
