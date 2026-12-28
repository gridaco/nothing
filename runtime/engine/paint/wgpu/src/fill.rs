//! Turns the steps of a plan into triangles with coats on them, and gathers
//! them into few draws.
mod coat;
pub(crate) mod pipelines;

use crate::pixels::{hides, may_show};
use crate::{
    cut::Cut,
    edge::within,
    mark::{Laid, bytes},
    plan::{
        Coat, Draw, Form, Lay, Plan, Step,
        layout::Stored,
        nodes::cut,
        order::{Run, Spot},
    },
    pool::PATIENCE,
    sheet::SPARED,
    split::Line,
    textures::Textures,
};
pub(crate) use coat::{CoatData, StopData};
use nothing_picture::{Blend, Bounds, Mesh, Outline, Place};
use pipelines::{Mix, Pipeline};
use std::ops::Range;

/// Where triangles have a corner, in pixels of their tile.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Corner {
    pub(crate) at: [f32; 2],
    pub(crate) coat: u32,
    /// Of 0 to 1. A sample is only painted by what is nearer than all before.
    pub(crate) depth: f32,
}

impl Corner {
    fn new(at: [f64; 2], coat: u32, depth: f32) -> Self {
        let at = at.map(|number| number as f32);
        Self { at, coat, depth }
    }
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
    /// The backdrop read by an artistic blend.
    Below,
}

/// How much nearer than the last one each step of a draw is. It is the same in
/// `fill.wgsl`.
const NEARER: f32 = 1. / (1 << 23) as f32;

/// Triangles that are drawn at once.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Call {
    pub(crate) triangles: Range<u32>,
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

/// The long lists that a window is painted from. The next one fills them again.
#[derive(Default)]
pub(crate) struct Lists {
    pub(crate) corners: Vec<Corner>,
    /// The numbers of the corners of each triangle.
    pub(crate) triangles: Vec<[u32; 3]>,
    /// Where all that is painted begins and ends, in pixels of the texture that
    /// a batch finishes.
    pub(crate) lines: Vec<Line>,
    /// What lays the brush marks.
    pub(crate) marks: Laid,
    /// How many windows were painted since one needed most of their room.
    waits: u32,
}

/// The lists go if they have room for more bytes than this.
const ROOM: usize = 64 << 20;

impl Lists {
    /// The same lists for the next window. If nobody needs so much room any
    /// more, they go.
    pub(crate) fn again(mut self) -> Self {
        let each = [
            bytes(&self.corners),
            bytes(&self.triangles),
            bytes(&self.lines),
            self.marks.bytes(),
        ];
        let [used, room] = [0, 1].map(|at| each.iter().map(|bytes| bytes[at]).sum::<usize>());
        self.waits = if used * 4 < room { self.waits + 1 } else { 0 };
        if room > ROOM || self.waits > PATIENCE {
            return Self::default();
        }
        self.corners.clear();
        self.triangles.clear();
        self.lines.clear();
        self.marks.clear();
        self
    }
}

/// Collects the triangles of all runs.
pub(crate) struct Fill<'a> {
    plan: &'a Plan<'a>,
    /// Where each image is on its sheet.
    images: &'a [Spot],
    stills: &'a [Stored],
    textures: &'a mut Textures,
    pub(crate) lists: Lists,
    pub(crate) coats: Vec<CoatData>,
    pub(crate) stops: Vec<StopData>,
    pub(crate) calls: Vec<Call>,
    /// Where the calls of this run start.
    first: usize,
    /// How many draws this run has so far.
    draws: u32,
    /// How many triangles the window can show, and how many it shows so far.
    most: usize,
    shown: usize,
    /// A crisp span limit applies even in a blur source outside the tally.
    truncated: bool,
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

    /// The same for what is drawn on the texture that the batch finishes.
    fn onto(&self) -> [f32; 2] {
        self.onto.map(|by| by as f32)
    }
}

impl<'a> Fill<'a> {
    /// If the window shows more than `most` triangles, the rest is left out.
    pub(crate) fn new(
        plan: &'a Plan<'a>,
        images: &'a [Spot],
        stills: &'a [Stored],
        textures: &'a mut Textures,
        lists: Lists,
        most: usize,
    ) -> Self {
        Self {
            plan,
            images,
            stills,
            textures,
            lists,
            // Masks have no color, but every corner names a coat.
            coats: vec![CoatData::default()],
            stops: Vec::new(),
            calls: Vec::new(),
            first: 0,
            draws: 0,
            most,
            shown: 0,
            truncated: false,
        }
    }

