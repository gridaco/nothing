//! Which squares of a window hold something.
//!
//! What an app shows around a film is mostly thin lines with nothing between
//! them. So a window is cut into squares, and only those are painted that
//! something reaches.
use nothing_picture::{Curve, Drawing, Group, Items, Kind, Outline, Place, Point, Shape, Standing};
use std::ops::Range;

/// How many pixels each side of a square has.
pub(super) const SIDE: u32 = 64;

/// A thing may show so many pixels away from the lines that are followed here:
/// one for its smooth edge, and one because a curve is followed in lines.
const ASTRAY: f64 = 2.;

/// A square of a window, and what reaches it.
pub(super) struct Square<'a> {
    /// Where it begins in the window, in pixels.
    pub(super) corner: [u32; 2],
    pub(super) things: Vec<Standing<'a>>,
    /// Whether something may begin or end within a pixel.
    pub(super) is_split: bool,
}

/// The squares that something reaches, row by row. The window begins at
/// `origin` and has `size` pixels, and one unit is a pixel.
pub(super) fn reached<'a>(items: &'a Items, origin: Point, size: [u32; 2]) -> Vec<Square<'a>> {
    let counts = size.map(|side| side.div_ceil(SIDE) as usize);
    let squares = (0..counts[0] * counts[1]).map(|number| Square {
        corner: [number % counts[0], number / counts[0]].map(|count| count as u32 * SIDE),
        things: Vec::new(),
        is_split: false,
    });
    let mut squares: Vec<_> = squares.collect();
    let window = Place::HERE.moved(origin.map(|at| -at));
    for thing in items {
        let mut grid = Grid {
            counts,
            marks: vec![Mark::default(); squares.len()],
        };
        grid.thing(&thing, &window);
        for (square, mark) in squares.iter_mut().zip(grid.marks) {
            if mark.is_reached {
                square.things.push(thing.clone());
                square.is_split |= mark.is_split;
            }
        }
    }
    squares.retain(|square| !square.things.is_empty());
    squares
}

/// What is known about a thing and a square.
#[derive(Clone, Copy, Default)]
struct Mark {
    is_reached: bool,
    is_split: bool,
}

struct Grid {
    /// How many squares are side by side, and how many below each other.
    counts: [usize; 2],
    /// Row by row.
    marks: Vec<Mark>,
}

impl Grid {
    fn thing(&mut self, thing: &Standing<'_>, holder: &Place) {
        let place = holder.after(&thing.item.place);
        match &thing.item.kind {
            Kind::Drawing(Drawing {
                shape: Shape::Outline(outline),
                ..
            }) => self.outline(&outline.placed(&place)),
            // It shows no more than what stands in it.
            Kind::Group(Group {
                behind: None,
                merged: None,
                clip,
                mask,
                ..
            }) => {
                for inside in thing.inside.clone() {
                    self.thing(&inside, &place);
                }
                // One of these can end anywhere.
                let is_cut = clip.is_some() || mask.is_some();
                for mark in &mut self.marks {
                    mark.is_split |= is_cut;
                }
            }
            // Nobody has asked yet how far one of the others reaches.
            _ => self.marks.fill(Mark {
                is_reached: true,
                is_split: true,
            }),
        }
    }

    fn outline(&mut self, outline: &Outline) {
        let mut edge = vec![false; self.marks.len()];
        for contour in outline.contours() {
            // What is left open is filled as if a line closed it.
            let last = contour.curves.last().map(Curve::end);
            let closing = last.map(|last| Curve::line(last, contour.start));
            for curve in contour.curves.iter().chain(&closing) {
                let steps = curve.steps(1.);
                let mut from = curve.start();
                for step in 1..=steps {
                    let to = curve.at(step as f64 / steps as f64);
                    self.line([from, to], &mut edge);
                    from = to;
                }
            }
        }
        let around = outline.around(&Place::HERE);
        let [columns, rows] =
            [0, 1].map(|axis| self.squares(axis, [around.min[axis], around.max[axis]]));
        for row in rows {
            // Without an edge between them, neighbors are both inside or both
            // outside.
            let mut is_inside = None;
            for column in columns.clone() {
                let number = row * self.counts[0] + column;
                if edge[number] {
                    is_inside = None;
                    self.marks[number].is_reached = true;
                    continue;
                }
                let middle = [column, row].map(|count| (count as f64 + 0.5) * f64::from(SIDE));
                let is_inside = is_inside.get_or_insert_with(|| outline.holds(middle));
                self.marks[number].is_reached |= *is_inside;
            }
        }
    }

