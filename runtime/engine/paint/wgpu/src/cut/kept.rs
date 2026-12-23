//! Cut outlines that outlive a frame.
use super::Cut;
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

/// An outline that is cut, or will be before the frame is painted.
pub(crate) type Shape = Arc<OnceLock<Cut>>;

/// Cuts outlines, and keeps what it cut for as long as somebody holds the
/// outline.
#[derive(Default)]
pub(crate) struct Cuts {
    kept: HashMap<(*const Outline, i32), (Weak<Outline>, Shape)>,
    waiting: Vec<(Shared<Outline>, i32, Shape)>,
}

impl Cuts {
    /// Ask for an outline whose unit takes so many pixels.
    ///
    /// It is cut for the next power of two. So an outline that grows evenly is
    /// cut again only now and then, and the same size always gives the same
    /// triangles, whatever was painted before.
    pub(crate) fn want(&mut self, outline: &Shared<Outline>, stretch: f64) -> Shape {
        // Beyond these nothing can be seen, or nothing can be told apart.
        let fineness = stretch.log2().ceil().clamp(-64., 64.) as i32;
        let key = (Arc::as_ptr(outline.arc()), fineness);
        if let Some((_, shape)) = self.kept.get(&key) {
            return shape.clone();
        }
        let shape = Shape::default();
        let owner = Arc::downgrade(outline.arc());
        self.kept.insert(key, (owner, shape.clone()));
        self.waiting
            .push((outline.clone(), fineness, shape.clone()));
        shape
    }

    /// Cut everything that was asked for.
    pub(crate) fn finish(&mut self) {
        // The large ones first, so that none is left at the end.
        let size = |outline: &Outline| match outline {
            Outline::Trace(trace) => trace.points().len(),
            Outline::Ellipse(_) | Outline::Box { .. } => 16,
        };
        let mut waiting = std::mem::take(&mut self.waiting);
        waiting.sort_by_cached_key(|(outline, ..)| std::cmp::Reverse(size(outline)));
        let next = AtomicUsize::new(0);
        let work = || {
            while let Some((outline, fineness, shape)) =
                waiting.get(next.fetch_add(1, Ordering::Relaxed))
            {
                shape.get_or_init(|| Cut::new(outline, STRAY / 2_f64.powi(*fineness)));
            }
        };
        // It takes about as long to start a helper as to cut this many points.
        const WORTH_A_HELPER: usize = 500;
        let points: usize = waiting.iter().map(|(outline, ..)| size(outline)).sum();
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

    /// Let go of what nobody can ask for again.
    pub(crate) fn sweep(&mut self) {
        self.kept
            .retain(|_, (outline, _)| outline.strong_count() > 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::Bounds;

    fn circle(radius: f32) -> Shared<Outline> {
        Shared::new(Outline::Ellipse(Bounds {
            min: [-radius; 2],
            max: [radius; 2],
        }))
    }

    #[test]
    fn an_outline_is_cut_once_for_each_size() {
        let mut cuts = Cuts::default();
        let outline = circle(10.);
        let [small, same, large] = [3., 4., 4.1].map(|stretch| cuts.want(&outline, stretch));
        cuts.finish();
        assert!(Arc::ptr_eq(&small, &same) && !Arc::ptr_eq(&small, &large));
        let triangles = |shape: &Shape| shape.get().unwrap().corners.len();
        assert!(triangles(&large) > triangles(&small));
        assert!(Arc::ptr_eq(&small, &cuts.want(&outline, 4.)));
        // It lives as long as the outline.
        cuts.sweep();
        assert_eq!(cuts.kept.len(), 2);
        drop(outline);
        cuts.sweep();
        assert!(cuts.kept.is_empty());
    }

    #[test]
    fn many_outlines_are_cut_together() {
        let mut cuts = Cuts::default();
        let outlines: Vec<_> = (1..400).map(|radius| circle(radius as f32)).collect();
        let shapes: Vec<_> = outlines.iter().map(|it| cuts.want(it, 1.)).collect();
        cuts.finish();
        for (outline, shape) in outlines.iter().zip(shapes) {
            assert_eq!(shape.get(), Some(&Cut::new(outline, STRAY)));
        }
        cuts.finish();
    }
}
