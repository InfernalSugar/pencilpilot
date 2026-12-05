//! Mixing colours as paint does (S14-T07): blue and yellow make green, not grey.
//!
//! Screens mix light: halfway between blue and yellow is grey. Paint mixes by what each
//! pigment *absorbs*, which Kubelka–Munk theory models per wavelength. So each colour is
//! first given a plausible reflectance curve (Smits' method: white, cyan, magenta,
//! yellow, red, green and blue curves added up), the curves are mixed as paint (their
//! absorption over scattering, K/S, averaged by how much of each there is), and the
//! mixed curve is seen again as a colour through the eye's response (CIE 1931, in
//! Wyman, Sloan and Shirley's analytic fit).
//!
//! A colour's curve doesn't give back exactly that colour, so the small difference is
//! carried through the mix (as Mixbox does): an unmixed colour comes back exactly, and a
//! mix is the paint-like mix plus the blended differences.

/// Wavelengths sampled: 380 to 730 nm, every 10.
const N: usize = 36;

fn lambda(i: usize) -> f64 {
    380.0 + 10.0 * i as f64
}

/// A piecewise Gaussian (Wyman et al. 2013).
fn g(x: f64, mu: f64, s1: f64, s2: f64) -> f64 {
    let s = if x < mu { s1 } else { s2 };
    (-0.5 * ((x - mu) / s).powi(2)).exp()
}

/// The eye's response at the samples: x̄, ȳ, z̄.
fn cmf() -> &'static [[f64; 3]; N] {
    static T: std::sync::OnceLock<[[f64; 3]; N]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        std::array::from_fn(|i| {
            let l = lambda(i);
            [
                1.056 * g(l, 599.8, 37.9, 31.0) + 0.362 * g(l, 442.0, 16.0, 26.7)
                    - 0.065 * g(l, 501.1, 20.4, 26.2),
                0.821 * g(l, 568.8, 46.9, 40.5) + 0.286 * g(l, 530.9, 16.3, 31.1),
                1.217 * g(l, 437.0, 11.8, 36.0) + 0.681 * g(l, 459.0, 26.0, 13.8),
            ]
        })
    })
}

/// A smooth step from 0 to 1 around `at` nm (soft: pigments' curves are broad).
fn step(l: f64, at: f64) -> f64 {
    1.0 / (1.0 + (-(l - at) / 25.0).exp())
}

/// The seven curves: white, cyan, magenta, yellow, red, green, blue (reflectance 0–1;
/// a little kept everywhere, as real pigments reflect a little of everything).
fn basis() -> &'static [[f64; N]; 7] {
    static T: std::sync::OnceLock<[[f64; N]; 7]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let curve = |f: &dyn Fn(f64) -> f64| -> [f64; N] {
            std::array::from_fn(|i| (0.02 + 0.96 * f(lambda(i))).clamp(0.0, 1.0))
        };
        // (the edges chosen so mixes come out as paint's: blue reaching into the greens,
        // red only the far end; blue and yellow then make green)
        let blue = |l: f64| 1.0 - step(l, 535.0);
        let red = |l: f64| step(l, 620.0);
        let green = |l: f64| step(l, 485.0) * (1.0 - step(l, 590.0));
        [
            curve(&|_| 1.0),
            curve(&|l| 1.0 - red(l)),
            curve(&|l| 1.0 - green(l)),
            curve(&|l| 1.0 - blue(l)),
            curve(&red),
            curve(&green),
            curve(&blue),
        ]
    })
}

fn decode(v: f64) -> f64 {
    crate::decode(v.clamp(0.0, 1.0))
}

/// A colour's reflectance curve (Smits 1999), from linear RGB.
fn spectrum([r, g, b]: [f64; 3]) -> [f64; N] {
    let [w, c, m, y, rr, gg, bb] = basis();
    let mut out = [0.0; N];
    let mut add = |k: f64, s: &[f64; N]| {
        if k > 0.0 {
            for i in 0..N {
                out[i] += k * s[i];
            }
        }
    };
    if r <= g && r <= b {
        add(r, w);
        if g <= b {
            add(g - r, c);
            add(b - g, bb);
        } else {
            add(b - r, c);
            add(g - b, gg);
        }
    } else if g <= r && g <= b {
        add(g, w);
        if r <= b {
            add(r - g, m);
            add(b - r, bb);
        } else {
            add(b - g, m);
            add(r - b, rr);
        }
    } else {
        add(b, w);
        if r <= g {
            add(r - b, y);
            add(g - r, gg);
        } else {
            add(g - b, y);
            add(r - g, rr);
        }
    }
    out.map(|v| v.clamp(1e-4, 1.0))
}

