//! The ink of fills that cross and overlap, as contours that do not.
use super::polygons::polygons;
use skia_safe::{Path, PathFillType, PathOp, Point, Rect};
use std::{cmp::Ordering, fmt::Write as _};

/// How finely a curve is read when the reader resolves the artwork itself:
/// the longer side of the artwork box over this is its longest chord.
const FINE: f32 = 8192.;

/// The union of the fills inside the artwork box, as Skia resolves it.
///
/// Skia keeps curves as curves, so it is asked first. It gives up on some
/// outlines: one that meets the box, or lies inside another, and runs for
/// more than a thousand segments without a crossing is one of them.
pub(super) fn joined(fills: &[Path], size: [f32; 2]) -> Option<Path> {
    let mut ink: Option<Path> = None;
    for fill in fills {
        ink = Some(match ink {
            Some(ink) => ink.op(fill, PathOp::Union)?,
            None => fill.simplify()?,
        });
    }
    match ink {
        Some(ink) => ink.op(
            &Path::rect(Rect::from_wh(size[0], size[1]), None),
            PathOp::Intersect,
        ),
        None => Some(Path::new()),
    }
}

/// One line of an outline, from its lesser x to its greater.
struct Edge {
    from: [f64; 2],
    to: [f64; 2],
    /// The fill this line bounds. The artwork box follows the fills.
    fill: usize,
    /// What crossing the line toward greater y adds to the fill's winding.
    wind: i32,
}

impl Edge {
    /// A line that runs along a cut bounds no slab, so it is left out.
    fn new(a: [f64; 2], b: [f64; 2], fill: usize) -> Option<Self> {
        let (from, to, wind) = match a[0].partial_cmp(&b[0])? {
            Ordering::Less => (a, b, 1),
            Ordering::Greater => (b, a, -1),
            Ordering::Equal => return None,
        };
        Some(Self {
            from,
            to,
            fill,
            wind,
        })
    }

    /// The line's y at an x. Its ends are returned as written, so that two
    /// lines that share an end agree there.
    fn at(&self, x: f64) -> f64 {
        if x <= self.from[0] {
            self.from[1]
        } else if x >= self.to[0] {
            self.to[1]
        } else {
            self.from[1]
                + (self.to[1] - self.from[1]) * (x - self.from[0]) / (self.to[0] - self.from[0])
        }
    }
}

