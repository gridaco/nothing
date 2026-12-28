//! What the shader is told about a coat: its color, or where it reads one, and
//! how much of it shows.
use super::{Fill, On, Share, Source, pipelines::Colored};
use crate::plan::{Coat, Draw, Lay, Tone, Weight};
use nothing_picture::{
    Color, ColorSpace, Edge, Gradient, Pixels, Place, Ramp, Reading, Sampling, Spread,
};

/// The same as `Coat` in `fill.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct CoatData {
    pub(super) across: [f32; 3],
    pub(super) how: u32,
    pub(super) down: [f32; 3],
    /// Offset from the tile to a common picture origin, two signed i16s.
    pub(super) shift: u32,
    pub(super) color: [f32; 4],
    pub(super) from_corner: [i32; 2],
    pub(super) tone_corner: [i32; 2],
}

impl CoatData {
    /// The two signed tile offsets share a word. A vertical translation
    /// leaves the horizontal offset alone.
    pub(crate) fn fits_row(&self, top: u32) -> bool {
        i16::try_from((self.shift as i32 >> 16) + top as i32).is_ok()
    }

    pub(crate) fn move_down(&mut self, top: u32) {
        debug_assert!(self.fits_row(top));
        self.shift = self.shift.wrapping_add(top << 16);
    }
}

const LINEAR: u32 = 0;
const RADIAL: u32 = 1;
const SWEEP: u32 = 2;
const DIAMOND: u32 = 3;
const NEAREST: u32 = 1;
const BICUBIC: u32 = 2;
const REPEAT: u32 = 16;
const TRANSPARENT: u32 = 32;
const REFLECT: u32 = 32;
const TWO_CIRCLE: u32 = 64;
const LIGHT: u32 = 128;
const INVERTED: u32 = 4;
const BRIGHTNESS: u32 = 8;

/// The same as `Stop` in `fill.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct StopData {
    color: [f32; 4],
    at: f32,
    // In a two-circle ramp the first stop's padding carries the
    // coefficients shared by all its stops. No extra buffer per draw.
    start_radius: f32,
    change: f32,
    quadratic: f32,
}

impl<'a> Fill<'a> {
    /// What a coat reads. `None` if it is squeezed to a line, so that nothing
    /// of it shows.
    pub(super) fn coat(
        &mut self,
        on: &On,
        draw: &Draw<'a>,
        data: &mut CoatData,
    ) -> Option<(Colored, Source, Share)> {
        let mut units = |place: Place| {
            [data.across, data.down] = [place.across, place.down].map(countable);
        };
        Some(match draw.coat {
            Coat::Color(color) => {
                data.color = weighed(&color, draw.fade);
                (Colored::Plain, Source::Nothing, Share::All)
            }
            Coat::Gradient(gradient, place) => {
                // Keep a repeated ramp on the same side of its seam in every
                // window. Use tile-relative coefficients outside the range
                // where f32 can still place a pixel accurately.
                let adjusted = if matches!(gradient.ramp, Ramp::TwoCircle { .. })
                    || gradient.spread != Spread::Pad
                    || gradient.place != Place::HERE
                {
                    aligned(on, &mut data.shift)
                } else {
                    on.move_by()
                };
                let back = place.moved(adjusted).after(&gradient.place).back()?;
                data.from_corner = self.stops(gradient);
                let first = self.stops.get_mut(data.from_corner[0] as usize)?;
                let (how, ramp) = ramp(&gradient.ramp, &mut data.color, first);
                units(ramp.after(&back));
                data.how = how
                    | match gradient.spread {
                        Spread::Pad => 0,
                        Spread::Repeat => REPEAT,
                        Spread::Reflect => REFLECT,
                    };
                if gradient.space == ColorSpace::Linear {
                    data.how |= LIGHT;
                }
                (Colored::Gradient, Source::Nothing, Share::All)
            }
            Coat::Pixels(pixels, place) => {
                units(place.moved(on.move_by()).back()?);
                (Colored::Pixels, self.pixels(pixels), Share::All)
            }
            Coat::Sampled(image, place) => {
                let by = if image.edge == Edge::Repeat || image.sampling != Sampling::Bilinear {
                    aligned(on, &mut data.shift)
                } else {
                    on.move_by()
                };
                units(place.moved(by).back()?);
                data.color[3] *= image.opacity;
                data.how = match image.sampling {
                    Sampling::Nearest => NEAREST,
                    Sampling::Bilinear => 0,
                    Sampling::Bicubic => BICUBIC,
                };
                data.how |= match image.edge {
                    Edge::Clamp => 0,
                    Edge::Repeat => REPEAT,
                    Edge::Transparent => TRANSPARENT,
                };
                let source = Source::Pixels(self.textures.sample(&image.source));
                (Colored::Pixels, source, Share::All)
            }
            Coat::Bent(image) => (
                Colored::Pixels,
                Source::Pixels(self.textures.sample(image)),
                Share::All,
            ),
            Coat::Still(still) => {
                data.from_corner = self.in_still(on, still);
                let texture = self.stills[still].texture;
                (Colored::Still, Source::Still(texture), Share::All)
            }
            Coat::Image(image) => {
                data.from_corner = self.in_image(on, image);
                if let Lay::Mix(mode) = draw.lay {
                    data.tone_corner = self.in_image(on, self.images[on.image].below);
                    data.how = mode as u32;
                    (Colored::Mixed, Source::Shown, Share::Below)
                } else {
                    (Colored::Image, Source::Shown, Share::All)
                }
            }
            Coat::Weight(weight) => {
                let share = self.weight(on, &weight, data);
                (Colored::Weight, Source::Nothing, share)
            }
            Coat::Below => {
                data.from_corner = self.in_image(on, self.images[on.image].below);
                let color = match draw.lay {
                    Lay::Rest(_) => Colored::Rest,
                    _ => Colored::Below,
                };
                (color, Source::Below, Share::All)
            }
        })
    }