    /// Note the squares that a straight line runs through.
    fn line(&mut self, [from, to]: [Point; 2], edge: &mut [bool]) {
        let is_between_pixels = |axis: usize| from[axis] == to[axis] && from[axis].fract() == 0.;
        let is_split = !is_between_pixels(0) && !is_between_pixels(1);
        let [top, bottom] = if from[1] <= to[1] {
            [from, to]
        } else {
            [to, from]
        };
        for row in self.squares(1, [top[1], bottom[1]]) {
            // How far the line is across where it enters the row, and where it
            // leaves it.
            let ends = if top[1] == bottom[1] {
                [top[0], bottom[0]]
            } else {
                let rows = [row, row + 1].map(|row| row as f64 * f64::from(SIDE));
                [rows[0] - ASTRAY, rows[1] + ASTRAY].map(|down| {
                    let share = (down - top[1]) / (bottom[1] - top[1]);
                    top[0] + (bottom[0] - top[0]) * share.clamp(0., 1.)
                })
            };
            let ends = [ends[0].min(ends[1]), ends[0].max(ends[1])];
            for column in self.squares(0, ends) {
                let number = row * self.counts[0] + column;
                edge[number] = true;
                self.marks[number].is_split |= is_split;
            }
        }
    }

    /// The columns or the rows of the window that come close to a stretch of
    /// pixels.
    fn squares(&self, axis: usize, [from, to]: [f64; 2]) -> Range<usize> {
        let square = |at: f64| (at / f64::from(SIDE)).floor();
        // What is before the first one becomes the first one.
        let first = square(from - ASTRAY) as usize;
        let last = (square(to + ASTRAY) + 1.) as usize;
        let last = last.min(self.counts[axis]);
        first.min(last)..last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::interface::{filled, rgb};
    use nothing_picture::{Bounds, Cap, Join, Mask, Pen, Rule, Shared, Stroke};

    const RED: nothing_picture::Color = rgb(255, 0, 0);

    /// Numbers that look random and are the same each time.
    struct Dice(u32);

    impl Dice {
        fn between(&mut self, low: f64, high: f64) -> f64 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            low + (high - low) * f64::from(self.0 >> 16) / 65_536.
        }

        fn point(&mut self) -> Point {
            [self.between(-150., 450.), self.between(-150., 450.)]
        }

        fn outline(&mut self) -> Outline {
            let [a, b] = [self.point(), self.point()];
            let bounds = Bounds {
                min: [a[0].min(b[0]), a[1].min(b[1])],
                max: [a[0].max(b[0]), a[1].max(b[1])],
            };
            match self.between(0., 6.) as u32 {
                0 => Outline::Ellipse(bounds),
                1 => {
                    let most = bounds.sides().map(|side| side / 2.);
                    let radii = [(); 4].map(|()| most.map(|most| self.between(0., most)));
                    Outline::Box { bounds, radii }
                }
                sort => {
                    let mut pen = Pen::default();
                    for _ in 0..1 + sort % 2 {
                        pen.start(self.point());
                        for _ in 0..3 {
                            pen.line(self.point());
                            pen.quad(self.point(), self.point());
                            pen.conic(self.point(), self.point(), 0.4);
                            pen.cubic(self.point(), self.point(), self.point());
                        }
                        if sort < 4 {
                            pen.close();
                        }
                    }
                    let rule = [Rule::NonZero, Rule::EvenOdd][sort as usize / 2 % 2];
                    let trace = Outline::Trace(pen.finish(rule));
                    match sort {
                        5 => trace.stroked(&stroke(3.)),
                        _ => trace,
                    }
                }
            }
        }
    }

