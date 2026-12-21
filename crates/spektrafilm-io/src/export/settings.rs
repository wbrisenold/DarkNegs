//! Export settings shared by the apps and the CLI.
//!
//! The model follows the one the reference export panel uses: a format and its
//! quality, a colour space, the destination and naming rules, image sizing
//! (border, aspect pad, resize), metadata policy, and an optional watermark.
//!
//! Every field has a default, so partial JSON from an older client still
//! loads, and the names are stable: the apps write this struct as JSON.

use serde::{Deserialize, Serialize};

/// A file format an export can be written as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    #[default]
    Jpeg,
    Png,
    Tiff,
    WebP,
    Jxl,
    Avif,
    /// A 3D LUT of the look, not an image.
    Cube,
}

impl OutputFormat {
    /// The extension written, which is also what the panel lists.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Tiff => "tiff",
            Self::WebP => "webp",
            Self::Jxl => "jxl",
            Self::Avif => "avif",
            Self::Cube => "cube",
        }
    }

    /// Every extension this format is written or recognised as.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Jpeg => &["jpg", "jpeg"],
            Self::Png => &["png"],
            Self::Tiff => &["tiff", "tif"],
            Self::WebP => &["webp"],
            Self::Jxl => &["jxl"],
            Self::Avif => &["avif"],
            Self::Cube => &["cube"],
        }
    }

    /// The format for `path`'s extension, if it is one we write.
    pub fn from_path(path: &std::path::Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        [
            Self::Jpeg,
            Self::Png,
            Self::Tiff,
            Self::WebP,
            Self::Jxl,
            Self::Avif,
            Self::Cube,
        ]
        .into_iter()
        .find(|format| format.extensions().contains(&extension.as_str()))
    }

    /// Whether a quality of 1–100 applies.
    pub fn has_quality(self) -> bool {
        matches!(self, Self::Jpeg | Self::WebP | Self::Jxl)
    }

    /// Whether the colour-space choice applies. AVIF and CUBE are fixed.
    pub fn has_colour_space(self) -> bool {
        !matches!(self, Self::Avif | Self::Cube)
    }

    /// Whether an HDR output is offered, and how it is carried.
    pub fn hdr_output(self, hdr: bool) -> Option<HdrOutput> {
        if !hdr {
            return None;
        }
        match self {
            Self::Jpeg => Some(HdrOutput::GainMap),
            Self::Jxl => Some(HdrOutput::Pq),
            _ => None,
        }
    }

    /// The colour space the file is actually in, after HDR overrides.
    pub fn colour_space_for(self, settings: &ExportSettings) -> OutputColourSpace {
        if self.hdr_output(settings.hdr) == Some(HdrOutput::Pq) {
            return OutputColourSpace::Rec2020;
        }
        if self.has_colour_space() {
            settings.colour_space
        } else {
            OutputColourSpace::Srgb
        }
    }
}

/// How an HDR image is carried in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HdrOutput {
    /// A PQ-encoded float JPEG XL file in Rec. 2020.
    Pq,
    /// An SDR JPEG plus a gain map for HDR screens.
    GainMap,
}

/// The colour spaces the export offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputColourSpace {
    #[default]
    Srgb,
    DisplayP3,
    AdobeRgb,
    ProPhotoRgb,
    Rec2020,
}

impl OutputColourSpace {
    /// The name `spektrafilm-io`'s colour handling knows it by.
    pub fn name(self) -> &'static str {
        match self {
            Self::Srgb => "sRGB",
            Self::DisplayP3 => "Display P3",
            Self::AdobeRgb => "Adobe RGB (1998)",
            Self::ProPhotoRgb => "ProPhoto RGB",
            Self::Rec2020 => "Rec. 2020",
        }
    }

    pub const ALL: [Self; 5] = [
        Self::Srgb,
        Self::DisplayP3,
        Self::AdobeRgb,
        Self::ProPhotoRgb,
        Self::Rec2020,
    ];
}

/// Bits per channel for TIFF.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TiffBitDepth {
    Eight,
    #[default]
    Sixteen,
}

impl TiffBitDepth {
    pub fn bits(self) -> u8 {
        match self {
            Self::Eight => 8,
            Self::Sixteen => 16,
        }
    }
}