/// The ink of the fills inside the artwork box, as closed polygons that do
/// not cross. Inked regions run clockwise on a y-down canvas and holes run
/// the other way.
///
/// The plane is cut at every x where a line starts, ends or crosses another.
/// Between two cuts the lines keep their order, so counting windings from
/// one side finds the inked intervals of that slab. The outline of the ink
/// is the lines that bound those intervals, joined along each cut wherever
/// the slabs on its two sides differ.
pub(super) fn resolve(fills: &[Path], size: [f32; 2]) -> Vec<Vec<Point>> {
    let [width, height] = size.map(f64::from);
    let stride = size[0].max(size[1]) / FINE;
    let frame = fills.len();
    let mut edges = Vec::new();
    let mut cuts = vec![0., width];
    for (fill, outline) in fills.iter().enumerate() {
        for polygon in polygons(outline, stride, false) {
            for (index, a) in polygon.iter().enumerate() {
                let b = polygon[(index + 1) % polygon.len()];
                let a = [f64::from(a.x), f64::from(a.y)];
                cuts.push(a[0]);
                edges.extend(Edge::new(a, [f64::from(b.x), f64::from(b.y)], fill));
            }
        }
    }
    edges.extend(Edge::new([0., 0.], [width, 0.], frame));
    edges.extend(Edge::new([width, height], [0., height], frame));

    // Take the lines in the order they start, and cut where two cross.
    let mut starting: Vec<usize> = (0..edges.len()).collect();
    starting.sort_by(|a, b| edges[*a].from[0].total_cmp(&edges[*b].from[0]));
    let mut open: Vec<usize> = Vec::new();
    for &index in &starting {
        let edge = &edges[index];
        open.retain(|other| edges[*other].to[0] > edge.from[0]);
        for other in open.iter().map(|other| &edges[*other]) {
            let (low, high) = (edge.from[0], edge.to[0].min(other.to[0]));
            let before = edge.at(low) - other.at(low);
            let after = edge.at(high) - other.at(high);
            if before * after < 0. {
                cuts.push(low + (high - low) * before / (before - after));
            }
        }
        open.push(index);
    }
    cuts.retain(|cut| (0. ..=width).contains(cut));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();

    // The inked intervals of each slab, as the line below and the line
    // above. `firsts` counts the intervals before each slab.
    let holds = |fill: usize, winding: i32| {
        fill != frame
            && match fills[fill].fill_type() {
                PathFillType::EvenOdd => winding % 2 != 0,
                _ => winding != 0,
            }
    };
    let mut spans: Vec<(usize, [usize; 2])> = Vec::new();
    let mut firsts = vec![0];
    let mut winding = vec![0; fills.len() + 1];
    let mut next = 0;
    open.clear();
    for (slab, ends) in cuts.windows(2).enumerate() {
        let (left, right) = (ends[0], ends[1]);
        while next < starting.len() && edges[starting[next]].from[0] <= left {
            open.push(starting[next]);
            next += 1;
        }
        open.retain(|index| edges[*index].to[0] >= right);
        let middle = (left + right) / 2.;
        let mut order: Vec<(f64, usize)> = open
            .iter()
            .map(|index| (edges[*index].at(middle), *index))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        winding.fill(0);
        let mut held = 0;
        let mut below = None;
        for (_, index) in order {
            let edge = &edges[index];
            let was = winding[frame] != 0 && held > 0;
            let before = holds(edge.fill, winding[edge.fill]);
            winding[edge.fill] += edge.wind;
            let after = holds(edge.fill, winding[edge.fill]);
            held = held + usize::from(after) - usize::from(before);
            let is = winding[frame] != 0 && held > 0;
            if is && !was {
                below = Some(index);
            } else if was
                && !is
                && let Some(low) = below.take()
            {
                // Two lines that lie on one another bound no ink.
                let low_line = &edges[low];
                if low_line.at(left) < edge.at(left) || low_line.at(right) < edge.at(right) {
                    spans.push((slab, [low, index]));
                }
            }
        }
        firsts.push(spans.len());
    }

    // An interval has four corners. Its lower line leaves corner 0 on the
    // left cut and arrives at corner 1 on the right cut. Its upper line
    // leaves corner 2 on the right cut and arrives at corner 3 on the left.
    // That keeps the ink on one side of both.
    let place = |corner: usize| {
        let (slab, lines) = spans[corner / 4];
        let cut = cuts[slab + usize::from(matches!(corner % 4, 1 | 2))];
        [cut, edges[lines[(corner % 4) / 2]].at(cut)]
    };
    let mut onward = vec![usize::MAX; spans.len() * 4];
    for interval in 0..spans.len() {
        onward[interval * 4] = interval * 4 + 1;
        onward[interval * 4 + 2] = interval * 4 + 3;
    }
    // Along a cut the outline runs wherever one side is inked and the other
    // is not. Walking up the cut, every corner starts or ends such a run,
    // and a run joins the line that arrives at one of its ends to the line
    // that leaves from the other. Where a line passes straight through the
    // cut the run has no length.
    for cut in 0..cuts.len() {
        let corners = |slab: Option<usize>, first: usize, second: usize| -> Vec<usize> {
            slab.filter(|slab| *slab + 1 < firsts.len())
                .map_or(0..0, |slab| firsts[slab]..firsts[slab + 1])
                .flat_map(|interval| [interval * 4 + first, interval * 4 + second])
                .collect()
        };
        let sides = [corners(cut.checked_sub(1), 1, 2), corners(Some(cut), 0, 3)];
        let mut taken = [0, 0];
        let mut inked = [false, false];
        let mut pending = None;
        while taken[0] < sides[0].len() || taken[1] < sides[1].len() {
            let side = usize::from(
                taken[0] == sides[0].len()
                    || (taken[1] < sides[1].len()
                        && place(sides[1][taken[1]])[1] < place(sides[0][taken[0]])[1]),
            );
            let corner = sides[side][taken[side]];
            taken[side] += 1;
            inked[side] = !inked[side];
            if inked[0] != inked[1] {
                pending = Some(corner);
            } else if let Some(start) = pending.take() {
                // Lines arrive at odd corners and leave from even ones.
                let (arriving, leaving) = if start % 2 == 1 {
                    (start, corner)
                } else {
                    (corner, start)
                };
                debug_assert!(arriving % 2 == 1 && leaving % 2 == 0);
                onward[arriving] = leaving;
            }
        }
    }

    // Follow the lines and the runs round each ring. A corner that a line
    // passes straight through is not a vertex.
    let line = |corner: usize| spans[corner / 4].1[(corner % 4) / 2];
    let mut seen = vec![false; onward.len()];
    let mut rings = Vec::new();
    for start in (0..onward.len()).step_by(2) {
        let mut ring: Vec<Point> = Vec::new();
        let mut leaving = start;
        while !seen[leaving] {
            seen[leaving] = true;
            let arriving = onward[leaving];
            leaving = onward[arriving];
            let (here, there) = (place(arriving), place(leaving));
            let point = |[x, y]: [f64; 2]| Point::new(x as f32, y as f32);
            if here != there {
                ring.extend([point(here), point(there)]);
            } else if line(arriving) != line(leaving) {
                ring.push(point(here));
            }
        }
        if ring.len() >= 3 {
            rings.push(ring);
        }
    }
    rings
}

