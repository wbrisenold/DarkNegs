# Referent viewing LUT

`Referent_LogC3_to_Rec709.cube` is Cullen Kelly Color's free Referent viewing
LUT (ARRI LogC3 / AWG3 to Rec.709): the original 33³ cube, unchanged.

- Source: <https://cullenkellycolor.com/toolkit/referent>
- SHA-256: `a20ca07a6d19e64957f713fa643b9d1c170bbf5ca05fca5eab1c4db94d35d549`
- Embedded in `spektrafilm-core` (`referent.rs`), so the AgX · Referent Hue
  look runs without an install.
- An installed copy wins: `NEGS_REFERENT_LUT`, then `Resources/LUTs` beside the
  engine, then Resolve's Referent folder on macOS.
- Attribution: `THIRD_PARTY_NOTICES.md`. Not affiliated with or endorsed by
  Cullen Kelly Color.
