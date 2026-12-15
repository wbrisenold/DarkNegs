#!/usr/bin/env bash
set -euo pipefail
root="${NEGS_ONNX_MODELS:-${XDG_DATA_HOME:-$HOME/.local/share}/negs/models}"
manifest="${1:-app/assets/mask-models.toml}"
mkdir -p "$root/sam2.1-hiera-tiny" "$root/ben3"
# Download SAM 2.1 Hiera-tiny ONNX files; verify pinned hashes.
fetch() { url="$1"; out="$2"; hash="$3"; curl --fail --location --retry 2 --output "$out.tmp" "$url"; printf '%s  %s
' "$hash" "$out.tmp" | sha256sum --check --status; mv "$out.tmp" "$out"; }
fetch "https://huggingface.co/cstr/sam2.1-hiera-tiny-ONNX/resolve/12bdf0f712731bd0b52ccbff807683ce49b726b9/encoder.onnx" "$root/sam2.1-hiera-tiny/encoder.onnx" "4fda6e68561e27808cedffa8689749a622bba5f11ba66f4ca4e3a8a9f6360db5"
fetch "https://huggingface.co/cstr/sam2.1-hiera-tiny-ONNX/resolve/12bdf0f712731bd0b52ccbff807683ce49b726b9/decoder.onnx" "$root/sam2.1-hiera-tiny/decoder.onnx" "0ae944e08e55814c19afa4d143ef07b1a3dbad2decd77c15ec3ab220b9f57247"
fetch "https://huggingface.co/PramaLLC/BEN3/resolve/65375e59851e9ce58ca5033bfa44f4ff75aa00d5/ben3.onnx" "$root/ben3/ben3.onnx" "a8aee342cb7742e95cf1a3251201608e0978701c6ddc39598ca1b6fce7ccd4f3"
printf '%s\n' "SAM 2.1 Hiera-tiny and BEN3/DINOv3 downloaded and verified."