    fn stroke(width: f64) -> Stroke {
        Stroke {
            width,
            cap: Cap::Butt,
            join: Join::Round,
            limit: 4.,
        }
    }

    /// The numbers of the squares that something reaches, `[across, down]`.
    fn numbers(items: &Items, origin: Point, size: [u32; 2]) -> Vec<[u32; 2]> {
        let squares = reached(items, origin, size);
        let corners = squares.iter().map(|square| square.corner);
        corners.map(|corner| corner.map(|at| at / SIDE)).collect()
    }

    #[test]
    fn everything_that_shows_lies_on_a_square_that_is_reached() {
        let mut dice = Dice(5);
        let size = [330, 260];
        for _ in 0..300 {
            let origin = [0, 1].map(|_| dice.between(0., 90.).round());
            let turned = Place::turned(dice.between(0., 360.)).moved(dice.point());
            let outline = dice.outline();
            let mut items = Items::default();
            let group = items.open();
            items.push(turned, filled(outline.clone(), RED));
            items.close(group, Place::HERE.moved([5., -7.]), Group::default());
            let numbers = numbers(&items, origin, size);
            let shown = outline.placed(&turned.moved([5. - origin[0], -7. - origin[1]]));
            for row in (0..size[1]).step_by(5) {
                for column in (0..size[0]).step_by(5) {
                    if shown.holds([column, row].map(|at| f64::from(at) + 0.5)) {
                        let number = [column, row].map(|at| at / SIDE);
                        assert!(numbers.contains(&number), "{number:?} of {outline:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn squares_with_nothing_on_them_are_left_out() {
        let bounds = Bounds::of([576.; 2]).moved([1032., 32.]);
        let numbers = |outline: Outline| {
            let mut items = Items::default();
            items.push(Place::HERE, filled(outline, RED));
            numbers(&items, [1000., 0.], [640; 2])
        };
        // An outline runs over the squares along the four sides.
        let line = Outline::from(bounds).stroked(&stroke(1.));
        assert_eq!(numbers(line).len(), 36);
        assert_eq!(numbers(bounds.into()).len(), 100);
        assert!(numbers(Outline::from(bounds.moved([-700., 0.]))).is_empty());
        // A slanted line meets few of them.
        let mut pen = Pen::default();
        pen.start([1000., 30.]);
        pen.line([1640., 640.]);
        let line = Outline::Trace(pen.finish(Rule::NonZero));
        let crossed = numbers(line.stroked(&stroke(1.))).len();
        assert!((10..=30).contains(&crossed), "{crossed}");
    }

    #[test]
    fn a_square_gets_what_reaches_it_and_nothing_else() {
        let mut items = Items::default();
        let mut push = |corner: Point, mask: Option<Mask>| {
            let group = items.open();
            let bounds = Bounds::of([10.; 2]);
            items.push(
                Place::HERE.moved(corner),
                filled(Outline::from(bounds), RED),
            );
            let about = Group {
                mask,
                ..Group::default()
            };
            items.close(group, Place::HERE, about);
        };
        push([20., 20.], None);
        push([100., 20.], None);
        let window = Outline::Ellipse(Bounds::of([60.; 2]));
        let mask = Mask::Outline {
            place: Place::HERE,
            outline: Shared::new(window),
        };
        push([30., 30.], Some(mask));
        let squares = reached(&items, [0.; 2], [200, 60]);
        let found: Vec<_> = (squares.iter())
            .map(|square| (square.corner, square.things.len()))
            .collect();
        assert_eq!(found, [([0, 0], 2), ([64, 0], 1)]);
    }
}
