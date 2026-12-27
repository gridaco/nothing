//! Cut outlines that outlive a frame.
use super::{Cut, rough};
use nothing_picture::{Bounds, Outline, Place, Shared};
use std::{
    cmp::Reverse,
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

/// How many bytes everything that the last picture didn't show may take.
/// Without a limit, a zoom would leave the triangles of all its sizes behind.
const UNUSED: usize = 32 << 20;

/// An outline that is cut, or will be before the frame is painted.
pub(crate) type Shape = Arc<OnceLock<Cut>>;

/// Cuts outlines, and keeps what it cut for the next pictures while somebody
/// holds the outline.
#[derive(Default)]
pub(crate) struct Cuts {
    /// By the address of the outline, which nothing else has while it lives.
    kept: HashMap<usize, Vec<Kept>>,
    waiting: Vec<(Shared<Outline>, Piece, Shape)>,
    /// How often somebody asked for a piece. It tells what was used last.
    count: u64,
    /// What that was when this picture began.
    began: u64,
}

struct Kept {
    owner: Weak<Outline>,
    piece: Piece,
    shape: Shape,
    /// What the count was when somebody asked for it last.
    used: u64,
}

impl Kept {
    /// About how much memory it takes.
    fn bytes(&self) -> usize {
        size_of::<Self>() + size_of::<Cut>() + self.shape.get().map_or(0, Cut::bytes)
    }
}

/// How an outline is cut. Pictures that differ only a little ask for the same
/// piece. And the same picture always gets the same triangles, whatever was
/// painted before, and whether or not two things in it share an outline.
#[derive(Clone, Copy, PartialEq)]
struct Piece {
    /// Its units take up to so many pixels, as a power of two.
    fineness: i32,
    /// All of it, if this is `None`.
    near: Option<Tiles>,
}

/// A few tiles side by side, each with sides of a power of two.
#[derive(Clone, Copy, PartialEq)]
struct Tiles {
    side: [i32; 2],
    min: [i64; 2],
    max: [i64; 2],
}

impl Tiles {
    /// Those that hold an area, with a quarter of it or more to spare on each
    /// side.
    fn around(area: &Bounds) -> Self {
        let long = [0, 1].map(|axis| area.max[axis] - area.min[axis]);
        let side = long.map(|long| long.log2().ceil() as i32 - 2);
        let tile = side.map(|side| 2_f64.powi(side));
        Self {
            side,
            min: [0, 1].map(|axis| (area.min[axis] / tile[axis]).floor() as i64 - 1),
            max: [0, 1].map(|axis| (area.max[axis] / tile[axis]).ceil() as i64 + 1),
        }
    }

    fn area(&self) -> Bounds {
        let edge = |at: [i64; 2]| [0, 1].map(|axis| at[axis] as f64 * 2_f64.powi(self.side[axis]));
        Bounds {
            min: edge(self.min),
            max: edge(self.max),
        }
    }
}

impl Cuts {
    /// Ask for an outline that stands at a place. So much of it can be seen in
    /// the whole picture, whichever window is painted. On a plane in space, it
    /// is what the window shows.
    pub(crate) fn want(
        &mut self,
        outline: &Shared<Outline>,
        place: &Place,
        seen: &Bounds,
    ) -> Shape {
        let near = place.back().filter(|_| points(outline) > LARGE);
        let near = near.map(|back| back.around(seen));
        let near = near.filter(|near| !near.is_empty());
        let tiles = near.map(|near| Tiles::around(&near));
        let piece = Piece {
            // Beyond these nothing can be seen, or nothing can be told apart.
            fineness: place.stretch().log2().ceil().clamp(-64., 64.) as i32,
            near: tiles.filter(|near| !near.area().holds(&rough(outline))),
        };
        self.count += 1;
        let address = Arc::as_ptr(outline.arc()).addr();
        let pieces = self.kept.entry(address).or_default();
        if let Some(kept) = pieces.iter_mut().find(|kept| kept.piece == piece) {
            kept.used = self.count;
            return kept.shape.clone();
        }
        let shape = Shape::default();
        self.waiting.push((outline.clone(), piece, shape.clone()));
        pieces.push(Kept {
            owner: Arc::downgrade(outline.arc()),
            piece,
            shape: shape.clone(),
            used: self.count,
        });
        shape
    }

    /// Cut everything that was asked for.
    pub(crate) fn finish(&mut self) {
        // The large ones first, so that none is left at the end.
        let mut waiting = std::mem::take(&mut self.waiting);
        waiting.sort_by_cached_key(|(outline, ..)| Reverse(points(outline)));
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
    /// of parts that it didn't show. Of all else that it didn't show, [so
    /// much](UNUSED) stays, and that is what others showed last.
    pub(crate) fn sweep(&mut self) {
        // Whatever was used after this belongs to the picture.
        let began = std::mem::replace(&mut self.began, self.count);
        let mut unused = Vec::new();
        self.retain(|kept| {
            let is_used = kept.used > began;
            let stays = kept.owner.strong_count() > 0 && (is_used || kept.piece.near.is_none());
            if stays && !is_used {
                unused.push((kept.used, kept.bytes()));
            }
            stays
        });
        let mut bytes: usize = unused.iter().map(|(_, bytes)| bytes).sum();
        if bytes <= UNUSED {
            return;
        }
        unused.sort_unstable();
        let mut unused = unused.into_iter();
        let mut last = 0;
        while bytes > UNUSED
            && let Some((used, taken)) = unused.next()
        {
            bytes -= taken;
            last = used;
        }
        self.retain(|kept| kept.used > last);
    }

    fn retain(&mut self, mut stays: impl FnMut(&Kept) -> bool) {
        self.kept.retain(|_, pieces| {
            pieces.retain(&mut stays);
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

    const SEEN: Bounds = Bounds {
        min: [-100.; 2],
        max: [100.; 2],
    };

    fn circle(radius: f64) -> Shared<Outline> {
        Shared::new(Outline::Ellipse(Bounds {
            min: [-radius; 2],
            max: [radius; 2],
        }))
    }

    fn count(cuts: &Cuts) -> usize {
        cuts.kept.values().map(Vec::len).sum()
    }

    fn bytes(cuts: &Cuts) -> usize {
        cuts.kept.values().flatten().map(Kept::bytes).sum()
    }

    #[test]
    fn an_outline_is_cut_once_for_each_size() {
        let mut cuts = Cuts::default();
        let outline = circle(10.);
        let mut want = |size: f64| cuts.want(&outline, &Place::scaled([size, 0.5 * size]), &SEEN);
        let [small, same, large] = [3., 4., 4.1].map(&mut want);
        cuts.finish();
        assert!(Arc::ptr_eq(&small, &same) && !Arc::ptr_eq(&small, &large));
        let triangles = |shape: &Shape| shape.get().unwrap().triangles.len();
        assert!(triangles(&large) > triangles(&small));
        assert!(Arc::ptr_eq(
            &small,
            &cuts.want(&outline, &Place::scaled([4.; 2]), &SEEN)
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
        let outlines: Vec<_> = (1..400).map(|radius| circle(f64::from(radius))).collect();
        let place = Place::HERE;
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
        let camera = |right: f64| Place::scaled([10.; 2]).moved([-right, 0.]);
        let here = cuts.want(&outline, &camera(5000.), &SEEN);
        let near = cuts.want(&outline, &camera(5010.), &SEEN);
        let far = cuts.want(&outline, &camera(7000.), &SEEN);
        cuts.finish();
        assert!(Arc::ptr_eq(&here, &near) && !Arc::ptr_eq(&here, &far));
        // It shows 20 units.
        let cut = here.get().unwrap();
        assert!(
            (20..=60).contains(&cut.triangles.len()),
            "{}",
            cut.triangles.len()
        );
        assert!(cut.bounds.min[0] < 490. && cut.bounds.max[0] > 510.);
        // Another picture shows only one of the two.
        cuts.sweep();
        cuts.want(&outline, &camera(5000.), &SEEN);
        cuts.sweep();
        assert_eq!(count(&cuts), 1);
        // From far away all of it can be seen, and that is kept.
        let whole = cuts.want(&outline, &Place::scaled([0.005; 2]), &SEEN);
        cuts.finish();
        assert_eq!(whole.get().unwrap().triangles.len(), LARGE * 2);
        cuts.sweep();
        cuts.sweep();
        assert_eq!(count(&cuts), 1);
    }

    #[test]
    fn little_is_left_of_what_no_picture_shows_any_more() {
        let outlines: Vec<_> = (0..600).map(|_| boxes(1000)).collect();
        let show = |cuts: &mut Cuts, shown: &[Shared<Outline>], size: f64| {
            for outline in shown {
                cuts.want(outline, &Place::scaled([size; 2]), &SEEN);
            }
            cuts.finish();
            cuts.sweep();
            (count(cuts), bytes(cuts))
        };
        let mut cuts = Cuts::default();
        // All that a picture shows stays, however much that is.
        let one = show(&mut cuts, &outlines[..1], 1.).1;
        let all = one * 600;
        assert!(all > UNUSED + UNUSED / 4);
        for _ in 0..2 {
            assert_eq!(show(&mut cuts, &outlines, 1.), (600, all));
        }
        // Of the other sizes only so much stays, and that is what was shown last.
        let others = UNUSED / one;
        for size in [2., 4., 8.] {
            let expected = (600 + others, all + others * one);
            assert_eq!(show(&mut cuts, &outlines, size), expected);
        }
        let sizes = |outline: &Shared<Outline>| {
            let pieces = &cuts.kept[&Arc::as_ptr(outline.arc()).addr()];
            let sizes = pieces.iter().map(|kept| kept.piece.fineness);
            sizes.collect::<Vec<_>>()
        };
        assert_eq!(
            [sizes(&outlines[0]), sizes(&outlines[599])],
            [vec![3], vec![2, 3]]
        );
        // The same goes for all that was in another scene.
        for shown in [&outlines[..1], &outlines[..1], &outlines[1..2]] {
            assert_eq!(show(&mut cuts, shown, 8.).0, 1 + others);
        }
        drop(outlines);
        cuts.sweep();
        assert!(cuts.kept.is_empty());
    }
}
