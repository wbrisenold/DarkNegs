# Export audit

Ticket governance: [`../GOVERNANCE.md`](../GOVERNANCE.md). Correctness wins over compatibility; legacy code and state may be removed or reset.

Source audit: export dialog, batch engine, `spektrafilm-io`, RAW decoder, and premium export workflows. Research cross-check includes [Awesome Neural ISP](https://github.com/RoryLi98/Awesome-Neural-ISP), Lightroom Classic, Capture One, and darktable.

One finding per ticket. Parent audit: #81. Tickets require focused regression checks plus real RAW/export evidence where stated.

## Tickets

1. [#199 / 01 — preserve precision in Reference RAW decode](01-reference-raw-precision.md)
2. [#200 / 02 — prove Fast and Reference output parity](02-fast-reference-parity.md)
3. [#201 / 03 — close output-format capability drift](03-output-format-capability.md)
4. [#202 / 04 — expose export metadata policy](04-export-metadata-policy.md)
5. [#203 / 05 — add output sharpening](05-output-sharpening.md)
6. [#204 / 06 — add reusable export recipes](06-export-recipes.md)
7. [#205 / 07 — show exact export contract in dialog](07-export-contract-summary.md)
8. [#206 / 08 — verify crash-safe and concurrent export behavior](08-export-integrity.md)
9. [#207 / 09 — establish camera RAW quality matrix](09-raw-quality-matrix.md)
10. [#208 / 10 — evaluate ISP stage quality and research options](10-isp-quality-roadmap.md)
11. [#209 / 11 — add lens and chromatic-aberration correction path](11-lens-correction.md)
12. [#210 / 12 — add HDR export and gain-map support](12-hdr-export.md)
13. [#211 / 13 — add export watermark controls](13-export-watermark.md)

Related existing issue: [#197 — preview-to-export rendering parity](https://github.com/wbrisenold/DarkNegs/issues/197). #200 covers Fast/Reference parity; #197 covers preview/export parity.

