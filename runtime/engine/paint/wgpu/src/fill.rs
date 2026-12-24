//! Turns the steps of a plan into triangles with coats on them, and gathers
//! them into few draws.
pub(crate) mod brush;
mod edge;

use crate::{
    pixels::{Area, ToPixels},
    plan::{
        Coat, Draw, Form, Lay, Plan, Step, Weight,
        layout::Place,
        nodes::cut,
        order::{Run, Spot},
    },
    split::Line,
    textures::Textures,
};
use brush::{Brush, Color as Colored, Mix, SPARED};
use nothing_picture::{Blend, Color, Gradient, Mesh, Pixels, Ramp, Reading};
use std::ops::Range;

/// One corner of a triangle, in pixels of its tile.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Corner {
    pub(crate) at: [f32; 2],
    pub(crate) coat: u32,
    /// Of 0 to 1. A sample is only painted by what is nearer than all before.
    pub(crate) depth: f32,
}

/// The same as `Coat` in `fill.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct CoatData {
    across: [f32; 3],
    how: u32,
    down: [f32; 3],
    unused: f32,
    color: [f32; 4],
    from_corner: [i32; 2],
    tone_corner: [i32; 2],
}

const LINEAR: u32 = 0;
const RADIAL: u32 = 1;
const SWEEP: u32 = 2;
const DIAMOND: u32 = 3;
const INVERTED: u32 = 4;
const BRIGHTNESS: u32 = 8;

/// The same as `Stop` in `fill.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct StopData {
    color: [f32; 4],
    at: f32,
    unused: [f32; 3],
}

/// The texture that a coat reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Nothing,
    /// Counts the pixels that [`Textures`] holds.
    Pixels(usize),
    /// Counts the textures with finished pixels.
    Still(usize),
    /// The next sheet, with the images that this one shows.
    Shown,
    /// The sheet before, with the images that show this one.
    Below,
    /// What says which pixels are split.
    Split,
}

/// What says how much of a coat shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Share {
    All,
    /// A texture with finished pixels.
    Tone(usize),
    /// An image on the next sheet.
    Weight,
}

/// How much nearer than the last one each step of a draw is. It is the same in
/// `fill.wgsl`.
const NEARER: f32 = 1. / (1 << 23) as f32;

/// Triangles that are drawn at once.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Call {
    pub(crate) corners: Range<u32>,
    pub(crate) brush: Brush,
    /// How many masks are around them, or what a sample is told.
    pub(crate) masks: u32,
    pub(crate) source: Source,
    pub(crate) share: Share,
}

impl Call {
    /// The textures with finished pixels that it reads.
    pub(crate) fn reads(&self) -> impl Iterator<Item = usize> {
        let source = match self.source {
            Source::Still(texture) => Some(texture),
            _ => None,
        };
        let share = match self.share {
            Share::Tone(texture) => Some(texture),
            _ => None,
        };
        source.into_iter().chain(share)
    }
}

/// Collects the triangles of all runs.
pub(crate) struct Fill<'a> {
    plan: &'a Plan<'a>,
    /// Where each image is on its sheet.
    images: &'a [Spot],
    stills: &'a [Place],
    textures: &'a mut Textures,
    pub(crate) corners: Vec<Corner>,
    pub(crate) coats: Vec<CoatData>,
    pub(crate) stops: Vec<StopData>,
    /// Where all that is painted begins and ends, in pixels of the texture that
    /// a batch finishes.
    pub(crate) lines: Vec<Line>,
    pub(crate) calls: Vec<Call>,
    /// Where the calls of this run start.
    first: usize,
    /// How many draws this run has so far.
    draws: u32,
}

/// The image that is painted.
#[derive(Clone, Copy)]
struct On {
    image: usize,
    /// What lies outside of it shows nowhere.
    area: Area,
    /// From pixels of the picture to those of the tile.
    by: [i32; 2],
    /// From there to those of the texture that the batch finishes.
    onto: [i32; 2],
}

impl On {
    fn move_by(&self) -> [f64; 2] {
        self.by.map(f64::from)
    }
}

impl<'a> Fill<'a> {
    pub(crate) fn new(
        plan: &'a Plan<'a>,
        images: &'a [Spot],
        stills: &'a [Place],
        textures: &'a mut Textures,
    ) -> Self {
        Self {
            plan,
            images,
            stills,
            textures,
            corners: Vec::new(),
            // Masks have no color, but every corner names a coat.
            coats: vec![CoatData::default()],
            stops: Vec::new(),
            lines: Vec::new(),
            calls: Vec::new(),
            first: 0,
            draws: 0,
        }
    }