/// What a reflectance curve looks like (linear sRGB, white = 1), seen in D65 light.
fn seen(s: &[f64; N]) -> [f64; 3] {
    static WHITE: std::sync::OnceLock<[f64; 3]> = std::sync::OnceLock::new();
    let raw = |s: &[f64; N]| {
        let c = cmf();
        let mut xyz = [0.0; 3];
        for i in 0..N {
            for k in 0..3 {
                xyz[k] += s[i] * c[i][k];
            }
        }
        // XYZ → linear sRGB
        let m = [
            [3.2404542, -1.5371385, -0.4985314],
            [-0.9692660, 1.8760108, 0.0415560],
            [0.0556434, -0.2040259, 1.0572252],
        ];
        [0, 1, 2].map(|i| m[i][0] * xyz[0] + m[i][1] * xyz[1] + m[i][2] * xyz[2])
    };
    // (scaled so the white curve is white: equal-energy light, balanced to D65 here)
    let w = WHITE.get_or_init(|| raw(&[1.0; N]));
    let v = raw(s);
    [v[0] / w[0], v[1] / w[1], v[2] / w[2]]
}

/// Kubelka–Munk: a reflectance's absorption over scattering, and back.
fn ks(r: f64) -> f64 {
    (1.0 - r).powi(2) / (2.0 * r)
}
fn reflectance(ks: f64) -> f64 {
    1.0 + ks - (ks * ks + 2.0 * ks).sqrt()
}

/// A colour ready to mix: its curve and the difference its curve leaves.
#[derive(Debug, Clone, Copy)]
pub struct Paint {
    ks: [f64; N],
    rest: [f64; 3],
}

impl Paint {
    /// A colour (encoded sRGB, 0–1) as paint.
    pub fn new(rgb: [f32; 3]) -> Paint {
        let lin = rgb.map(|v| decode(v as f64));
        let s = spectrum(lin);
        let back = seen(&s);
        Paint {
            ks: s.map(ks),
            rest: [lin[0] - back[0], lin[1] - back[1], lin[2] - back[2]],
        }
    }
}

/// `parts` of paints mixed (each with how much of it there is): encoded sRGB 0–1.
pub fn mix(parts: &[(Paint, f32)]) -> [f32; 3] {
    let total: f64 = parts.iter().map(|(_, k)| k.max(0.0) as f64).sum();
    if total <= 0.0 {
        return [1.0; 3];
    }
    let mut ksm = [0.0; N];
    let mut rest = [0.0; 3];
    for (p, k) in parts {
        let w = k.max(0.0) as f64 / total;
        for i in 0..N {
            ksm[i] += p.ks[i] * w;
        }
        for c in 0..3 {
            rest[c] += p.rest[c] * w;
        }
    }
    let s = ksm.map(reflectance);
    let v = seen(&s);
    [0, 1, 2].map(|c| crate::encode((v[c] + rest[c]).clamp(0.0, 1.0)) as f32)
}

/// Two colours mixed as paint, `t` of the second (0: all the first, 1: all the second).
pub fn mix2(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    mix(&[(Paint::new(a), 1.0 - t), (Paint::new(b), t)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hue(c: [f32; 3]) -> f32 {
        let (r, g, b) = (c[0], c[1], c[2]);
        let max = r.max(g).max(b);
        let d = max - r.min(g).min(b);
        if d <= 1e-6 {
            return 0.0;
        }
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h * 60.0
    }

    #[test]
    fn a_colour_alone_comes_back_as_it_was() {
        for c in [
            [0.2, 0.4, 0.9],
            [1.0, 0.9, 0.1],
            [0.9, 0.1, 0.1],
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
        ] {
            let m = mix(&[(Paint::new(c), 1.0)]);
            for k in 0..3 {
                assert!((m[k] - c[k]).abs() < 2e-3, "{c:?} → {m:?}");
            }
        }
    }

    #[test]
    fn blue_and_yellow_make_green() {
        for (blue, yellow) in [
            ([0.1, 0.25, 0.85], [1.0, 0.88, 0.2]),
            ([0.0, 0.0, 1.0], [1.0, 1.0, 0.0]),
        ] {
            let m = mix2(blue, yellow, 0.5);
            let h = hue(m);
            assert!(
                (80.0..=170.0).contains(&h),
                "{blue:?} + {yellow:?} = {m:?} (hue {h})"
            );
            // (light mixing would give a grey)
            assert!(m[1] > m[0] && m[1] > m[2], "{m:?}");
        }
    }

    #[test]
    fn red_and_white_make_pink_and_black_darkens() {
        let pink = mix2([0.85, 0.1, 0.1], [1.0, 1.0, 1.0], 0.5);
        assert!(
            pink[0] > 0.75 && pink[1] > 0.25 && pink[1] < pink[0],
            "{pink:?}"
        );
        let dark = mix2([0.85, 0.1, 0.1], [0.0, 0.0, 0.0], 0.3);
        assert!(dark[0] < 0.6, "{dark:?}");
        // a little blue into yellow: still yellowish, going green
        let a = mix2([1.0, 0.88, 0.2], [0.1, 0.25, 0.85], 0.15);
        let h = hue(a);
        assert!((50.0..=110.0).contains(&h), "{a:?} {h}");
    }
}
