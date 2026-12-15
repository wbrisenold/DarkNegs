#!/usr/bin/env python3
"""One ONNX pass for a Masks tab selection.

Reads the preview as raw RGB (`--side` square), writes one raw gray byte per
pixel. Kept dependency-light: numpy and onnxruntime only.
"""

import argparse
import sys

import numpy as np
import onnxruntime as ort


def sam(args) -> int:
    import json

    width, height = args.width, args.height
    raw = sys.stdin.buffer.read(width * height * 3)
    if len(raw) != width * height * 3:
        print("short RGB input", file=sys.stderr)
        return 2
    rgb = np.frombuffer(raw, dtype=np.uint8).reshape(height, width, 3).astype(np.float32) / 255.0
    side = 1024
    image = np.zeros((side, side, 3), dtype=np.float32)
    image[:height, :width] = rgb
    mean = np.array([0.485, 0.456, 0.406], dtype=np.float32)
    std = np.array([0.229, 0.224, 0.225], dtype=np.float32)
    tensor = ((image - mean) / std).transpose(2, 0, 1)[None].astype(np.float32)
    encoder = ort.InferenceSession(args.encoder, providers=["CPUExecutionProvider"])
    embedding = encoder.run(None, {"image": tensor})
    payload = json.loads(args.prompts)
    coords, labels = [], []
    box = payload.get("box")
    if box:
        (x0, y0), (x1, y1) = box
        coords.append([min(x0, x1), min(y0, y1)])
        labels.append(2)
        coords.append([max(x0, x1), max(y0, y1)])
        labels.append(3)
    for x, y, label in payload.get("points", []):
        coords.append([x, y])
        labels.append(int(label))
    if not labels:
        print("no prompts", file=sys.stderr)
        return 5
    decoder = ort.InferenceSession(args.decoder, providers=["CPUExecutionProvider"])
    outputs = decoder.run(
        None,
        {
            "image_embed": embedding[0],
            "high_res_0": embedding[1],
            "high_res_1": embedding[2],
            "point_coords": np.array([coords], dtype=np.float32),
            "point_labels": np.array([labels], dtype=np.int64),
        },
    )
    logits, iou = outputs[0], outputs[1]
    candidates = logits.shape[1]
    best = None
    for candidate in range(min(candidates, iou.shape[1])):
        plane = logits[0, candidate]
        if (plane > 0).any() and (best is None or iou[0, candidate] > best[0]):
            best = (float(iou[0, candidate]), candidate)
    if best is None:
        print("no object found", file=sys.stderr)
        return 6
    mask = (logits[0, best[1]] > 0).astype(np.uint8) * 255
    out_h, out_w = mask.shape
    content_w = max(1, int(np.ceil(width / side * out_w)))
    content_h = max(1, int(np.ceil(height / side * out_h)))
    mask = mask[:content_h, :content_w]
    target_w, target_h = args.out_width, args.out_height
    ys = (np.arange(target_h) * mask.shape[0] / target_h).astype(np.int32)
    xs = (np.arange(target_w) * mask.shape[1] / target_w).astype(np.int32)
    mask = mask[ys][:, xs]
    sys.stdout.buffer.write(mask.astype(np.uint8).tobytes())
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model")
    parser.add_argument("--kind", choices=("segmentation", "depth", "sam"), required=True)
    parser.add_argument("--side", type=int, default=512)
    parser.add_argument("--encoder")
    parser.add_argument("--decoder")
    parser.add_argument("--width", type=int, default=1024)
    parser.add_argument("--height", type=int, default=1024)
    parser.add_argument("--out-width", type=int, default=1024)
    parser.add_argument("--out-height", type=int, default=1024)
    parser.add_argument("--prompts", default="{}")
    args = parser.parse_args()

    if args.kind == "sam":
        return sam(args)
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