    fn pixels(&mut self, pixels: &Pixels) -> Source {
        Source::Pixels(self.textures.want(pixels))
    }

    /// Show as much as an image says.
    pub(super) fn weight(&self, on: &On, weight: &Weight, data: &mut CoatData) -> Share {
        data.tone_corner = self.in_image(on, weight.image);
        if weight.inverted {
            data.how |= INVERTED;
        }
        data.how |= match weight.reading {
            Reading::Alpha => 0,
            Reading::Brightness => BRIGHTNESS,
            Reading::Luminance => BRIGHTNESS | LIGHT,
        };
        Share::Weight
    }

    /// Show as much as a still says.
    pub(super) fn tone(&self, on: &On, tone: &Tone, data: &mut CoatData) -> Share {
        data.tone_corner = self.in_still(on, tone.still);
        if tone.inverted {
            data.how |= INVERTED;
        }
        Share::Tone(self.stills[tone.still].texture)
    }

    /// Where the corner of the tile is on the tile of another image.
    fn in_image(&self, on: &On, image: usize) -> [i32; 2] {
        let min = self.plan.images[image].block.min;
        self.there(on, min, self.images[image].at)
    }

    /// Where the corner of the tile is on the texture of a still.
    fn in_still(&self, on: &On, still: usize) -> [i32; 2] {
        self.there(on, self.plan.stills[still].block.min, self.stills[still].at)
    }

    fn there(&self, on: &On, min: [i32; 2], at: [u32; 2]) -> [i32; 2] {
        [0, 1].map(|axis| at[axis] as i32 - min[axis] - on.by[axis])
    }

    fn stops(&mut self, gradient: &Gradient) -> [i32; 2] {
        let first = self.stops.len();
        self.stops
            .extend(gradient.stops.iter().map(|stop| StopData {
                color: [
                    stop.color.red,
                    stop.color.green,
                    stop.color.blue,
                    stop.color.alpha,
                ],
                at: stop.at,
                start_radius: 0.,
                change: 0.,
                quadratic: 0.,
            }));
        [first as i32, gradient.stops.len() as i32]
    }
}

fn aligned(on: &On, shift: &mut u32) -> [f64; 2] {
    let [Ok(x), Ok(y)] = on.by.map(i16::try_from) else {
        return on.move_by();
    };
    *shift = u32::from(x as u16) | (u32::from(y as u16) << 16);
    [0.; 2]
}

/// A color multiplied by its alpha, and faded.
fn weighed(color: &Color, fade: f32) -> [f32; 4] {
    let alpha = color.alpha * fade;
    [
        color.red * alpha,
        color.green * alpha,
        color.blue * alpha,
        alpha,
    ]
}

/// A row of units for the shader, which can't count as far. What is over
/// within so small a part of a pixel looks the same if it takes a little longer.
fn countable(row: [f64; 3]) -> [f32; 3] {
    const STEEP: f64 = 1e15;
    let steep = row[0].abs().max(row[1].abs());
    row.map(|number| (number * (STEEP / steep).min(1.)) as f32)
}

/// From the units of a ramp to those that the shader reads it in: how far
/// along it is, or a circle or a diamond with the radius one, or directions.
fn ramp(ramp: &Ramp, color: &mut [f32; 4], first: &mut StopData) -> (u32, Place) {
    // A ramp without a length is past its end everywhere.
    let over = Place {
        across: [0., 0., 2.],
        down: [0.; 3],
    };
    let around = |center: [f32; 2], radii: [f32; 2]| {
        let [x, y] = center.map(f64::from);
        let [rx, ry] = radii.map(f64::from);
        Place {
            across: [1. / rx, 0., -x / rx],
            down: [0., 1. / ry, -y / ry],
        }
    };
    match *ramp {
        Ramp::Linear { from, to } => {
            let [from, to] = [from, to].map(|point| point.map(f64::from));
            let [x, y] = [to[0] - from[0], to[1] - from[1]];
            let square = x * x + y * y;
            if square == 0. {
                return (LINEAR, over);
            }
            let start = (from[0] * x + from[1] * y) / square;
            let across = [x / square, y / square, -start];
            (LINEAR, Place { across, ..over })
        }
        Ramp::TwoCircle {
            focus,
            center,
            start_radius,
            radius,
        } => {
            // Take differences before normalizing or rounding. Two
            // tangent circles must stay tangent, but a nonzero quadratic
            // can be much smaller than one shader precision unit.
            let unit = match radius.abs().max(start_radius.abs()) {
                0. => 1.,
                v => v,
            };
            let scale = f64::from(unit);
            let [x, y] = [0, 1].map(|i| f64::from(center[i]) - f64::from(focus[i]));
            let change = f64::from(radius) - f64::from(start_radius);
            color[0] = (x / scale) as f32;
            color[1] = (y / scale) as f32;
            first.start_radius = start_radius / unit;
            first.change = (change / scale) as f32;
            first.quadratic = ((x * x + y * y - change * change) / (scale * scale)) as f32;
            (TWO_CIRCLE, around(focus, [unit; 2]))
        }
        Ramp::Radial { radius: 0., .. } => (LINEAR, over),
        Ramp::Radial { center, radius } => (RADIAL, around(center, [radius; 2])),
        Ramp::Sweep { center } => (SWEEP, around(center, [1.; 2])),
        Ramp::Diamond { radii, .. } if radii.contains(&0.) => (LINEAR, over),
        Ramp::Diamond { center, radii } => (DIAMOND, around(center, radii)),
    }
}
