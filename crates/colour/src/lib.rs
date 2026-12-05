//! Colour spaces for Krayumi (S13-T03).
//!
//! A project's pixels are numbers in its colour space: **sRGB** (the default, what every
//! screen and file assumed until now) or **Display P3** (the wider gamut of modern phones,
//! tablets and Macs). Both use the same tone curve (sRGB's), so the paint engine works the
//! same in either; only what the numbers *mean* differs. Here:
//!
//! - [`Space`], as projects and exports name it;
//! - converting pictures from one space to the other ([`convert_rgba8`]: straight-alpha
//!   RGBA8, colours outside the target's gamut clipped), and a single colour ([`convert`]);
//! - the ICC profile a file in that space carries ([`Space::icc`], feature `icc`), and its
//!   PNG `cICP` / video colour tags ([`Space::cicp`]).
//!
//! The matrices are worked out from each space's primaries and white (D65 for both), as
//! the CSS Color 4 specification does, so they agree with browsers.

use std::sync::OnceLock;

/// Print: CMYK through a press profile, and soft-proofing (feature `icc`).
#[cfg(feature = "icc")]
pub mod print;

/// Colour-blindness previews (S14-T05).
pub mod vision;

/// Mixing colours as paint does (S14-T07).
pub mod pigment;

use serde::{Deserialize, Serialize};

/// A project's colour space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Space {
    #[default]
    #[serde(rename = "srgb")]
    Srgb,
    #[serde(rename = "display-p3")]
    DisplayP3,
}

impl Space {
    /// The name projects and settings use: `srgb`, `display-p3` (CSS's names).
    pub fn id(self) -> &'static str {
        match self {
            Space::Srgb => "srgb",
            Space::DisplayP3 => "display-p3",
        }
    }

    /// From [`Space::id`]; anything else is `None`.
    pub fn from_id(id: &str) -> Option<Space> {
        match id {
            "srgb" => Some(Space::Srgb),
            "display-p3" => Some(Space::DisplayP3),
            _ => None,
        }
    }

    /// Shown to people.
    pub fn label(self) -> &'static str {
        match self {
            Space::Srgb => "sRGB",
            Space::DisplayP3 => "Display P3",
        }
    }

    pub fn is_srgb(self) -> bool {
        self == Space::Srgb
    }

    /// ITU-T H.273 code points: (colour primaries, transfer, matrix). Both spaces use
    /// sRGB's tone curve (13); P3's primaries with a D65 white are 12 (SMPTE EG 432-1).
    /// Matrix 0 (RGB, as in a PNG `cICP`).
    pub fn cicp(self) -> (u8, u8, u8) {
        match self {
            Space::Srgb => (1, 13, 0),
            Space::DisplayP3 => (12, 13, 0),
        }
    }

    /// The ffmpeg names of the space's primaries (`-color_primaries`).
    pub fn ffmpeg_primaries(self) -> &'static str {
        match self {
            Space::Srgb => "bt709",
            Space::DisplayP3 => "smpte432",
        }
    }

    /// The space's ICC profile (version 4, matrix and parametric curves), written once:
    /// what PNG `iCCP`, JPEG `APP2`, WebP `ICCP`, TIFF, PDF and PSD files carry.
    #[cfg(feature = "icc")]
    pub fn icc(self) -> &'static [u8] {
        static SRGB: OnceLock<Vec<u8>> = OnceLock::new();
        static P3: OnceLock<Vec<u8>> = OnceLock::new();
        let (cell, make): (_, fn() -> moxcms::ColorProfile) = match self {
            Space::Srgb => (&SRGB, moxcms::ColorProfile::new_srgb),
            Space::DisplayP3 => (&P3, moxcms::ColorProfile::new_display_p3),
        };
        cell.get_or_init(|| {
            let mut p = make();
            p.description = Some(moxcms::ProfileText::Localizable(vec![
                moxcms::LocalizableString::new(
                    "en".to_string(),
                    "US".to_string(),
                    self.label().to_string(),
                ),
            ]));
            p.copyright = Some(moxcms::ProfileText::Localizable(vec![
                moxcms::LocalizableString::new(
                    "en".to_string(),
                    "US".to_string(),
                    "No copyright, use freely".to_string(),
                ),
            ]));
            p.encode().expect("a matrix profile always encodes")
        })
    }
}