/// Closed polygons as path data.
pub(super) fn written(rings: &[Vec<Point>]) -> String {
    let mut data = String::new();
    for ring in rings {
        for (index, point) in ring.iter().enumerate() {
            let verb = if index == 0 { 'M' } else { 'L' };
            let _ = write!(data, "{verb}{} {}", point.x, point.y);
        }
        data.push('Z');
    }
    data
}

#[cfg(test)]
mod tests {
    use super::super::{
        Kind,
        tests::{artwork, covers, fitted},
    };
    use super::*;

    /// How many times closed polygons wind about a point.
    fn winding(polygons: &[Vec<Point>], point: Point) -> i32 {
        let mut winding = 0;
        for polygon in polygons {
            for (index, a) in polygon.iter().enumerate() {
                let b = polygon[(index + 1) % polygon.len()];
                if (a.y > point.y) != (b.y > point.y)
                    && point.x < a.x + (b.x - a.x) * (point.y - a.y) / (b.y - a.y)
                {
                    winding += if b.y > a.y { 1 } else { -1 };
                }
            }
        }
        winding
    }

    /// Whether a point lies within `reach` of an edge of closed polygons.
    fn near(polygons: &[Vec<Point>], point: Point, reach: f32) -> bool {
        polygons.iter().any(|polygon| {
            polygon.iter().enumerate().any(|(index, a)| {
                let along = polygon[(index + 1) % polygon.len()] - *a;
                let share = ((point - *a).dot(along) / along.dot(along).max(f32::MIN_POSITIVE))
                    .clamp(0., 1.);
                (point - *a - along * share).length() <= reach
            })
        })
    }

    /// Check what the reader resolves against the fill rules applied to
    /// the outlines as written: the rings wind once about every inked
    /// point and not at all about any other.
    fn resolves(fills: &[(&str, PathFillType)], size: [f32; 2]) {
        let paths: Vec<Path> = fills
            .iter()
            .map(|(data, rule)| Path::from_svg(data).unwrap().with_fill_type(*rule))
            .collect();
        let rings = resolve(&paths, size);
        let written: Vec<Vec<Vec<Point>>> =
            paths.iter().map(|path| polygons(path, 1., false)).collect();
        let frame = vec![vec![
            Point::new(0., 0.),
            Point::new(size[0], 0.),
            Point::new(size[0], size[1]),
            Point::new(0., size[1]),
        ]];
        let mut compared = 0;
        for row in 0..90 {
            for column in 0..90 {
                let point = Point::new(
                    -3.3712 + column as f32 * (size[0] + 7.) / 90.,
                    -3.6159 + row as f32 * (size[1] + 7.) / 90.,
                );
                if near(&frame, point, 2e-3) || written.iter().any(|fill| near(fill, point, 2e-3)) {
                    continue;
                }
                let inked = winding(&frame, point) != 0
                    && paths.iter().zip(&written).any(|(path, fill)| {
                        let winding = winding(fill, point);
                        match path.fill_type() {
                            PathFillType::EvenOdd => winding % 2 != 0,
                            _ => winding != 0,
                        }
                    });
                compared += 1;
                assert_eq!(
                    winding(&rings, point),
                    i32::from(inked),
                    "{fills:?} at ({}, {})",
                    point.x,
                    point.y
                );
            }
        }
        assert!(compared > 6000, "{fills:?}: {compared}");
    }

    #[test]
    fn the_reader_resolves_outlines_that_cross_and_overlap() {
        let (nonzero, even_odd) = (PathFillType::Winding, PathFillType::EvenOdd);
        let size = [20., 20.];
        for rule in [nonzero, even_odd] {
            for data in [
                // A bow tie and a five-pointed star.
                "M2 2L18 18L18 2L2 18Z",
                "M10 1L15.3 17.3L1.4 7.2L18.6 7.2L4.7 17.3Z",
                // One ring inside another, the same way round and the other.
                "M2 2H18V18H2ZM6 6H14V14H6Z",
                "M2 2H18V18H2ZM6 6V14H14V6Z",
                // The same ring twice.
                "M2 2H18V18H2ZM2 2H18V18H2Z",
                // Rings that share a corner, and rings that share a side.
                "M2 2H10V10H2ZM10 10H18V18H10Z",
                "M2 2H10V10H2ZM10 2H18V10H10Z",
                "M2 2H18V10H2ZM2 10H18V18H2Z",
                "M2 2H18V10H2ZM18 10H2V18H18Z",
                // Ink that leaves the artwork box, and a ring left open.
                "M-5 5H25V15H-5ZM5 -5L25 10L5 25Z",
                "M3 3L17 4L16 17L4 16",
                // A line that doubles back on itself.
                "M2 10H18H6V16H2Z",
            ] {
                resolves(&[(data, rule)], size);
            }
        }
        // Each fill keeps its own rule.
        resolves(
            &[
                ("M2 2H14V14H2ZM5 5H11V11H5Z", even_odd),
                ("M8 8H18V18H8Z", nonzero),
                ("M1 12L19 13L1 14L19 15Z", nonzero),
            ],
            size,
        );
    }