    /// The draws of one run.
    pub(crate) fn run(&mut self, run: &Run) -> Range<usize> {
        self.first = self.calls.len();
        self.draws = 0;
        for (image, _) in &run.parts {
            self.spare(&self.on(*image));
        }
        for (image, steps) in &run.parts {
            let about = &self.plan.images[*image];
            let on = self.on(*image);
            // A sheet that is painted further has forgotten its masks.
            let mut masks = Vec::new();
            for step in &about.steps[..steps.start] {
                match step {
                    Step::Mask { depth, .. } => masks.push((*depth, step)),
                    Step::Unmask { depth, .. } => masks.retain(|(other, _)| other < depth),
                    Step::Draw(_) => {}
                }
            }
            let masks = masks.into_iter().map(|(_, step)| step);
            for step in masks.chain(&about.steps[steps.clone()]) {
                self.step(&on, step);
            }
        }
        self.first..self.calls.len()
    }

    fn on(&self, image: usize) -> On {
        let by = |image: usize| {
            let (at, min) = (self.images[image].at, self.plan.images[image].block.min);
            [0, 1].map(|axis| at[axis] as i32 - min[axis])
        };
        let (here, root) = (by(image), by(self.images[image].root));
        On {
            image,
            area: self.plan.images[image].block.area(),
            by: here,
            onto: [0, 1].map(|axis| root[axis] - here[axis]),
        }
    }

    /// Paint nothing on the pixels of an image that no line splits.
    fn spare(&mut self, on: &On) {
        let first = self.corners.len() as u32;
        let area = on.area.moved(on.move_by());
        self.quad(area.corners(), &area, self.coats.len() as u32);
        self.coats.push(CoatData {
            from_corner: on.onto,
            ..CoatData::default()
        });
        self.call(Call {
            corners: first..self.corners.len() as u32,
            brush: Brush::Spare,
            masks: SPARED,
            source: Source::Split,
            share: Share::All,
        });
    }

    fn step(&mut self, on: &On, step: &Step<'a>) {
        let (form, cut, brush, masks) = match step {
            Step::Draw(draw) => return self.draw(on, draw),
            Step::Mask { form, cut, depth } => (form, cut, Brush::Mask, *depth),
            Step::Unmask { cut, depth } => (&Form::All, cut, Brush::Unmask, *depth),
        };
        let corners = self.cover(on, form, cut, 0);
        self.call(Call {
            corners,
            brush,
            masks,
            source: Source::Nothing,
            share: Share::All,
        });
    }

    fn call(&mut self, call: Call) {
        if call.corners.is_empty() {
            return;
        }
        if let Some(last) = self.calls[self.first..].last_mut()
            && last.brush.goes_on()
            && last.corners.end == call.corners.start
            && (last.brush, last.masks, last.source, last.share)
                == (call.brush, call.masks, call.source, call.share)
        {
            last.corners.end = call.corners.end;
        } else {
            self.calls.push(call);
        }
    }

    fn draw(&mut self, on: &On, draw: &Draw<'a>) {
        let mut data = CoatData {
            color: [0., 0., 0., draw.fade],
            ..CoatData::default()
        };
        let Some((color, source, mut share)) = self.coat(on, draw, &mut data) else {
            return;
        };
        if let Lay::Rest(Some(weight)) = &draw.lay {
            self.weight(on, weight, &mut data);
            share = Share::Weight;
        }
        if let Some(tone) = draw.tone {
            share = Share::Tone(self.stills[tone.still].texture);
            data.tone_corner = self.in_still(on, tone.still);
            data.how |= if tone.inverted { INVERTED } else { 0 };
        }
        self.draws += 1;
        let corners = match (&draw.form, draw.coat) {
            (Form::Mesh(mesh, place), Coat::Bent(_)) => self.bend(on, mesh, place, &draw.cut, data),
            (form, _) => {
                let coat = self.coats.len() as u32;
                self.coats.push(data);
                self.cover(on, form, &draw.cut, coat)
            }
        };
        let mixes = match draw.lay {
            Lay::Blend(Blend::Normal) => &[Mix::Over][..],
            Lay::Blend(Blend::Screen) => &[Mix::Screen],
            Lay::Blend(Blend::Multiply) => &[Mix::Darken, Mix::Under],
            Lay::Replace => &[Mix::Replace],
            Lay::Keep => &[Mix::Keep],
            Lay::Rest(_) => &[Mix::Rest, Mix::RestAlpha],
        };
        for &mix in mixes {
            self.call(Call {
                corners: corners.clone(),
                brush: Brush::Paint {
                    color,
                    weighed: share != Share::All,
                    mix,
                },
                masks: draw.depth,
                source,
                share,
            });
        }
    }

