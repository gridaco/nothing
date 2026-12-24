//! Cut outlines that outlive a frame.
use super::{Cut, rough};
use crate::pixels::{Area, ToPixels};
use nothing_picture::{Outline, Shared};
use std::{
    collections::HashMap,
    sync::{
        Arc, OnceLock, Weak,
        atomic::{AtomicUsize, Ordering},
    },
};

/// How far a line may stray from the curve it follows, in pixels.
const STRAY: f64 = 1. / 64.;

/// Outlines with more points than this are cut only where they can be seen.
const LARGE: usize = 4096;

/// An outline that is cut, or will be before the frame is painted.
pub(crate) type Shape = Arc<OnceLock<Cut>>;

/// Cuts outlines, and keeps what it cut for as long as somebody holds the
/// outline.
#[derive(Default)]
pub(crate) struct Cuts {
    /// By the address of the outline, which nothing else has while it lives.
    kept: HashMap<usize, Vec<Kept>>,
    waiting: Vec<(Shared<Outline>, Piece, Shape)>,
}

struct Kept {
    owner: Weak<Outline>,
    piece: Piece,
    shape: Shape,
    /// Whether the picture that is painted now asked for it.
    used: bool,
}

/// How an outline is cut. Pictures that differ only a little ask for the same
/// piece. And the same picture always gets the same triangles, whatever was
/// painted before.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Piece {
    /// Its units take up to so many pixels, as a power of two.
    fineness: i32,
    /// All of it, if this is `None`.
    near: Option<Tiles>,
}

/// A few tiles side by side, each with sides of a power of two.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Tiles {
    side: [i32; 2],
    min: [i64; 2],
    max: [i64; 2],
}

impl Tiles {
    /// Those that hold an area, with a quarter of it or more to spare on each
    /// side.
    fn around(area: &Area) -> Self {
        let long = [0, 1].map(|axis| area.max[axis] - area.min[axis]);
        let side = long.map(|long| long.log2().ceil() as i32 - 2);
        let tile = side.map(|side| 2_f64.powi(side));
        Self {
            side,
            min: [0, 1].map(|axis| (area.min[axis] / tile[axis]).floor() as i64 - 1),
            max: [0, 1].map(|axis| (area.max[axis] / tile[axis]).ceil() as i64 + 1),
        }
    }

    fn area(&self) -> Area {
        let edge = |at: [i64; 2]| [0, 1].map(|axis| at[axis] as f64 * 2_f64.powi(self.side[axis]));
        Area {
            min: edge(self.min),
            max: edge(self.max),
        }
    }
}

impl Cuts {
    /// Ask for an outline that stands at a place, of which so much can be seen.
    pub(crate) fn want(
        &mut self,
        outline: &Shared<Outline>,
        place: &ToPixels,
        seen: &Area,
    ) -> Shape {
        let near = place.back().filter(|_| points(outline) > LARGE);
        let near = near.map(|back| back.area_of(seen));
        let near = near.filter(|near| !near.is_empty());
        let tiles = near.map(|near| Tiles::around(&near));
        let piece = Piece {
            // Beyond these nothing can be seen, or nothing can be told apart.
            fineness: place.stretch().log2().ceil().clamp(-64., 64.) as i32,
            near: tiles.filter(|near| !near.area().holds(&rough(outline).into())),
        };
        let address = Arc::as_ptr(outline.arc()).addr();
        let pieces = self.kept.entry(address).or_default();
        // A window needs less than a larger one of the same picture did.
        let holds = |kept: &Kept| {
            let area = kept.piece.near.map(|tiles| tiles.area());
            kept.piece.fineness == piece.fineness
                && area.is_none_or(|area| near.is_some_and(|near| area.holds(&near)))
        };
        let numbers = 0..pieces.len();
        let shown = (numbers.clone()).filter(|&at| pieces[at].used && holds(&pieces[at]));
        let kept = shown.min_by_key(|&at| pieces[at].piece);
        let kept = kept.or_else(|| numbers.clone().find(|&at| pieces[at].piece == piece));
        let at = kept.unwrap_or_else(|| {
            let shape = Shape::default();
            self.waiting.push((outline.clone(), piece, shape.clone()));
            pieces.push(Kept {
                owner: Arc::downgrade(outline.arc()),
                piece,
                shape,
                used: true,
            });
            numbers.end
        });
        pieces[at].used = true;
        pieces[at].shape.clone()
    }

    /// Cut everything that was asked for.
    pub(crate) fn finish(&mut self) {
        // The large ones first, so that none is left at the end.
        let mut waiting = std::mem::take(&mut self.waiting);
        waiting.sort_by_cached_key(|(outline, ..)| std::cmp::Reverse(points(outline)));
        let next = AtomicUsize::new(0);
        let work = || {
            while let Some((outline, piece, shape)) =
                waiting.get(next.fetch_add(1, Ordering::Relaxed))
            {
                let stray = STRAY / 2_f64.powi(piece.fineness);
                let near = piece.near.map(|tiles| tiles.area());
                shape.get_or_init(|| Cut::new(outline, stray, near));
            }
        };
        // It takes about as long to start a helper as to cut this many points.
        const WORTH_A_HELPER: usize = 500;
        let points: usize = waiting.iter().map(|(outline, ..)| points(outline)).sum();
        let helpers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(waiting.len())
            .min(points / WORTH_A_HELPER + 1)
            - usize::from(!waiting.is_empty());
        std::thread::scope(|scope| {
            for _ in 0..helpers {
                scope.spawn(work);
            }
            work();
        });
    }

