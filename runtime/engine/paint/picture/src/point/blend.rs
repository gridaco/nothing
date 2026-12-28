//! Blend functions operate on straight colors. The uncovered parts of the
//! two inputs still contribute, including when one input is transparent.
use crate::{Blend, Shade};

type Rgb = [f64; 3];

fn lum([r, g, b]: Rgb) -> f64 {
    0.3 * r + 0.59 * g + 0.11 * b
}

fn range([r, g, b]: Rgb) -> [f64; 2] {
    [r.min(g).min(b), r.max(g).max(b)]
}

fn saturation(c: Rgb) -> f64 {
    let [low, high] = range(c);
    high - low
}

fn set_sat(c: Rgb, s: f64) -> Rgb {
    let [low, high] = range(c);
    if high == low {
        return [0.; 3];
    }
    c.map(|v| (v - low) * s / (high - low))
}

fn set_lum(c: Rgb, l: f64, preserve: bool) -> Rgb {
    let delta = l - lum(c);
    let c = c.map(|v| v + delta);
    let [low, high] = range(c);
    if preserve && low < 0. {
        c.map(|v| l + (v - l) * l / (l - low))
    } else if high > 1. {
        c.map(|v| l + (v - l) * (1. - l) / (high - l))
    } else {
        c.map(|v| v.max(0.))
    }
}

impl Blend {
    /// Lay `source` over `backdrop`, both already multiplied by alpha.
    pub fn apply(self, source: Shade, backdrop: Shade) -> Shade {
        self.combine(source, backdrop, false, true)
    }

    pub(super) fn combine(
        self,
        source: Shade,
        backdrop: Shade,
        preserve: bool,
        composite: bool,
    ) -> Shade {
        let (a, b) = (source[3], backdrop[3]);
        let channels = [0, 1, 2, 3];
        if composite && matches!(self, Self::Normal | Self::Multiply | Self::Screen) {
            let [r, g, blue] = [0, 1, 2].map(|i| {
                let (s, d) = (source[i], backdrop[i]);
                let overlap = match self {
                    Self::Normal => s * b,
                    Self::Multiply => s * d,
                    _ => s * b + d * a - s * d,
                };
                s * (1. - b) + d * (1. - a) + overlap
            });
            return [r, g, blue, a + b - a * b];
        }
        if self == Self::PlusLighter {
            return channels.map(|i| (source[i] + backdrop[i]).min(1.));
        }
        if a == 0. || b == 0. {
            return if a == 0. && composite {
                backdrop
            } else {
                source
            };
        }
        let s = [0, 1, 2].map(|i| (source[i] / a).clamp(0., 1.));
        let d = [0, 1, 2].map(|i| (backdrop[i] / b).clamp(0., 1.));
        let mixed = match self {
            Self::Hue => set_lum(set_sat(s, saturation(d)), lum(d), preserve),
            Self::Saturation => set_lum(set_sat(d, saturation(s)), lum(d), preserve),
            Self::Color => set_lum(s, lum(d), preserve),
            Self::Luminosity => set_lum(d, lum(s), preserve),
            _ => [0, 1, 2].map(|i| self.channel(s[i], d[i])),
        };
        let behind = if composite { 1. - a } else { 0. };
        let [r, g, b2] =
            [0, 1, 2].map(|i| source[i] * (1. - b) + backdrop[i] * behind + a * b * mixed[i]);
        [r, g, b2, a + b * behind]
    }

    fn channel(self, s: f64, d: f64) -> f64 {
        let hard = |s: f64, d: f64| {
            if s <= 0.5 {
                2. * s * d
            } else {
                1. - 2. * (1. - s) * (1. - d)
            }
        };
        match self {
            Self::Normal => s,
            Self::Multiply => s * d,
            Self::Screen => s + d - s * d,
            Self::Overlay => hard(d, s),
            Self::Darken => s.min(d),
            Self::Lighten => s.max(d),
            Self::ColorDodge if d == 0. => 0.,
            Self::ColorDodge => (d / (1. - s)).min(1.),
            Self::ColorBurn if d == 1. => 1.,
            Self::ColorBurn => 1. - ((1. - d) / s).min(1.),
            Self::HardLight => hard(s, d),
            Self::SoftLight if s <= 0.5 => d - (1. - 2. * s) * d * (1. - d),
            Self::SoftLight => {
                let lift = if d <= 0.25 {
                    ((16. * d - 12.) * d + 4.) * d
                } else {
                    d.sqrt()
                };
                d + (2. * s - 1.) * (lift - d)
            }
            Self::Difference => (d - s).abs(),
            Self::Exclusion => s + d - 2. * s * d,
            Self::Hue | Self::Saturation | Self::Color | Self::Luminosity | Self::PlusLighter => {
                unreachable!()
            }
        }
    }
}