    #[test]
    fn the_reader_resolves_outlines_drawn_at_random() {
        // Corners on whole numbers make lines share ends, lie on one
        // another and run along the cuts far more often than chance would.
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut draw = |limit: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % limit
        };
        for _ in 0..80 {
            let fills: Vec<(String, PathFillType)> = (0..=draw(3))
                .map(|_| {
                    let mut data = String::new();
                    for corner in 0..5 + draw(12) {
                        let verb = if corner == 0 { 'M' } else { 'L' };
                        let (x, y) = (draw(25) as i64 - 2, draw(25) as i64 - 2);
                        let _ = write!(data, "{verb}{x} {y}");
                    }
                    data.push('Z');
                    let rule = if draw(2) == 0 {
                        PathFillType::Winding
                    } else {
                        PathFillType::EvenOdd
                    };
                    (data, rule)
                })
                .collect();
            let fills: Vec<(&str, PathFillType)> = fills
                .iter()
                .map(|(data, rule)| (data.as_str(), *rule))
                .collect();
            resolves(&fills, [20., 20.]);
        }
    }

    #[test]
    fn the_reader_and_skia_resolve_the_same_ink() {
        // Curves, a hole and ink past the box, in artwork Skia can read.
        let fills = [
            Path::from_svg("M10 2C16 2 18 6 18 10S14 18 10 18S2 14 2 10S4 2 10 2Z").unwrap(),
            Path::from_svg("M-4 8H24V12H-4ZM6 9V11H14V9Z").unwrap(),
            Path::from_svg("M4 4H9V9H4ZM5 5H8V8H5Z")
                .unwrap()
                .with_fill_type(PathFillType::EvenOdd),
        ];
        let size = [20., 20.];
        let skia = joined(&fills, size).unwrap();
        let rings = resolve(&fills, size);
        let mut compared = 0;
        for row in 0..120 {
            for column in 0..120 {
                let point = Point::new(-2.37 + column as f32 * 0.2, -2.61 + row as f32 * 0.2);
                let inked = skia.contains(point);
                // Skip a point too near the edge of the ink to call.
                let settled = [(0.02, 0.), (-0.02, 0.), (0., 0.02), (0., -0.02)]
                    .into_iter()
                    .all(|offset| skia.contains(point + Point::from(offset)) == inked);
                if settled {
                    compared += 1;
                    assert_eq!(
                        winding(&rings, point),
                        i32::from(inked),
                        "({}, {})",
                        point.x,
                        point.y
                    );
                }
            }
        }
        assert!(compared > 12_000, "{compared}");
    }

    #[test]
    fn a_long_outline_that_meets_the_box_is_read() {
        // A band from one end of the artwork box to the other whose edges
        // each run for more than a thousand lines. Skia gives up on
        // clipping it to the box.
        let count = 1200;
        let mut data = String::new();
        let mut corner = |index: usize, level: f32, swing: f32, rate: f32| {
            let verb = if data.is_empty() { 'M' } else { 'L' };
            let x = 1000. * index as f32 / (count - 1) as f32;
            let y = level + swing * (index as f32 * rate).sin();
            let _ = write!(data, "{verb}{x} {y}");
        };
        (0..count).for_each(|index| corner(index, 20., 2., 0.37));
        (0..count)
            .rev()
            .for_each(|index| corner(index, 80., 3., 1.3));
        let art = artwork(1000., 100., &format!(r#"<path d="{data}Z"/>"#));
        let mark = fitted(&art, Kind::Stretch, "M0 0H1000", 100.);
        for (x, y) in [(500., 0.), (3., 0.), (997., 0.), (500., -25.), (500., 25.)] {
            assert!(covers(&mark, x, y), "({x}, {y})");
        }
        assert!(!covers(&mark, 500., -35.) && !covers(&mark, 500., 35.));

        // The same band inside a band that Skia cannot join it to.
        let inner = data.replace('M', "M0 0H1000V100H0ZM");
        let art = artwork(1000., 100., &format!(r#"<path d="{inner}Z"/>"#));
        let mark = fitted(&art, Kind::Stretch, "M0 0H1000", 100.);
        assert!(covers(&mark, 500., -45.) && covers(&mark, 500., 0.) && covers(&mark, 500., 45.));
        assert!(!covers(&mark, 500., -51.) && !covers(&mark, 500., 51.));
    }
}