/// A 3×3 matrix, rows first.
pub type Mat3 = [[f64; 3]; 3];

/// CIE xy of the red, green and blue primaries.
fn primaries(s: Space) -> [[f64; 2]; 3] {
    match s {
        Space::Srgb => [[0.640, 0.330], [0.300, 0.600], [0.150, 0.060]],
        Space::DisplayP3 => [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060]],
    }
}

/// D65, as CSS Color 4 writes it.
const D65: [f64; 2] = [0.3127, 0.3290];

fn mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

fn invert(m: &Mat3) -> Mat3 {
    let [[a, b, c], [d, e, f], [g, h, i]] = *m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    let k = 1.0 / det;
    [
        [
            (e * i - f * h) * k,
            (c * h - b * i) * k,
            (b * f - c * e) * k,
        ],
        [
            (f * g - d * i) * k,
            (a * i - c * g) * k,
            (c * d - a * f) * k,
        ],
        [
            (d * h - e * g) * k,
            (b * g - a * h) * k,
            (a * e - b * d) * k,
        ],
    ]
}

/// Linear RGB in `s` → CIE XYZ (D65).
pub fn to_xyz(s: Space) -> Mat3 {
    let p = primaries(s);
    let xyz = |[x, y]: [f64; 2]| [x / y, 1.0, (1.0 - x - y) / y];
    let (r, g, b) = (xyz(p[0]), xyz(p[1]), xyz(p[2]));
    let m = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
    let w = xyz(D65);
    let inv = invert(&m);
    let sc: Vec<f64> = (0..3)
        .map(|i| (0..3).map(|k| inv[i][k] * w[k]).sum())
        .collect();
    let mut out = m;
    for row in out.iter_mut() {
        for (j, v) in row.iter_mut().enumerate() {
            *v *= sc[j];
        }
    }
    out
}

/// Linear RGB in `from` → linear RGB in `to`.
pub fn matrix(from: Space, to: Space) -> Mat3 {
    mul(&invert(&to_xyz(to)), &to_xyz(from))
}

