//! Turns the steps of a plan into triangles with coats on them, and gathers
//! them into few draws.
mod coat;
pub(crate) mod pipelines;

use crate::pixels::{hides, may_show};
use crate::{
    edge::within,
    plan::{
        Coat, Draw, Form, Lay, Plan, Step,
        layout::Stored,
        nodes::cut,
        order::{Run, Spot},
    },
    sheet::SPARED,
    split::Line,
    textures::Textures,
};
use coat::{CoatData, StopData};
use nothing_picture::{Blend, Bounds, Mesh, Place};
use pipelines::{Mix, Pipeline};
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
    pub(crate) pipeline: Pipeline,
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
    stills: &'a [Stored],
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
    /// How many corners the window can show, and how many it shows so far.
    most: usize,
    shown: usize,
}

/// The image that is painted.
#[derive(Clone, Copy)]
struct On {
    image: usize,
    /// What lies outside of it shows nowhere.
    area: Bounds,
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
    /// If the window shows more than `most` corners, the rest is left out.
    pub(crate) fn new(
        plan: &'a Plan<'a>,
        images: &'a [Spot],
        stills: &'a [Stored],
        textures: &'a mut Textures,
        most: usize,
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
            most,
            shown: 0,
        }
    }

    /// Whether the window shows so much that something was left out.
    pub(crate) fn is_crowded(&self) -> bool {
        self.shown > self.most
    }

    /// How many corners some calls draw.
    pub(crate) fn corners_of(&self, calls: &Range<usize>) -> usize {
        let calls = &self.calls[calls.clone()];
        calls.iter().map(|call| call.corners.len()).sum()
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
            // What a blur reads can reach far past the window. A smaller window
            // would need nearly as much of it, so it doesn't count.
            let window = self.plan.stills[0].block.size;
            let sides = about.block.size.into_iter().zip(window);
            let counts = sides.into_iter().all(|(side, shown)| side <= 2 * shown);
            for step in masks.chain(&about.steps[steps.clone()]) {
                if self.is_crowded() {
                    break;
                }
                let before = self.corners.len();
                self.step(&on, step);
                if counts {
                    self.shown += self.corners.len() - before;
                }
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
            pipeline: Pipeline::Spare,
            masks: SPARED,
            source: Source::Split,
            share: Share::All,
        });
    }

    fn step(&mut self, on: &On, step: &Step<'a>) {
        let (form, cut, pipeline, masks) = match step {
            Step::Draw(draw) => return self.draw(on, draw),
            Step::Mask { form, cut, depth } => (form, cut, Pipeline::Mask, *depth),
            Step::Unmask { cut, depth } => (&Form::All, cut, Pipeline::Unmask, *depth),
        };
        let corners = self.cover(on, form, cut, 0);
        self.call(Call {
            corners,
            pipeline,
            masks,
            source: Source::Nothing,
            share: Share::All,
        });
    }

    fn call(&mut self, call: Call) {
        if call.corners.is_empty() {
            return;
        }
        // Two steps of a draw are never the same, so they stay apart, and the
        // next draw starts with the first one again.
        if let Some(last) = self.calls[self.first..].last_mut()
            && last.corners.end == call.corners.start
            && (last.pipeline, last.masks, last.source, last.share)
                == (call.pipeline, call.masks, call.source, call.share)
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
        let Some((colored, source, mut share)) = self.coat(on, draw, &mut data) else {
            return;
        };
        if let Lay::Rest(Some(weight)) = &draw.lay {
            share = self.weight(on, weight, &mut data);
        }
        if let Some(tone) = &draw.tone {
            share = self.tone(on, tone, &mut data);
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
                pipeline: Pipeline::Paint {
                    colored,
                    weighed: share != Share::All,
                    mix,
                },
                masks: draw.depth,
                source,
                share,
            });
        }
    }

    /// Cover a form with triangles.
    fn cover(&mut self, on: &On, form: &Form<'_>, cut_at: &Bounds, coat: u32) -> Range<u32> {
        let first = self.corners.len() as u32;
        let area = cut_at.within(on.area).moved(on.move_by());
        let hides = match form {
            Form::Shape(shape, place) => hides(place, &cut(shape).bounds),
            Form::Mesh(mesh, place) => hides(place, &mesh.bounds()),
            Form::Box(..) | Form::All => false,
        };
        if !area.is_empty() && !hides {
            self.ends(on, &area);
            match form {
                Form::Shape(shape, place) => {
                    let place = place.moved(on.move_by());
                    let shape = cut(shape);
                    let near = near(&place, &area, shape.astray());
                    let astray = shape.astray() * place.stretch();
                    for line in shape.lines().filter(|line| may_show(&near, line)) {
                        let line = line.map(|end| place.at(end.map(f64::from)));
                        self.line(on, line, &area, astray);
                    }
                    let (triangles, _) = shape.corners.as_chunks::<3>();
                    let moved =
                        |corners: &[[f32; 2]; 3]| corners.map(|at| place.at(at.map(f64::from)));
                    if area.holds(&place.around(&shape.bounds)) {
                        for corners in triangles {
                            self.triangle(moved(corners), coat);
                        }
                    } else {
                        for corners in triangles.iter().filter(|it| may_show(&near, *it)) {
                            let part = |part| self.triangle(part, coat);
                            within(moved(corners), &area, part);
                        }
                    }
                }
                Form::Mesh(mesh, place) => {
                    let place = place.moved(on.move_by());
                    for corners in mesh.grid().triangles() {
                        let corners = corners.map(|corner| place.at(mesh.points()[corner]));
                        self.around(on, &corners, &area);
                        within(corners, &area, |part| self.triangle(part, coat));
                    }
                }
                Form::Box(bounds, place) => {
                    let place = place.moved(on.move_by());
                    let corners = bounds.corners();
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
    fn ends(&mut self, on: &On, area: &Bounds) {
        let [a, b, c, d] = area.corners();
        for (ends, along) in [([a, b], 1), ([b, c], 0), ([c, d], 1), ([d, a], 0)] {
            if ends[0][along].fract() != 0. {
                self.line(on, ends, area, 0.);
            }
        }
    }

    /// The lines around a form with straight sides.
    fn around(&mut self, on: &On, corners: &[[f64; 2]], area: &Bounds) {
        let next = corners.iter().cycle().skip(1);
        for (&from, &to) in corners.iter().zip(next) {
            self.line(on, [from, to], area, 0.);
        }
    }

    fn line(&mut self, on: &On, ends: [[f64; 2]; 2], area: &Bounds, astray: f64) {
        let by = on.onto.map(|by| by as f32);
        self.lines
            .extend(Line::within(ends, area, astray).map(|line| line.moved(by)));
    }

    fn quad(&mut self, [a, b, c, d]: [[f64; 2]; 4], area: &Bounds, coat: u32) {
        for corners in [[a, b, c], [a, c, d]] {
            within(corners, area, |part| self.triangle(part, coat));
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
        place: &Place,
        cut_at: &Bounds,
        coat: CoatData,
    ) -> Range<u32> {
        let first = self.corners.len() as u32;
        let area = cut_at.within(on.area).moved(on.move_by());
        if area.is_empty() || hides(place, &mesh.bounds()) {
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
                within(there, &area, |part| self.triangle(part, index));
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

/// Where a shape at a place may show in an area, in the shape's units. A small
/// window shows little of a large shape, and what is not even near can be left
/// out before it is moved. `astray` is how far its triangles may stray.
fn near(place: &Place, area: &Bounds, astray: f64) -> Bounds {
    let near = place.back().map(|back| back.around(area));
    near.map_or(Bounds::EVERYWHERE, |near| {
        let [width, height] = [0, 1].map(|axis| near.max[axis] - near.min[axis]);
        // The way back isn't exact.
        near.wider(width.max(height) / 16. + astray)
    })
}

/// From how far along two sides of a triangle a point is to where it is.
fn sides([a, b, c]: [[f64; 2]; 3]) -> Place {
    let row = |axis: usize| [b[axis] - a[axis], c[axis] - a[axis], a[axis]];
    Place {
        across: row(0),
        down: row(1),
    }
}

/// Whether the corners of a triangle lie on one line.
fn is_flat([[x, y], [bx, by], [cx, cy]]: [[f64; 2]; 3]) -> bool {
    (bx - x) * (cy - y) == (by - y) * (cx - x)
}
