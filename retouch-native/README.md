# Native Retouch sidecar

A separate AGPL-3.0-only program that speaks the RapidRetouch JSON-lines
protocol. It is the start of a 1:1 native port. The Python engine stays the
default until the native pipeline is complete.

## Status

`open` and `render` work for JPEG and TIFF files. `render` handles the
default look only; any active retouch setting returns a not-implemented
error. `histogram` and `faces` stay null for now. These methods also reply:

- `ping`
- `models`
- `accept_licence` (writes the acceptance file)
- `forget` (returns the path; no session store yet)
- `presets`, `save_preset`, `delete_preset` (reads and writes preset JSON)

The other 16 method names are recognized and return
`native retouch method '<name>' is not implemented yet`. The 25 names match
the Python engine's `METHODS` list.

`prepare` exits with a clear error: native model downloads are not built yet.

## Build and test

```sh
cargo build --release --manifest-path retouch-native/Cargo.toml
cargo test --manifest-path retouch-native/Cargo.toml
```

The integration tests start the binary, send requests over stdin, and compare
the replies with `tests/golden/protocol.json`.

## Golden harness

The same requests can run against the Python engine or this sidecar. Ping
device fields are normalized because GPU and CPU differ.

```sh
# Record from the Python engine.
python3 scripts/retouch_golden.py \
  --engine ".work/RapidRetouch/engine/.venv/bin/rapidretouch-engine" \
  --record retouch-native/tests/golden/protocol.json

# Check the native sidecar against the fixture.
python3 scripts/retouch_golden.py \
  --engine "retouch-native/target/release/negs-retouch-native" \
  --check retouch-native/tests/golden/protocol.json
```

The `models` table is copied from the four YAML manifests for now. Re-record
the fixture after a manifest change; the check fails on drift.

ICC profiles convert to sRGB with LittleCMS, as the Python engine does. CMYK
JPEG previews also match; CMYK TIFF returns a clear not-supported error.

Dependencies: `image` (MIT/Apache-2.0), `mozjpeg` (IJG/BSD-style), `lcms2`
(MIT), `base64` and `serde_json` (MIT/Apache-2.0). Build needs a C compiler
and CMake for mozjpeg; lcms2 falls back to its bundled C source.

Preview mode opens the file with `open`, renders the default look, and
compares the decoded JPEGs. Source images at or below 2048 px on the long edge
must match exactly. Larger photographic images resize to 2048 px and use one
tolerance: maximum channel delta 3.

```sh
# Record a Python preview.
python3 scripts/retouch_golden.py \
  --engine ".work/RapidRetouch/engine/.venv/bin/rapidretouch-engine" \
  --preview "app/assets/samples/Window Portrait.jpg" \
  --record-preview /tmp/retouch-preview-python

# Check the native preview.
python3 scripts/retouch_golden.py \
  --engine "retouch-native/target/release/negs-retouch-native" \
  --preview "app/assets/samples/Window Portrait.jpg" \
  --check-preview /tmp/retouch-preview-python
```

## Use with Negs

The sidecar is not wired into Negs yet. The app still starts the Python
engine. When the retouch tools land, add a backend selector and keep Python
as the fallback.

## Licence

AGPL-3.0-only. See `LICENSE`. The sidecar is a separate program; Negs does
not link it.