/// sRGB's tone curve: encoded 0–1 → light 0–1.
pub fn decode(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Light 0–1 → encoded 0–1 (sRGB's tone curve).
pub fn encode(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// One colour (encoded 0–1) from `from` into `to`, clipped to `to`'s gamut.
pub fn convert(rgb: [f64; 3], from: Space, to: Space) -> [f64; 3] {
    if from == to {
        return rgb;
    }
    let m = matrix(from, to);
    let l = rgb.map(decode);
    let mut out = [0.0; 3];
    for (i, o) in out.iter_mut().enumerate() {
        let v = m[i][0] * l[0] + m[i][1] * l[1] + m[i][2] * l[2];
        *o = encode(v.clamp(0.0, 1.0));
    }
    out
}

/// Whether `rgb` (encoded 0–1, in `from`) is inside `to`'s gamut (with a little slack
/// for rounding).
pub fn in_gamut(rgb: [f64; 3], from: Space, to: Space) -> bool {
    let m = matrix(from, to);
    let l = rgb.map(decode);
    (0..3).all(|i| {
        let v = m[i][0] * l[0] + m[i][1] * l[1] + m[i][2] * l[2];
        (-1e-4..=1.0 + 1e-4).contains(&v)
    })
}

/// Steps of the light → byte table (fine enough that every byte is hit right: sRGB's
/// steepest slope, 12.92 at black, moves 0.2 of a level a step).
const STEPS: usize = 16384;

struct Tables {
    /// byte → light
    light: [f32; 256],
    /// light (× STEPS−1, rounded) → byte
    byte: Vec<u8>,
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut light = [0.0f32; 256];
        for (i, l) in light.iter_mut().enumerate() {
            *l = decode(i as f64 / 255.0) as f32;
        }
        let byte = (0..STEPS)
            .map(|i| (encode(i as f64 / (STEPS - 1) as f64) * 255.0).round() as u8)
            .collect();
        Tables { light, byte }
    })
}

/// A converter for 8-bit pixels from one space to another, its matrix kept as `f32`.
#[derive(Debug, Clone, Copy)]
pub struct Converter {
    m: [[f32; 3]; 3],
    same: bool,
}

impl Converter {
    pub fn new(from: Space, to: Space) -> Converter {
        let m = matrix(from, to).map(|r| r.map(|v| v as f32));
        Converter {
            m,
            same: from == to,
        }
    }

    /// A converter applying `m` to the colour as light (linear RGB); `identity`: it's
    /// the identity, nothing to do.
    pub fn from_matrix(m: Mat3, identity: bool) -> Converter {
        Converter {
            m: m.map(|r| r.map(|v| v as f32)),
            same: identity,
        }
    }

    /// Nothing to do (`from` and `to` are the same space).
    pub fn is_identity(&self) -> bool {
        self.same
    }

    /// One pixel's colour (bytes), clipped to the target's gamut.
    #[inline]
    pub fn rgb8(&self, [r, g, b]: [u8; 3]) -> [u8; 3] {
        let t = tables();
        let l = [
            t.light[r as usize],
            t.light[g as usize],
            t.light[b as usize],
        ];
        let m = &self.m;
        let k = (STEPS - 1) as f32;
        let ch = |i: usize| {
            let v = m[i][0] * l[0] + m[i][1] * l[1] + m[i][2] * l[2];
            t.byte[(v.clamp(0.0, 1.0) * k + 0.5) as usize]
        };
        [ch(0), ch(1), ch(2)]
    }

    /// Straight-alpha RGBA8 pixels, in place (alpha kept).
    pub fn rgba8(&self, px: &mut [u8]) {
        if self.same {
            return;
        }
        for p in px.as_chunks_mut::<4>().0 {
            let [r, g, b] = self.rgb8([p[0], p[1], p[2]]);
            p[0] = r;
            p[1] = g;
            p[2] = b;
        }
    }
}

/// Straight-alpha RGBA8 pixels from `from` into `to`, in place.
pub fn convert_rgba8(px: &mut [u8], from: Space, to: Space) {
    Converter::new(from, to).rgba8(px)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &Mat3, b: &Mat3, eps: f64) {
        for i in 0..3 {
            for j in 0..3 {
                assert!((a[i][j] - b[i][j]).abs() < eps, "{a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn matrices_match_css_color_4() {
        // CSS Color 4's linear-sRGB → XYZ and linear-P3 → XYZ
        close(
            &to_xyz(Space::Srgb),
            &[
                [0.41239079926595934, 0.357584339383878, 0.1804807884018343],
                [0.21263900587151027, 0.715168678767756, 0.07219231536073371],
                [0.01933081871559182, 0.11919477979462598, 0.9505321522496607],
            ],
            1e-9,
        );
        close(
            &to_xyz(Space::DisplayP3),
            &[
                [0.4865709486482162, 0.26566769316909306, 0.1982172852343625],
                [0.2289745640697488, 0.6917385218365064, 0.079286914093745],
                [0.0, 0.04511338185890264, 1.043944368900976],
            ],
            1e-9,
        );
        // and the conversion both ways is the identity
        let round = mul(
            &matrix(Space::DisplayP3, Space::Srgb),
            &matrix(Space::Srgb, Space::DisplayP3),
        );
        close(
            &round,
            &[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            1e-12,
        );
    }

    #[test]
    fn whites_greys_and_black_stay() {
        let c = Converter::new(Space::Srgb, Space::DisplayP3);
        for v in [0u8, 1, 17, 128, 200, 254, 255] {
            assert_eq!(c.rgb8([v, v, v]), [v, v, v]);
        }
    }

    #[test]
    fn srgb_red_in_p3_and_back() {
        // CSS: color(srgb 1 0 0) is color(display-p3 0.9175 0.2003 0.1386)
        let p3 = convert([1.0, 0.0, 0.0], Space::Srgb, Space::DisplayP3);
        assert!(
            (p3[0] - 0.9175).abs() < 2e-3 && (p3[1] - 0.2003).abs() < 2e-3,
            "{p3:?}"
        );
        assert!((p3[2] - 0.1386).abs() < 2e-3, "{p3:?}");
        let back = convert(p3, Space::DisplayP3, Space::Srgb);
        assert!(
            back.iter()
                .zip([1.0, 0.0, 0.0])
                .all(|(a, b)| (a - b).abs() < 1e-6)
        );
        // P3's own red is outside sRGB: clipped
        assert!(!in_gamut([1.0, 0.0, 0.0], Space::DisplayP3, Space::Srgb));
        assert!(in_gamut(p3, Space::DisplayP3, Space::Srgb));
        assert_eq!(
            Converter::new(Space::DisplayP3, Space::Srgb).rgb8([255, 0, 0]),
            [255, 0, 0]
        );
    }

    #[test]
    fn bytes_go_there_and_back_within_a_level() {
        let there = Converter::new(Space::Srgb, Space::DisplayP3);
        let back = Converter::new(Space::DisplayP3, Space::Srgb);
        let mut worst = 0f64;
        for r in (0..=255).step_by(5) {
            for g in (0..=255).step_by(5) {
                for b in (0..=255).step_by(5) {
                    let c = [r as u8, g as u8, b as u8];
                    let d = back.rgb8(there.rgb8(c));
                    for i in 0..3 {
                        let l = |v: u8| decode(v as f64 / 255.0);
                        worst = worst.max((l(c[i]) - l(d[i])).abs());
                    }
                }
            }
        }
        // In light, about a level at the top of the scale (0.0087): P3 bytes are coarser, so a
        // channel near black beside a bright one (sRGB 0,240,0 comes back 8,240,1) moves
        // a few levels, but the light moved is as small as a level's of the bright one.
        // 16-bit projects (S13-T03 step 2) keep it.
        assert!(worst < 0.01, "{worst}");
    }

    #[test]
    fn bytes_agree_with_the_exact_maths() {
        let c = Converter::new(Space::DisplayP3, Space::Srgb);
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let px = [r as u8, g as u8, b as u8];
                    let want = convert(px.map(|v| v as f64 / 255.0), Space::DisplayP3, Space::Srgb)
                        .map(|v| (v * 255.0).round() as i32);
                    let got = c.rgb8(px);
                    for i in 0..3 {
                        assert!(
                            (want[i] - got[i] as i32).abs() <= 1,
                            "{px:?}: {want:?} {got:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rgba_keeps_alpha() {
        let mut px = vec![255, 0, 0, 7, 10, 20, 30, 255];
        convert_rgba8(&mut px, Space::Srgb, Space::DisplayP3);
        assert_eq!(px[3], 7);
        assert_eq!(px[7], 255);
        assert_ne!(px[0..3], [255, 0, 0]);
    }

    #[test]
    fn ids() {
        for s in [Space::Srgb, Space::DisplayP3] {
            assert_eq!(Space::from_id(s.id()), Some(s));
        }
        assert_eq!(Space::from_id("rec2020"), None);
        assert_eq!(serde_json_like(Space::DisplayP3), "\"display-p3\"");
    }

    fn serde_json_like(s: Space) -> String {
        format!("\"{}\"", s.id())
    }

    /// Our profiles, read back by a colour-management library, convert as our maths does.
    #[cfg(feature = "icc")]
    #[test]
    fn profiles_read_back_and_convert_like_our_maths() {
        use moxcms::{ColorProfile, Layout, TransformOptions};
        let p3 = ColorProfile::new_from_slice(Space::DisplayP3.icc()).unwrap();
        let srgb = ColorProfile::new_from_slice(Space::Srgb.icc()).unwrap();
        let t = p3
            .create_transform_8bit(Layout::Rgb, &srgb, Layout::Rgb, TransformOptions::default())
            .unwrap();
        let ours = Converter::new(Space::DisplayP3, Space::Srgb);
        let mut src = Vec::new();
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    src.extend([r as u8, g as u8, b as u8]);
                }
            }
        }
        let mut dst = vec![0u8; src.len()];
        t.transform(&src, &mut dst).unwrap();
        for (s, d) in src.chunks(3).zip(dst.chunks(3)) {
            let o = ours.rgb8([s[0], s[1], s[2]]);
            for i in 0..3 {
                assert!((o[i] as i32 - d[i] as i32).abs() <= 2, "{s:?}: {o:?} {d:?}");
            }
        }
        // a profile says what it is
        let text = String::from_utf8_lossy(Space::DisplayP3.icc()).replace('\0', "");
        assert!(text.contains("Display P3"));
    }
}