    /// Whether the window shows so much that something was left out.
    pub(crate) fn is_crowded(&self) -> bool {
        self.truncated || self.shown > self.most
    }

    /// How many triangles some calls draw.
    pub(crate) fn triangles_of(&self, calls: &Range<usize>) -> usize {
        let calls = &self.calls[calls.clone()];
        calls.iter().map(|call| call.triangles.len()).sum()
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
                let before = self.lists.triangles.len();
                self.step(&on, step);
                if counts {
                    self.shown += self.lists.triangles.len() - before;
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
        let first = self.lists.triangles.len() as u32;
        let area = on.area.moved(on.move_by());
        self.quad(area.corners(), &area, self.coats.len() as u32);
        self.coats.push(CoatData {
            from_corner: on.onto,
            ..CoatData::default()
        });
        self.call(Call {
            triangles: first..self.lists.triangles.len() as u32,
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
        let triangles = self.cover(on, form, cut, 0);
        self.call(Call {
            triangles,
            pipeline,
            masks,
            source: Source::Nothing,
            share: Share::All,
        });
    }

    fn call(&mut self, call: Call) {
        if call.triangles.is_empty() {
            return;
        }
        // Two steps of a draw are never the same, so they stay apart, and the
        // next draw starts with the first one again.
        if let Some(last) = self.calls[self.first..].last_mut()
            && last.triangles.end == call.triangles.start
            && (last.pipeline, last.masks, last.source, last.share)
                == (call.pipeline, call.masks, call.source, call.share)
        {
            last.triangles.end = call.triangles.end;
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
        let triangles = match (&draw.form, draw.coat) {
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
            Lay::Replace | Lay::Mix(_) => &[Mix::Replace],
            Lay::Blend(_) => unreachable!("a blend that needs the backdrop has its own image"),
            Lay::Keep => &[Mix::Keep],
            Lay::Rest(_) => &[Mix::Rest, Mix::RestAlpha],
        };
        for &mix in mixes {
            self.call(Call {
                triangles: triangles.clone(),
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
        let first = self.lists.triangles.len() as u32;
        let area = cut_at.within(on.area).moved(on.move_by());
        let hides = match form {
            Form::Shape(shape, place) => hides(place, &cut(shape).bounds),
            Form::Mesh(mesh, place) => hides(place, &mesh.bounds()),
            Form::Crisp(..) | Form::Box(..) | Form::All => false,
        };
        if !area.is_empty() && !hides {
            self.around(on, &area.corners(), &area);
            match form {
                Form::Crisp(shape, place) => {
                    self.crisp(cut(shape), &place.moved(on.move_by()), &area, coat);
                }
                Form::Shape(shape, place) => {
                    let place = place.moved(on.move_by());
                    let shape = cut(shape);
                    let around = [shape.around, shape.bounds].map(|bounds| place.around(&bounds));
                    if around.iter().all(|around| area.holds(around)) {
                        self.whole(on, shape, &place, coat);
                    } else {
                        self.part(on, shape, &place, &area, coat);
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
        first..self.lists.triangles.len() as u32
    }

    /// A triangle covers a run of pixel centers on each row. Make those
    /// runs into whole-pixel quads. Neighboring triangles round the same
    /// intersection the same way. A fractional clip still splits the pixel.
    fn crisp(&mut self, shape: &Cut, place: &Place, area: &Bounds, coat: u32) {
        // Centers on an edge belong to the span ending there.
        let snap = |x: f64| (x + 0.5 + Outline::CRISP_TOLERANCE).floor();
        let start = self.lists.triangles.len();
        for corners in shape.triangles() {
            let mut points = corners.map(|p| place.at(p.map(f64::from)));
            points.sort_by(|a, b| a[1].total_cmp(&b[1]));
            let [a, b, c] = points;
            let first = snap(a[1]).max(area.min[1].floor()) as i32;
            let end = snap(c[1]).min(area.max[1].ceil()) as i32;
            for y in first..end {
                let center = f64::from(y) + 0.5;
                let cross = |from: [f64; 2], to: [f64; 2]| {
                    snap(from[0] + (center - from[1]) / (to[1] - from[1]) * (to[0] - from[0]))
                };
                let x = cross(a, c);
                let z = if center <= b[1] + Outline::CRISP_TOLERANCE {
                    cross(a, b)
                } else {
                    cross(b, c)
                };
                if x != z {
                    let row = Bounds {
                        min: [x.min(z), f64::from(y)],
                        max: [x.max(z), f64::from(y + 1)],
                    };
                    self.quad(row.corners(), area, coat);
                }
                if self.lists.triangles.len() - start > self.most {
                    self.truncated = true;
                    return;
                }
            }
        }
    }

    /// Cover a shape that lies in the area as a whole.
    fn whole(&mut self, on: &On, shape: &Cut, place: &Place, coat: u32) {
        let (by, astray) = (on.onto(), shape.astray() * place.stretch());
        let mut line = |ends| {
            let line = Line::new(ends, astray);
            self.lists.lines.extend(line.map(|line| line.moved(by)));
        };
        for points in shape.chains() {
            let mut points = points.iter().map(|at| place.at(at.map(f64::from)));
            let Some(first) = points.next() else {
                continue;
            };
            let last = points.fold(first, |from, to| {
                line([from, to]);
                to
            });
            line([last, first]);
        }
        let (first, depth) = (self.lists.corners.len() as u32, self.depth());
        self.lists.corners.extend(shape.corners.iter().map(|at| {
            let at = place.at(at.map(f64::from));
            Corner::new(at, coat, depth)
        }));
        let numbers = shape.triangles.iter();
        self.lists
            .triangles
            .extend(numbers.map(|corners| corners.map(|corner| first + corner)));
    }

    /// Cover what lies in an area of a shape.
    fn part(&mut self, on: &On, shape: &Cut, place: &Place, area: &Bounds, coat: u32) {
        let near = near(place, area, shape.astray());
        let astray = shape.astray() * place.stretch();
        for line in shape.lines().filter(|line| may_show(&near, line)) {
            let line = line.map(|end| place.at(end.map(f64::from)));
            self.line(on, line, area, astray);
        }
        for corners in shape.triangles().filter(|it| may_show(&near, it)) {
            let corners = corners.map(|at| place.at(at.map(f64::from)));
            within(corners, area, |part| self.triangle(part, coat));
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
        self.lists
            .lines
            .extend(Line::within(ends, area, astray).map(|line| line.moved(on.onto())));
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
        let (first, depth) = (self.lists.corners.len() as u32, self.depth());
        self.lists
            .corners
            .extend(corners.map(|at| Corner::new(at, coat, depth)));
        self.lists.triangles.push([first, first + 1, first + 2]);
    }

    /// How near all triangles of a draw are.
    fn depth(&self) -> f32 {
        // Some draws take two steps.
        1. - (2 * self.draws) as f32 * NEARER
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
        let first = self.lists.triangles.len() as u32;
        let area = cut_at.within(on.area).moved(on.move_by());
        if area.is_empty() || hides(place, &mesh.bounds()) {
            return first..first;
        }
        let place = place.moved(on.move_by());
        self.around(on, &area.corners(), &area);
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
                let before = self.lists.triangles.len();
                within(there, &area, |part| self.triangle(part, index));
                if self.lists.triangles.len() > before {
                    self.coats.push(CoatData {
                        across: units.across.map(|number| number as f32),
                        down: units.down.map(|number| number as f32),
                        ..coat
                    });
                }
            }
        }
        first..self.lists.triangles.len() as u32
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

#[cfg(test)]
mod tests {
    use super::*;

    fn with(mut lists: Lists, triangles: usize) -> Lists {
        lists.triangles.extend((0..triangles).map(|_| [0, 1, 2]));
        lists.marks.triangles.push([0, 1, 2]);
        lists
    }

    #[test]
    fn the_next_window_fills_the_same_lists() {
        let mut lists = with(Lists::default(), 10_000).again();
        let room = lists.triangles.capacity();
        // As long as one in a while needs the room, it stays.
        for _ in 0..3 {
            for _ in 0..PATIENCE {
                lists = with(lists, 100).again();
                assert!(lists.triangles.is_empty() && lists.marks.triangles.is_empty());
                assert_eq!(lists.triangles.capacity(), room);
            }
            lists = with(lists, 9_000).again();
        }
        for _ in 0..=PATIENCE {
            assert_eq!(lists.triangles.capacity(), room);
            lists = with(lists, 100).again();
        }
        assert_eq!(lists.triangles.capacity(), 0);
    }

    #[test]
    fn lists_with_too_much_room_go_at_once() {
        let mut lists = Lists::default();
        lists.lines.reserve(ROOM / size_of::<Line>() + 1);
        assert_eq!(lists.again().lines.capacity(), 0);
        let mut lists = Lists::default();
        let triangles = ROOM / size_of::<[u32; 3]>() + 1;
        lists.marks.triangles.reserve(triangles);
        assert_eq!(lists.again().marks.bytes(), [0; 2]);
    }
}