/// What an edge is measured against when a border's thickness is a percentage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderBasis {
    #[default]
    LongEdge,
    ShortEdge,
    /// Each side is a percentage of the edge it runs along.
    EachEdge,
}

/// A border drawn around the photograph, before any aspect pad.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct BorderOptions {
    pub basis: BorderBasis,
    pub horizontal_percent: f32,
    pub vertical_percent: f32,
    /// An sRGB hex colour, converted into the output space.
    pub color: String,
}

impl Default for BorderOptions {
    fn default() -> Self {
        Self {
            basis: BorderBasis::LongEdge,
            horizontal_percent: 2.0,
            vertical_percent: 2.0,
            color: "#ffffff".into(),
        }
    }
}

/// Padding to a target aspect ratio.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct PadOptions {
    pub ratio_width: f32,
    pub ratio_height: f32,
    pub color: String,
}

impl Default for PadOptions {
    fn default() -> Self {
        Self {
            ratio_width: 1.0,
            ratio_height: 1.0,
            color: "#ffffff".into(),
        }
    }
}

/// A fixed-aspect posting canvas: the photograph fitted whole inside a margin.
///
/// This is the social canvas of the reference app: the aspects are the
/// platforms' own, the margin is a presentation choice, the white is display
/// white rather than a paper base, and the photograph is never cropped.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialCanvas {
    /// 1 : 1, "Square Post".
    Square,
    /// 4 : 5, "Portrait Post".
    Portrait,
    /// 9 : 16, "Story".
    Story,
}

impl SocialCanvas {
    pub const ALL: [Self; 3] = [Self::Square, Self::Portrait, Self::Story];

    pub fn title(self) -> &'static str {
        match self {
            Self::Square => "Square Post",
            Self::Portrait => "Portrait Post",
            Self::Story => "Story",
        }
    }

    /// The canvas aspect as `(width, height)`.
    pub fn aspect(self) -> (f64, f64) {
        match self {
            Self::Square => (1.0, 1.0),
            Self::Portrait => (4.0, 5.0),
            Self::Story => (9.0, 16.0),
        }
    }

    /// The margin on every side, as a fraction of the canvas's short side.
    pub fn margin(self) -> f64 {
        0.05
    }
}

/// Which edge a resize fixes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResizeMode {
    #[default]
    LongEdge,
    ShortEdge,
    Width,
    Height,
}

/// Resizing the finished canvas.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct ResizeOptions {
    pub mode: ResizeMode,
    pub value: u32,
    /// Leave an image that is already smaller untouched.
    pub dont_enlarge: bool,
}

impl Default for ResizeOptions {
    fn default() -> Self {
        Self {
            mode: ResizeMode::LongEdge,
            value: 2048,
            dont_enlarge: true,
        }
    }
}

/// What to do when the destination file already exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictAction {
    /// `stem_1.ext`, `stem_2.ext`, …: the first free name.
    #[default]
    CreateUnique,
    Overwrite,
    /// Overwrite unless the recorded fingerprint says the file is current.
    OverwriteIfChanged,
    Skip,
}

/// Where the text of a text watermark or the image of an image watermark sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatermarkAnchor {
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}

/// Horizontal and vertical alignment of an anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatermarkAlign {
    Start,
    Center,
    End,
}

impl WatermarkAnchor {
    pub fn alignment(self) -> (WatermarkAlign, WatermarkAlign) {
        use WatermarkAlign::{Center, End, Start};
        match self {
            Self::TopLeft => (Start, Start),
            Self::TopCenter => (Center, Start),
            Self::TopRight => (End, Start),
            Self::CenterLeft => (Start, Center),
            Self::Center => (Center, Center),
            Self::CenterRight => (End, Center),
            Self::BottomLeft => (Start, End),
            Self::BottomCenter => (Center, End),
            Self::BottomRight => (End, End),
        }
    }
}

/// A text watermark.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TextWatermark {
    pub text: String,
    /// A font family name; `None` is the app's default face.
    pub font: Option<String>,
    pub weight: u16,
    pub color: String,
}

impl Default for TextWatermark {
    fn default() -> Self {
        Self {
            text: String::new(),
            font: None,
            weight: 400,
            color: "#ffffff".into(),
        }
    }
}

/// What the watermark draws.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WatermarkSource {
    Image { path: String },
    Text(TextWatermark),
}

