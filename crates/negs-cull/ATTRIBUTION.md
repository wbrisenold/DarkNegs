# Attribution

`crates/negs-cull` is a translation of [OpenPhotoCull](https://github.com/zwoodard/OpenPhotoCull),
pinned at commit `8824c83b8b2dce461e1d33f0ac77e0d7168d5053`.

The port keeps OpenPhotoCull's constants, formulas, verdict strings and
grouping rules. Changes are structural only: inputs arrive as decoded pixels
and boxes instead of Tauri command arguments, platform Vision calls live in
the macOS app, and records derive `serde` for the native helper's JSON.

See `UPSTREAM.md` for the file map and the differences that come from
DarkNeg's decoder and catalog.

## Licence

MIT License

Copyright (c) 2026 Zane

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
