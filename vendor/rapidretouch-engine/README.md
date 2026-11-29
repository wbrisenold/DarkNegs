# RapidRetouch engine source used by Negs

This directory contains the image processing engine from [RapidRetouch](https://github.com/crispin81/RapidRetouch), commit `d6f9a848fa5ba5628239b568777c5be3e7851a8e`, under its upstream AGPL-3.0-only license. The upstream license and README are retained as `LICENSE.upstream` and `README.upstream.md`; source files are otherwise unmodified.

`pyproject.toml` and `uv.lock` are Negs' isolated Intel macOS x86_64/Python 3.12 dependency profile. They pin the last official Intel macOS PyTorch wheel (`torch 2.2.2` / `torchvision 0.17.2`) and versions that passed the upstream engine's model-free test suite on the development Intel host. `pyproject.upstream.toml` and `uv.upstream.lock` preserve upstream dependency metadata for comparison. The worker and its model weights are not part of the base app bundle.

## Current limits

- The dependency profile was resolver-checked for `x86_64-apple-darwin`; this alone is not a runtime-install or model-inference guarantee.
- The upstream engine's 52 passing tests cover its model-free behavior. Real portrait inference, Negs preview/export integration, performance, and distribution obligations remain to be validated.
- Do not distribute a combined Negs application until maintainers complete the AGPL/GPL compatibility and source-offer review. Keeping upstream notices here does not by itself resolve that review.

Negs-specific integration code must remain separate from this upstream source where possible and must not remove or rewrite upstream notices.
