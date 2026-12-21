//! U2 math port from `BHS_Pro_U2_Scope_Views.dctl`.

use super::Overlay;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// U2 diagnostic input encoding.
pub enum WorkingSpace {
    /// Rec.709 primaries with Gamma 2.4 transfer.
    #[default]
    Rec709,
    /// DaVinci Wide Gamut primaries with Intermediate transfer.
    DavinciWideGamut,
    /// ACES AP1 primaries with ACEScct transfer.
    AcesCct,
}

impl WorkingSpace {
    /// Stable settings key.
    pub fn key(self) -> &'static str {
        match self {
            Self::Rec709 => "rec709",
            Self::DavinciWideGamut => "davinciWideGamut",
            Self::AcesCct => "acesCct",
        }
    }

    /// Parses settings key; unknown values use Rec.709.
    pub fn from_key(value: &str) -> Self {
        match value {
            "davinciWideGamut" => Self::DavinciWideGamut,
            "acesCct" => Self::AcesCct,
            _ => Self::Rec709,
        }
    }
}

const REC709_TO_DWG: [[f64; 3]; 3] = [
    [0.562_767_46, 0.323_516_59, 0.113_715_96],
    [0.077_754_64, 0.749_577_35, 0.172_668_02],
    [0.064_669_20, 0.191_998_69, 0.743_332_11],
];
const DWG_TO_REC709: [[f64; 3]; 3] = [
    [1.898_614_90, -0.792_176_18, -0.106_438_72],
    [-0.168_948_79, 1.488_975_75, -0.320_026_97],
    [-0.121_539_16, -0.315_675_85, 1.437_215_01],
];
const REC709_TO_AP1: [[f64; 3]; 3] = [
    [0.613_097_40, 0.339_523_15, 0.047_379_45],
    [0.070_193_72, 0.916_353_88, 0.013_452_40],
    [0.020_615_59, 0.109_569_77, 0.869_814_63],
];
const AP1_TO_REC709: [[f64; 3]; 3] = [
    [1.705_050_99, -0.621_792_12, -0.083_258_87],
    [-0.130_256_42, 1.140_804_74, -0.010_548_32],
    [-0.024_003_36, -0.128_968_98, 1.152_972_33],
];
const REC2020_TO_709: [[f64; 3]; 3] = [
    [1.660_491, -0.587_641, -0.072_850],
    [-0.124_550, 1.132_900, -0.008_349],
    [-0.018_151, -0.100_579, 1.118_730],
];
const REC709_TO_2020: [[f64; 3]; 3] = [
    [0.627_404, 0.329_283, 0.043_313],
    [0.069_097, 0.919_540, 0.011_362],
    [0.016_391, 0.088_013, 0.895_595],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GamutWarning {
    Outside,
    Edge,
    Clear,
}

pub(super) fn diagnose_mode(
    mode: Overlay,
    pixel: [u8; 3],
    wide: bool,
    ws: WorkingSpace,
    skin_hue: f64,
) -> [u8; 3] {
    let mut rec709 = pixel.map(|v| srgb_decode(v as f64 / 255.0));
    if wide {
        rec709 = mul(REC2020_TO_709, rec709);
    }
    let input = working_encode(rec709, ws);
    let nat = bhs_in(input, ws);
    let src = nat.map(|v| v.max(0.0));
    let lum = luma(src);
    let chroma = chroma(src);
    let hue = hue(src);
    let gray = [lum; 3];
    let output = match mode_view_for(mode, ws, skin_hue, input, nat, src, lum, chroma, hue, gray) {
        Some(v) => v,
        None => return pixel,
    };
    let display = working_decode(output, ws);
    let display = if wide {
        mul(REC709_TO_2020, display)
    } else {
        display
    };
    display.map(|v| byte(srgb_encode(v)))
}

fn mode_view_for(
    mode: Overlay,
    ws: WorkingSpace,
    skin_hue: f64,
    input: [f64; 3],
    nat: [f64; 3],
    src: [f64; 3],
    lum: f64,
    ch: f64,
    h: f64,
    gray: [f64; 3],
) -> Option<[f64; 3]> {
    let heat = |v| show(heatmap(v), ws);
    Some(match mode {
        Overlay::U2Luminance => bhs_out(gray, gray, ws),
        Overlay::U2Saturation => heat(ch / 0.6),
        Overlay::U2Hue => {
            if ch < 0.012 {
                show([0.35; 3], ws)
            } else {
                let rad = h.to_radians();
                let a = 0.30 * rad.cos();
                let q = 0.30 * rad.sin();
                let mut color = [
                    0.40 + 2.0 / 3.0 * a,
                    0.40 - a / 3.0 + 0.5773503 * q,
                    0.40 - a / 3.0 - 0.5773503 * q,
                ];
                let d = 0.40 - luma(color);
                color.iter_mut().for_each(|v| *v += d);
                bhs_out(color, color, ws)
            }
        }
        Overlay::U2Skin => {
            let dh = wrapped(h - skin_hue);
            let w = (1.0 - smooth(12.0, 30.0, dh.abs()))
                * smooth(0.03, 0.09, ch)
                * (1.0 - smooth(0.34, 0.48, ch));
            let gy = lum * 0.7;
            let mut c = src.map(|v| gy + (v - gy) * w);
            let red = w * smooth(6.0, 12.0, -dh);
            let yellow = w * smooth(8.0, 14.0, dh);
            c[0] += 0.05 * red - 0.01 * yellow;
            c[1] += -0.04 * red + 0.04 * yellow;
            c[2] += 0.04 * red - 0.05 * yellow;
            bhs_out(floor(c, src), nat, ws)
        }
        Overlay::U2Clipping => {
            let hi = match ws {
                WorkingSpace::Rec709 => 0.995,
                WorkingSpace::DavinciWideGamut => 0.90,
                WorkingSpace::AcesCct => 0.95,
            };
            let lo = if ws == WorkingSpace::AcesCct {
                0.075
            } else {
                0.004
            };
            let mx = input.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let mn = input.iter().copied().fold(f64::INFINITY, f64::min);
            if mx >= hi {
                show([0.92, 0.10, 0.10], ws)
            } else if mx <= lo || mn < 0.0 {
                show([0.10, 0.20, 0.85], ws)
            } else {
                bhs_out(gray, gray, ws)
            }
        }
        Overlay::U2Gamut => match gamut_warning(nat, src, ch) {
            GamutWarning::Outside => show([0.90, 0.10, 0.80], ws),
            GamutWarning::Edge => show([0.95, 0.85, 0.15], ws),
            GamutWarning::Clear => bhs_out(gray, gray, ws),
        },
        Overlay::U2Red => [input[0]; 3],
        Overlay::U2Green => [input[1]; 3],
        Overlay::U2Blue => [input[2]; 3],
        Overlay::U2WarmCool => {
            let warm = ((h - 30.0).to_radians()).cos();
            let amt = smooth(0.01, 0.20, ch);
            let gy = (0.20 + lum * 0.9).clamp(0.0, 1.0);
            let wc = if warm > 0.0 {
                [0.95, 0.55, 0.15]
            } else {
                [0.10, 0.60, 0.65]
            };
            let k = amt * warm.abs();
            show(std::array::from_fn(|i| gy + (wc[i] - gy) * k), ws)
        }
        _ => return None,
    })
}

fn gamut_warning(nat: [f64; 3], src: [f64; 3], chroma: f64) -> GamutWarning {
    if nat.into_iter().fold(f64::INFINITY, f64::min) < 0.0 {
        GamutWarning::Outside
    } else if src.into_iter().fold(f64::INFINITY, f64::min) < 0.02 && chroma > 0.30 {
        GamutWarning::Edge
    } else {
        GamutWarning::Clear
    }
}

fn working_encode(rgb: [f64; 3], ws: WorkingSpace) -> [f64; 3] {
    match ws {
        WorkingSpace::Rec709 => rgb.map(|v| signed_pow(v, 1.0 / 2.4)),
        WorkingSpace::DavinciWideGamut => mul(REC709_TO_DWG, rgb).map(di_encode),
        WorkingSpace::AcesCct => mul(REC709_TO_AP1, rgb).map(cct_encode),
    }
}
fn working_decode(rgb: [f64; 3], ws: WorkingSpace) -> [f64; 3] {
    match ws {
        WorkingSpace::Rec709 => rgb.map(|v| signed_pow(v, 2.4)),
        WorkingSpace::DavinciWideGamut => mul(DWG_TO_REC709, rgb.map(di_decode)),
        WorkingSpace::AcesCct => mul(AP1_TO_REC709, rgb.map(cct_decode)),
    }
}
fn bhs_in(c: [f64; 3], ws: WorkingSpace) -> [f64; 3] {
    let linear = match ws {
        WorkingSpace::Rec709 => c.map(|v| unroll(signed_pow(v, 2.4))),
        WorkingSpace::DavinciWideGamut => mul(DWG_TO_REC709, c.map(di_decode)),
        WorkingSpace::AcesCct => mul(AP1_TO_REC709, c.map(cct_decode)),
    };
    linear.map(di_encode)
}
fn bhs_out(c: [f64; 3], orig: [f64; 3], ws: WorkingSpace) -> [f64; 3] {
    let r: [f64; 3] = std::array::from_fn(|i| di_decode(c[i] + orig[i].min(0.0)));
    match ws {
        WorkingSpace::Rec709 => r.map(|v| signed_pow(roll(v), 1.0 / 2.4)),
        WorkingSpace::DavinciWideGamut => mul(REC709_TO_DWG, r).map(di_encode),
        WorkingSpace::AcesCct => mul(REC709_TO_AP1, r).map(cct_encode),
    }
}
fn show(color: [f64; 3], ws: WorkingSpace) -> [f64; 3] {
    let n = bhs_in(color, WorkingSpace::Rec709);
    bhs_out(n.map(|v| v.max(0.0)), n, ws)
}
fn luma(v: [f64; 3]) -> f64 {
    0.24 * v[0] + 0.68 * v[1] + 0.08 * v[2]
}
fn chroma(v: [f64; 3]) -> f64 {
    let a = v[0] - 0.5 * (v[1] + v[2]);
    let q = 0.8660254 * (v[1] - v[2]);
    (a * a + q * q).sqrt()
}
fn hue(v: [f64; 3]) -> f64 {
    let a = v[0] - 0.5 * (v[1] + v[2]);
    let q = 0.8660254 * (v[1] - v[2]);
    if a.abs() + q.abs() < 1e-7 {
        0.0
    } else {
        q.atan2(a).to_degrees().rem_euclid(360.0)
    }
}
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn wrapped(v: f64) -> f64 {
    (v + 180.0).rem_euclid(360.0) - 180.0
}
fn floor(c: [f64; 3], s: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| if s[i] >= 0.0 && c[i] < 0.0 { 0.0 } else { c[i] })
}
fn heatmap(t: f64) -> [f64; 3] {
    let x = t.clamp(0.0, 1.0) * 4.0;
    if x < 1.0 {
        [0.0, 0.1 * x, 0.75 * x]
    } else if x < 2.0 {
        [0.0, 0.1 + 0.6 * (x - 1.0), 0.75 * (2.0 - x)]
    } else if x < 3.0 {
        [0.9 * (x - 2.0), 0.7 + 0.15 * (x - 2.0), 0.0]
    } else {
        [0.9, 0.85 * (4.0 - x), 0.0]
    }
}
fn unroll(y: f64) -> f64 {
    if y <= 0.0 {
        y * 1.3333333
    } else if y >= 1.0 {
        28.0 + (y - 1.0) * 588.0
    } else {
        1.4 * y / (1.05 - y)
    }
}
fn roll(x: f64) -> f64 {
    if x <= 0.0 {
        x * 0.75
    } else if x >= 28.0 {
        1.0 + (x - 28.0) / 588.0
    } else {
        1.05 * x / (x + 1.4)
    }
}
fn di_encode(v: f64) -> f64 {
    if v > 0.00262409 {
        ((v + 0.0075).log2() + 7.0) * 0.07329248
    } else {
        v * 10.44426855
    }
}
fn di_decode(v: f64) -> f64 {
    if v > 0.02740668 {
        (v / 0.07329248 - 7.0).exp2() - 0.0075
    } else {
        v / 10.44426855
    }
}
fn cct_encode(v: f64) -> f64 {
    if v > 0.0078125 {
        (v.log2() + 9.72) / 17.52
    } else {
        10.5402377416545 * v + 0.0729055341958355
    }
}
fn cct_decode(v: f64) -> f64 {
    if v > 0.155251141552511 {
        (v * 17.52 - 9.72).exp2()
    } else {
        (v - 0.0729055341958355) / 10.5402377416545
    }
}
fn signed_pow(v: f64, p: f64) -> f64 {
    v.signum() * v.abs().powf(p)
}
fn srgb_decode(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn srgb_encode(v: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}
fn byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}
fn mul(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn working_space_keys_and_neutral_gamut() {
        for ws in [
            WorkingSpace::Rec709,
            WorkingSpace::DavinciWideGamut,
            WorkingSpace::AcesCct,
        ] {
            assert_eq!(WorkingSpace::from_key(ws.key()), ws);
            let neutral = diagnose_mode(Overlay::U2Gamut, [128, 128, 128], false, ws, 20.0);
            assert!(
                neutral[0].abs_diff(neutral[1]) < 4 && neutral[1].abs_diff(neutral[2]) < 4,
                "{ws:?}: {neutral:?}"
            );
        }
    }
    #[test]
    fn gamut_warning_keeps_negative_values_until_classification() {
        assert_eq!(
            gamut_warning([-0.0001, 0.2, 0.4], [0.0, 0.2, 0.4], 0.5),
            GamutWarning::Outside
        );
        assert_eq!(
            gamut_warning([0.1; 3], [0.019, 0.5, 0.5], 0.301),
            GamutWarning::Edge
        );
        assert_eq!(
            gamut_warning([0.1; 3], [0.020, 0.5, 0.5], 0.301),
            GamutWarning::Clear
        );
        assert_eq!(
            gamut_warning([0.1; 3], [0.019, 0.5, 0.5], 0.300),
            GamutWarning::Clear
        );
    }
    #[test]
    fn wide_rec2020_red_triggers_magenta_out_of_gamut_warning() {
        let output = diagnose_mode(
            Overlay::U2Gamut,
            [255, 0, 0],
            true,
            WorkingSpace::Rec709,
            20.0,
        );
        assert!(output[0] > output[1] && output[2] > output[1], "{output:?}");
    }

    #[test]
    fn all_ten_modes_change_representative_colour_sample() {
        let pixel = [190, 110, 70];
        for mode in Overlay::U2 {
            let out = diagnose_mode(mode, pixel, false, WorkingSpace::Rec709, 20.0);
            assert_ne!(out, pixel, "{}", mode.title());
        }
    }

    #[test]
    fn selected_working_spaces_round_trip_linear_rec709() {
        let input = [0.12, 0.42, 0.78];
        for ws in [
            WorkingSpace::Rec709,
            WorkingSpace::DavinciWideGamut,
            WorkingSpace::AcesCct,
        ] {
            let output = working_decode(working_encode(input, ws), ws);
            for channel in 0..3 {
                assert!(
                    (output[channel] - input[channel]).abs() < 2e-6,
                    "{ws:?}: {output:?}"
                );
            }
        }
    }

    #[test]
    fn channel_views_return_selected_input_channel_as_grey() {
        let output = diagnose_mode(
            Overlay::U2Red,
            [100, 150, 200],
            false,
            WorkingSpace::Rec709,
            20.0,
        );
        assert!(output[0].abs_diff(output[1]) <= 1 && output[1].abs_diff(output[2]) <= 1);
        assert!(output[0].abs_diff(100) <= 1, "{output:?}");
    }
}