    /// Let go of what nobody can ask for again once a picture is painted, and
    /// of parts that it didn't show.
    pub(crate) fn sweep(&mut self) {
        self.kept.retain(|_, pieces| {
            pieces.retain_mut(|kept| {
                let used = std::mem::take(&mut kept.used);
                kept.owner.strong_count() > 0 && (used || kept.piece.near.is_none())
            });
            !pieces.is_empty()
        });
    }
}

/// How many points an outline has, or how long it takes to cut in these.
fn points(outline: &Outline) -> usize {
    match outline {
        Outline::Trace(trace) => trace.points().len(),
        Outline::Ellipse(_) | Outline::Box { .. } => 16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Bounds, Rule, Trace, Verb};

    const SEEN: Area = Area {
        min: [-100.; 2],
        max: [100.; 2],
    };

    fn circle(radius: f32) -> Shared<Outline> {
        Shared::new(Outline::Ellipse(Bounds {
            min: [-radius; 2],
            max: [radius; 2],
        }))
    }

    fn count(cuts: &Cuts) -> usize {
        cuts.kept.values().map(Vec::len).sum()
    }

    #[test]
    fn an_outline_is_cut_once_for_each_size() {
        let mut cuts = Cuts::default();
        let outline = circle(10.);
        let mut want =
            |size: f64| cuts.want(&outline, &ToPixels::scaled([size, 0.5 * size]), &SEEN);
        let [small, same, large] = [3., 4., 4.1].map(&mut want);
        cuts.finish();
        assert!(Arc::ptr_eq(&small, &same) && !Arc::ptr_eq(&small, &large));
        let triangles = |shape: &Shape| shape.get().unwrap().corners.len();
        assert!(triangles(&large) > triangles(&small));
        assert!(Arc::ptr_eq(
            &small,
            &cuts.want(&outline, &ToPixels::scaled([4.; 2]), &SEEN)
        ));
        // It lives as long as the outline.
        cuts.sweep();
        assert_eq!(count(&cuts), 2);
        drop(outline);
        cuts.sweep();
        assert!(cuts.kept.is_empty());
    }

    #[test]
    fn many_outlines_are_cut_together() {
        let mut cuts = Cuts::default();
        let outlines: Vec<_> = (1..400).map(|radius| circle(radius as f32)).collect();
        let place = ToPixels::scaled([1.; 2]);
        let shapes = outlines.iter().map(|it| cuts.want(it, &place, &SEEN));
        let shapes: Vec<_> = shapes.collect();
        cuts.finish();
        for (outline, shape) in outlines.iter().zip(shapes) {
            assert_eq!(shape.get(), Some(&Cut::new(outline, STRAY, None)));
        }
        cuts.finish();
    }

    /// Boxes in a row, one unit wide, with a gap of one unit after each.
    fn boxes(count: usize) -> Shared<Outline> {
        let corners = (0..count).flat_map(|at| {
            let left = at as f32 * 2.;
            [[left, 0.], [left + 1., 0.], [left + 1., 1.], [left, 1.]]
        });
        let verbs = [Verb::Move, Verb::Line, Verb::Line, Verb::Line].repeat(count);
        let trace = Trace::new(verbs, corners.collect(), Vec::new(), Rule::NonZero);
        Shared::new(Outline::Trace(trace.unwrap()))
    }

    #[test]
    fn a_large_outline_is_cut_where_it_is_seen() {
        let mut cuts = Cuts::default();
        let outline = boxes(LARGE);
        let camera = |right: f64| ToPixels::scaled([10.; 2]).moved([-right, 0.]);
        let here = cuts.want(&outline, &camera(5000.), &SEEN);
        let near = cuts.want(&outline, &camera(5010.), &SEEN);
        let far = cuts.want(&outline, &camera(7000.), &SEEN);
        cuts.finish();
        assert!(Arc::ptr_eq(&here, &near) && !Arc::ptr_eq(&here, &far));
        // It shows 20 units.
        let cut = here.get().unwrap();
        assert!(
            (60..=180).contains(&cut.corners.len()),
            "{}",
            cut.corners.len()
        );
        assert!(cut.bounds.min[0] < 490. && cut.bounds.max[0] > 510.);
        // So does a smaller window of the same picture.
        let window = Area {
            min: [-90., 0.],
            max: [10., 100.],
        };
        assert!(Arc::ptr_eq(
            &here,
            &cuts.want(&outline, &camera(5000.), &window)
        ));
        // Another picture shows only one of the two.
        cuts.sweep();
        cuts.want(&outline, &camera(5000.), &SEEN);
        cuts.sweep();
        assert_eq!(count(&cuts), 1);
        // From far away all of it can be seen, and that is kept.
        let whole = cuts.want(&outline, &ToPixels::scaled([0.005; 2]), &SEEN);
        cuts.finish();
        assert_eq!(whole.get().unwrap().corners.len(), LARGE * 6);
        cuts.sweep();
        cuts.sweep();
        assert_eq!(count(&cuts), 1);
    }
}