/// A watermark's content and placement.
///
/// `scale`, the offsets and the margin are percentages of the finished
/// canvas's **short side**; `opacity` is a percentage of full alpha.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WatermarkSettings {
    pub source: WatermarkSource,
    pub anchor: WatermarkAnchor,
    pub scale: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub opacity: f32,
}

impl Default for WatermarkSettings {
    fn default() -> Self {
        Self {
            source: WatermarkSource::Text(TextWatermark::default()),
            anchor: WatermarkAnchor::BottomRight,
            scale: 10.0,
            offset_x: 5.0,
            offset_y: 5.0,
            opacity: 75.0,
        }
    }
}

/// What a file carries of its source's camera records.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetadataPolicy {
    /// Everything, including the position.
    Preserve,
    /// Everything but the position.
    #[default]
    NoLocation,
    Strip,
}

impl MetadataPolicy {
    pub fn keeps_metadata(self) -> bool {
        self != Self::Strip
    }

    pub fn keeps_location(self) -> bool {
        self == Self::Preserve
    }
}

/// Everything one export uses.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct ExportSettings {
    pub format: OutputFormat,
    /// 1–100; applies to JPEG, WebP and JPEG XL.
    pub quality: u8,
    pub tiff_bit_depth: TiffBitDepth,
    pub colour_space: OutputColourSpace,
    pub hdr: bool,
    /// Extra highlight range above reference white, in stops.
    pub hdr_headroom: f32,
    /// JPEG/PNG/TIFF resolution metadata; `None` writes none.
    pub dpi: Option<u16>,
    /// The file-name template, `{original_filename}_edited` when `None`.
    pub filename_template: Option<String>,
    pub resize: Option<ResizeOptions>,
    pub border: Option<BorderOptions>,
    pub pad: Option<PadOptions>,
    /// A fixed-aspect posting canvas; when set, `border` and `pad` are ignored.
    pub social_canvas: Option<SocialCanvas>,
    pub metadata: MetadataPolicy,
    /// Set the file's timestamps from the EXIF capture date.
    pub preserve_timestamps: bool,
    /// Recreate each source's folder path under the destination.
    pub preserve_folders: bool,
    /// Also write the unedited original beside the export.
    pub export_original: bool,
    /// Also write each mask as its own file.
    pub export_masks: bool,
    pub watermark: Option<WatermarkSettings>,
    pub on_conflict: ConflictAction,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            format: OutputFormat::Jpeg,
            quality: 90,
            tiff_bit_depth: TiffBitDepth::Sixteen,
            colour_space: OutputColourSpace::Srgb,
            hdr: false,
            hdr_headroom: 2.0,
            dpi: Some(96),
            filename_template: None,
            resize: None,
            border: None,
            pad: None,
            social_canvas: None,
            metadata: MetadataPolicy::NoLocation,
            preserve_timestamps: false,
            preserve_folders: false,
            export_original: false,
            export_masks: false,
            watermark: None,
            on_conflict: ConflictAction::CreateUnique,
        }
    }
}

impl ExportSettings {
    /// `quality` clamped to the range the encoders accept.
    pub fn quality(&self) -> u8 {
        self.quality.clamp(1, 100)
    }

    /// Whether the finished file should be an HDR one, and how.
    pub fn hdr_output(&self) -> Option<HdrOutput> {
        self.format.hdr_output(self.hdr)
    }

    /// The colour space the pixels must be in.
    pub fn output_colour_space(&self) -> OutputColourSpace {
        self.format.colour_space_for(self)
    }

    /// Bits per channel the encoder is given.
    pub fn bit_depth(&self) -> u8 {
        match self.format {
            OutputFormat::Tiff => self.tiff_bit_depth.bits(),
            _ => 8,
        }
    }

    /// The social canvas a preset would use, if the aspect is a posting one.
    pub fn canvas_for_social(&self) -> Option<SocialCanvas> {
        self.social_canvas
    }
}

/// A saved set of export settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ExportPreset {
    pub id: String,
    pub name: String,
    pub settings: ExportSettings,
}

