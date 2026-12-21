# Evaluate ISP stage quality and research options

## Evidence

The [Awesome Neural ISP](https://github.com/RoryLi98/Awesome-Neural-ISP) primer separates black level, denoising, white balance, demosaic, color correction, tone, and output. It also catalogs learned denoising, demosaic, low-light, HDR, WB, color, and controllable ISP methods. Current decoder path is concentrated in `flashraw_decoder.rs:54-101`.

## Why it matters

Current export has no measured stage-by-stage comparison and no documented decision on classical versus learned ISP. Neural methods must not be added blindly; camera conditioning, training data, deployment cost, and artifact tolerance require evidence.

## Smallest change

Write stage benchmark and decision record. Compare current classical path against selected reproducible methods for denoising, demosaic, WB, color/tone, HDR, and low-light. Do not ship learned models without license, weight provenance, determinism, and quality gates.

## Acceptance check

Benchmark report contains per-stage metrics and visual review fixtures; ADR records ship/no-ship decision for each candidate.

## Behaviour change

- [ ] Mechanical only (no behaviour change)

## Priority

performance