    /// What a coat reads. `None` if it is squeezed to a line, so that nothing
    /// of it shows.
    fn coat(
        &mut self,
        on: &On,
        draw: &Draw<'a>,
        data: &mut CoatData,
    ) -> Option<(Colored, Source, Share)> {
        let mut units = |place: ToPixels| {
            [data.across, data.down] =
                [place.across, place.down].map(|row| row.map(|number| number as f32));
        };
        Some(match draw.coat {
            Coat::Color(color) => {
                data.color = weighed(&color, draw.fade);
                (Colored::Plain, Source::Nothing, Share::All)
            }
            Coat::Gradient(gradient, place) => {
                let back = place.moved(on.move_by()).back()?;
                let (how, ramp) = ramp(&gradient.ramp);
                units(ramp.after(&back));
                data.how = how;
                data.from_corner = self.stops(gradient);
                (Colored::Gradient, Source::Nothing, Share::All)
            }
            Coat::Pixels(pixels, place) => {
                units(place.moved(on.move_by()).back()?);
                (Colored::Pixels, self.pixels(pixels), Share::All)
            }
            Coat::Bent(pixels) => (Colored::Pixels, self.pixels(pixels), Share::All),
            Coat::Still(still) => {
                data.from_corner = self.in_still(on, still);
                let texture = self.stills[still].texture;
                (Colored::Still, Source::Still(texture), Share::All)
            }
            Coat::Image(image) => {
                data.from_corner = self.in_image(on, image);
                (Colored::Image, Source::Shown, Share::All)
            }
            Coat::Weight(weight) => {
                self.weight(on, &weight, data);
                (Colored::Weight, Source::Nothing, Share::Weight)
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

    fn weight(&self, on: &On, weight: &Weight, data: &mut CoatData) {
        data.tone_corner = self.in_image(on, weight.image);
        if weight.inverted {
            data.how |= INVERTED;
        }
        if weight.reading == Reading::Brightness {
            data.how |= BRIGHTNESS;
        }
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
                unused: [0.; 3],
            }));
        [first as i32, gradient.stops.len() as i32]
    }

    /// Cover a form with triangles.
    fn cover(&mut self, on: &On, form: &Form<'_>, cut_at: &Area, coat: u32) -> Range<u32> {
        let first = self.corners.len() as u32;
        let area = cut_at.within(on.area).moved(on.move_by());
        if !area.is_empty() {
            self.ends(on, &area);
            match form {
                Form::Shape(shape, place) => {
                    let place = place.moved(on.move_by());
                    let shape = cut(shape);
                    let astray = shape.astray() * place.stretch();
                    for line in shape.lines() {
                        let line = line.map(|end| place.at(end.map(f64::from)));
                        self.line(on, line, &area, astray);
                    }
                    let (triangles, _) = shape.corners.as_chunks::<3>();
                    let triangles = triangles
                        .iter()
                        .map(|corners| corners.map(|corner| place.at(corner.map(f64::from))));
                    if area.holds(&place.area(&shape.bounds)) {
                        for corners in triangles {
                            self.triangle(corners, coat);
                        }
                    } else {
                        for corners in triangles {
                            edge::within(corners, &area, |part| self.triangle(part, coat));
                        }
                    }
                }
                Form::Mesh(mesh, place) => {
                    let place = place.moved(on.move_by());
                    for corners in mesh.grid().triangles() {
                        let corners = corners.map(|corner| place.at(mesh.points()[corner]));
                        self.around(on, &corners, &area);
                        edge::within(corners, &area, |part| self.triangle(part, coat));
                    }
                }
                Form::Box(bounds, place) => {
                    let place = place.moved(on.move_by());
                    let corners = Area::from(*bounds).corners();
                    let corners = corners.map(|corner| place.at(corner));
                    self.around(on, &corners, &area);
                    self.quad(corners, &area, coat);
                }
                Form::All => self.quad(area.corners(), &area, coat),
            }
        }
        first..self.corners.len() as u32
    }

    /// The edges of an area, where they stand between two pixels.
    fn ends(&mut self, on: &On, area: &Area) {
        let [a, b, c, d] = area.corners();
        for (ends, along) in [([a, b], 1), ([b, c], 0), ([c, d], 1), ([d, a], 0)] {
            if ends[0][along].fract() != 0. {
                self.line(on, ends, area, 0.);
            }
        }
    }

    /// The lines around a form with straight sides.
    fn around(&mut self, on: &On, corners: &[[f64; 2]], area: &Area) {
        let next = corners.iter().cycle().skip(1);
        for (&from, &to) in corners.iter().zip(next) {
            self.line(on, [from, to], area, 0.);
        }
    }

    fn line(&mut self, on: &On, ends: [[f64; 2]; 2], area: &Area, astray: f64) {
        let by = on.onto.map(|by| by as f32);
        self.lines
            .extend(Line::within(ends, area, astray).map(|line| line.moved(by)));
    }

    fn quad(&mut self, [a, b, c, d]: [[f64; 2]; 4], area: &Area, coat: u32) {
        for corners in [[a, b, c], [a, c, d]] {
            edge::within(corners, area, |part| self.triangle(part, coat));
        }
    }

    /// Triangles of one draw can lie on each other. Some sheets fold over
    /// themselves, and a band of a shape that is thinner than the device can
    /// tell may turn over. As all of them are equally near, only the first one
    /// paints a sample.
    fn triangle(&mut self, corners: [[f64; 2]; 3], coat: u32) {
        // Some draws take two steps.
        let depth = 1. - (2 * self.draws) as f32 * NEARER;
        self.corners.extend(corners.map(|at| Corner {
            at: at.map(|number| number as f32),
            coat,
            depth,
        }));
    }

    /// Bend an image over a mesh. Each triangle stretches it evenly, so each
    /// has a coat of its own.
    fn bend(
        &mut self,
        on: &On,
        mesh: &Mesh,
        place: &ToPixels,
        cut_at: &Area,
        coat: CoatData,
    ) -> Range<u32> {
        let first = self.corners.len() as u32;
        let area = cut_at.within(on.area).moved(on.move_by());
        if area.is_empty() {
            return first..first;
        }
        let place = place.moved(on.move_by());
        self.ends(on, &area);
        // The last triangle shows where the sheet folds over itself, so it is
        // drawn first.
        for corners in mesh.grid().triangles().iter().rev() {
            let points = corners.map(|corner| mesh.points()[corner]);
            let there = points.map(|point| place.at(point));
            self.around(on, &there, &area);
            let rest = corners.map(|corner| mesh.grid().rest()[corner]);
            if let Some(back) = sides(there).back().filter(|_| !is_flat(points)) {
                let units = sides(rest).after(&back);
                let index = self.coats.len() as u32;
                let before = self.corners.len();
                edge::within(there, &area, |part| self.triangle(part, index));
                if self.corners.len() > before {
                    self.coats.push(CoatData {
                        across: units.across.map(|number| number as f32),
                        down: units.down.map(|number| number as f32),
                        ..coat
                    });
                }
            }
        }
        first..self.corners.len() as u32
    }
}

/// From how far along two sides of a triangle a point is to where it is.
fn sides([a, b, c]: [[f64; 2]; 3]) -> ToPixels {
    let row = |axis: usize| [b[axis] - a[axis], c[axis] - a[axis], a[axis]];
    ToPixels {
        across: row(0),
        down: row(1),
    }
}

/// Whether the corners of a triangle lie on one line.
fn is_flat([[x, y], [bx, by], [cx, cy]]: [[f64; 2]; 3]) -> bool {
    (bx - x) * (cy - y) == (by - y) * (cx - x)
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

/// From the units of a ramp to those that the shader reads it in: how far
/// along it is, or a circle or a diamond with the radius one, or directions.
fn ramp(ramp: &Ramp) -> (u32, ToPixels) {
    // A ramp without a length is past its end everywhere.
    let over = ToPixels {
        across: [0., 0., 2.],
        down: [0.; 3],
    };
    let around = |center: [f32; 2], radii: [f32; 2]| {
        let [x, y] = center.map(f64::from);
        let [rx, ry] = radii.map(f64::from);
        ToPixels {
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
            (LINEAR, ToPixels { across, ..over })
        }
        Ramp::Radial { radius: 0., .. } => (LINEAR, over),
        Ramp::Radial { center, radius } => (RADIAL, around(center, [radius; 2])),
        Ramp::Sweep { center } => (SWEEP, around(center, [1.; 2])),
        Ramp::Diamond { radii, .. } if radii.contains(&0.) => (LINEAR, over),
        Ramp::Diamond { center, radii } => (DIAMOND, around(center, radii)),
    }
}