impl ExportPreset {
    pub fn new(id: impl Into<String>, name: impl Into<String>, settings: ExportSettings) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            settings,
        }
    }

    /// The posting canvases, at the long edge the platforms take.
    ///
    /// Square Post is 1080 × 1080, Portrait Post 1080 × 1350 and Story
    /// 1080 × 1920, each a JPEG at quality 90 in sRGB with a 5% white margin,
    /// which is the reference app's social canvas at its posting size.
    pub fn social_canvases() -> Vec<Self> {
        [
            (SocialCanvas::Square, 1080u32),
            (SocialCanvas::Portrait, 1350),
            (SocialCanvas::Story, 1920),
        ]
        .into_iter()
        .map(|(canvas, long_edge)| {
            let settings = ExportSettings {
                format: OutputFormat::Jpeg,
                quality: 90,
                colour_space: OutputColourSpace::Srgb,
                social_canvas: Some(canvas),
                resize: Some(ResizeOptions {
                    mode: ResizeMode::LongEdge,
                    value: long_edge,
                    dont_enlarge: false,
                }),
                metadata: MetadataPolicy::NoLocation,
                ..ExportSettings::default()
            };
            Self::new(
                format!("social_{}", canvas.title().to_lowercase().replace(' ', "_")),
                canvas.title(),
                settings,
            )
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_reference_panel() {
        let settings = ExportSettings::default();
        assert_eq!(settings.format, OutputFormat::Jpeg);
        assert_eq!(settings.quality, 90);
        assert_eq!(settings.tiff_bit_depth, TiffBitDepth::Sixteen);
        assert_eq!(settings.colour_space, OutputColourSpace::Srgb);
        assert_eq!(settings.dpi, Some(96));
        assert_eq!(settings.metadata, MetadataPolicy::NoLocation);
        assert!(settings.resize.is_none() && settings.border.is_none() && settings.pad.is_none());
        assert_eq!(settings.on_conflict, ConflictAction::CreateUnique);
        assert!(!settings.hdr);
        assert_eq!(settings.hdr_headroom, 2.0);
    }

    #[test]
    fn hdr_changes_the_carrier_and_the_colour_space() {
        let mut settings = ExportSettings {
            format: OutputFormat::Jpeg,
            hdr: true,
            colour_space: OutputColourSpace::AdobeRgb,
            ..ExportSettings::default()
        };
        assert_eq!(settings.hdr_output(), Some(HdrOutput::GainMap));
        assert_eq!(settings.output_colour_space(), OutputColourSpace::AdobeRgb);

        settings.format = OutputFormat::Jxl;
        assert_eq!(settings.hdr_output(), Some(HdrOutput::Pq));
        assert_eq!(settings.output_colour_space(), OutputColourSpace::Rec2020);

        settings.format = OutputFormat::Png;
        assert_eq!(settings.hdr_output(), None);
    }

    #[test]
    fn partial_json_loads_with_defaults() {
        let settings: ExportSettings = serde_json::from_str(r#"{"quality": 77}"#).unwrap();
        assert_eq!(settings.quality, 77);
        assert_eq!(settings.format, OutputFormat::Jpeg);
        assert_eq!(settings.on_conflict, ConflictAction::CreateUnique);
    }

    #[test]
    fn social_presets_are_the_posting_sizes() {
        let presets = ExportPreset::social_canvases();
        assert_eq!(presets.len(), 3);
        assert_eq!(presets[0].name, "Square Post");
        assert_eq!(presets[0].settings.resize.unwrap().value, 1080);
        assert_eq!(
            presets[1].settings.social_canvas,
            Some(SocialCanvas::Portrait)
        );
        assert_eq!(presets[1].settings.resize.unwrap().value, 1350);
        assert_eq!(presets[2].settings.resize.unwrap().value, 1920);
        assert_eq!(presets[2].settings.format, OutputFormat::Jpeg);
    }

    #[test]
    fn formats_round_trip_their_extensions() {
        for format in [
            OutputFormat::Jpeg,
            OutputFormat::Png,
            OutputFormat::Tiff,
            OutputFormat::WebP,
            OutputFormat::Jxl,
            OutputFormat::Avif,
            OutputFormat::Cube,
        ] {
            let path = std::path::PathBuf::from(format!("photo.{}", format.extension()));
            assert_eq!(OutputFormat::from_path(&path), Some(format));
        }
        assert_eq!(
            OutputFormat::from_path(std::path::Path::new("photo.jfif")),
            None
        );
    }
}
