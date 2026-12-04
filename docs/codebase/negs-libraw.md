# negs-libraw

Vendored LibRaw behind a small FFI shim, for sensor data `rawler` cannot decode:
unpacks the CFA mosaic and the metadata a develop needs. LibRaw's own processing
— demosaic, colour, output — is not used, so no LibRaw pixel result enters a
Negs render.

- **Rate limiter of a dependency:** the library source is in `vendor/libraw`;
  `src/shim.cpp` is the C++ entry point and `src/lib.rs` the Rust binding.
- **Used by** `spektrafilm-io` behind the optional `libraw` feature, so it is not
  in a default build.

`make docs-gate` requires this page in the same branch as any
`crates/negs-libraw/**/*.rs` change.
