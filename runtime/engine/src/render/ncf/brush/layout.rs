//! Reuse the footprint and the columns of a stretched stroke while nothing
//! that they depend on changes.
use super::{
    Brush, Laid, Region, coverage_in,
    fit::{FitSpace, Pieces},
    polygons::Budget,
    strips,
};
use anyhow::Result;
use nothing_picture::{Shared, Strips};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
};

// Count the capacity of the columns and Skia's estimate for the path, and
// cap even the smallest entries.
const BYTES: usize = 10 << 20;
const ENTRIES: usize = 512;

/// Inputs to a plain stretch after trim and conversion to fit units.
/// Compare exact bits, including signed zeros and conic weights. The PNG
/// contributes only its dimensions.
#[derive(PartialEq, Eq)]
struct Key(Box<[u32]>);

impl Key {
    fn new(brush: &Brush<'_>, space: &FitSpace<'_>) -> Option<Self> {
        let Pieces::Fit(path) = &space.pieces else {
            return None;
        };
        let stops = brush
            .profile
            .as_ref()
            .map(|p| p.stops.as_slice())
            .unwrap_or_default();
        let verbs = path.verbs();
        let points = path.points();
        let weights = path.conic_weights();
        let words = 10 + stops.len() * 2 + verbs.len() + points.len() * 2 + weights.len();
        if words > BYTES / size_of::<u32>() {
            return None;
        }
        // Lengths delimit every variable part except the final weights.
        let mut key = Vec::with_capacity(words);
        key.extend([space.width.to_bits(), space.unit.to_bits()]);
        key.extend(brush.art.size().map(f32::to_bits));
        key.extend(brush.ends.map(f32::to_bits));
        key.extend([
            brush.profile.is_some() as u32,
            stops.len() as u32,
            verbs.len() as u32,
            points.len() as u32,
        ]);
        key.extend(stops.iter().flatten().map(|v| v.to_bits()));
        key.extend(verbs.iter().map(|v| *v as u32));
        key.extend(points.iter().flat_map(|p| [p.x.to_bits(), p.y.to_bits()]));
        key.extend(weights.iter().map(|v| v.to_bits()));
        Some(Self(key.into_boxed_slice()))
    }
}

struct Layout {
    key: Key,
    footprint: Region,
    strips: Shared<Strips>,
    /// What the footprint cost.
    budget: Budget,
    /// The length of a pixel for which the strips last passed their checks.
    checked: Cell<Option<u32>>,
    bytes: usize,
}

#[derive(Default)]
struct Recent {
    entries: VecDeque<Layout>,
    bytes: usize,
}

impl Recent {
    fn insert(&mut self, layout: Layout) {
        while self.entries.len() >= ENTRIES || self.bytes + layout.bytes > BYTES {
            self.bytes -= self.entries.pop_front().unwrap().bytes;
        }
        self.bytes += layout.bytes;
        self.entries.push_back(layout);
    }
}

#[derive(Default)]
pub(crate) struct BrushLayouts(RefCell<Recent>);

impl BrushLayouts {
    /// A bounds query fits at local precision, with its own work budget.
    /// Only a completed fit at that precision proves the same outline.
    /// Don't admit misses or displace the layouts needed by actual draws.
    pub(in crate::render::ncf) fn local_footprint(
        &self,
        brush: &Brush<'_>,
        path: &skia_safe::Path,
        width: f32,
        window: Option<[f64; 2]>,
    ) -> Option<Region> {
        let (super::Artwork::Tone(_), super::Kind::Stretch, None) =
            (brush.art, &brush.kind, window)
        else {
            return None;
        };
        let space = FitSpace::new(path.into(), width, 1.).ok()?;
        let key = Key::new(brush, &space)?;
        let recent = self.0.borrow();
        let entry = recent.entries.iter().find(|entry| entry.key == key)?;
        Some(entry.footprint.clone())
    }

    /// Where a stretch brush without a reveal lands. `pixel` is the length of
    /// one pixel in local units.
    pub(super) fn fit(
        &self,
        brush: &Brush<'_>,
        space: &FitSpace<'_>,
        pixel: f32,
    ) -> Result<(Region, Shared<Strips>)> {
        let mut recent = self.0.borrow_mut();
        let key = Key::new(brush, space);
        let found = key
            .as_ref()
            .and_then(|key| recent.entries.iter().position(|entry| entry.key == *key));
        if let Some(index) = found {
            let entry = recent.entries.remove(index).unwrap();
            recent.entries.push_back(entry);
        } else {
            let mut budget = Budget::default();
            let mut laid = Laid::default();
            let path = coverage_in(brush, space, None, &mut budget, Some(&mut laid))?;
            let footprint = Region::from(path);
            // Whoever gets the footprint later shares this one outline.
            footprint.outline();
            let strips = Shared::new(Strips {
                scale: space.unit,
                pieces: laid.pieces.into_iter().map(|(piece, _)| piece).collect(),
            });
            if footprint.path.is_empty() {
                return Ok((footprint, strips));
            }
            let bytes = size_of::<Layout>()
                + key.as_ref().map_or(0, |key| size_of_val(&*key.0))
                + 2 * footprint.path.approximate_bytes_used()
                + strips::bytes(&strips);
            let Some(key) = key.filter(|_| bytes <= BYTES) else {
                strips::check(&strips, pixel, &mut budget)?;
                return Ok((footprint, strips));
            };
            recent.insert(Layout {
                key,
                footprint,
                strips,
                budget,
                checked: Cell::new(None),
                bytes,
            });
        }
        let entry = recent.entries.back().unwrap();
        if entry.checked.get() != Some(pixel.to_bits()) {
            // Every stroke starts from what its own outline cost.
            let mut budget = entry.budget;
            strips::check(&entry.strips, pixel, &mut budget)?;
            entry.checked.set(Some(pixel.to_bits()));
        }
        Ok((entry.footprint.clone(), entry.strips.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Artwork, Kind, Profile, ToneMark, tests::test_tone, tone};
    use super::*;
    use nothing_picture::{Ribbon, Tone};
    use skia_safe::{Path, PathBuilder};
    use std::sync::Arc;

    /// The footprint of a plain stretch, with its one ribbon.
    fn laid(mark: ToneMark) -> (Path, Ribbon) {
        let Tone::Bent(mut ribbons) = mark.mark.tone else {
            panic!("a stretched mark")
        };
        assert_eq!(ribbons.len(), 1);
        (mark.footprint.path, ribbons.pop().unwrap())
    }

    fn plain(art: &Artwork) -> Brush<'_> {
        Brush {
            art,
            kind: Kind::Stretch,
            ends: [0., 0.],
            profile: None,
        }
    }

    #[test]
    fn local_bounds_read_only_a_matching_draw_at_local_precision() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = Path::from_svg("M0 0Q8 8 15 0 M17 1L20 9").unwrap();
        let art = test_tone(|_, _| 64);
        let mut brush = plain(&art);
        let local = |brush: &Brush<'_>| {
            layouts
                .local_footprint(brush, &path, 4., None)
                .map(|region| region.path)
        };
        assert!(local(&brush).is_none());
        assert!(layouts.0.borrow().entries.is_empty());
        tone(&brush, &path, 4., 0.5, None, Some(&layouts))?;
        assert!(local(&brush).is_none());
        tone(&brush, &path, 4., 2., None, Some(&layouts))?;
        let fresh = super::super::coverage(&brush, &path, 4., 1., None)?;
        assert_eq!(local(&brush), Some(fresh));
        assert!(layouts.local_footprint(&brush, &path, 5., None).is_none());
        assert!(
            layouts
                .local_footprint(&brush, &path, 4., Some([0., 0.5]))
                .is_none()
        );
        let other = Path::from_svg("M0 0Q8 8 15 0 M17 1L20 10").unwrap();
        assert!(layouts.local_footprint(&brush, &other, 4., None).is_none());
        brush.profile = Some(Profile {
            stops: vec![[0., 1.], [1., 0.5]],
        });
        assert!(local(&brush).is_none());
        assert_eq!(layouts.0.borrow().entries.len(), 2);
        Ok(())
    }

    #[test]
    fn a_kept_stroke_is_checked_again_for_another_pixel_size() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = Path::from_svg("M2 4H25").unwrap();
        let art = test_tone(|_, _| 127);
        let brush = plain(&art);
        let draw = |width, pixel: f32, window| -> Result<_> {
            let mark = tone(&brush, &path, width, pixel, window, Some(&layouts))?.unwrap();
            let checked = layouts.0.borrow().entries.back().unwrap().checked.get();
            Ok((laid(mark), checked == Some(pixel.to_bits())))
        };
        let (first, checked) = draw(8., 1., None)?;
        assert!(checked);
        assert_eq!(draw(8., 1., None)?, (first.clone(), true));
        assert_eq!(draw(8., 2., None)?, (first.clone(), true));
        assert!(draw(9., 2., None)?.1);
        assert_eq!(draw(8., 2., Some([0., 1.]))?.0, first);
        // The outline can fit even when the margin around it overflows. A
        // failed check must never turn the next attempt into a hit.
        for _ in 0..2 {
            let err = draw(8., f32::MAX, None).unwrap_err();
            assert!(err.to_string().contains("exceeds native coordinates"));
        }
        assert_eq!(layouts.0.borrow().entries.len(), 2);
        assert_eq!(draw(8., 2., None)?, (first, true));
        Ok(())
    }

    #[test]
    fn a_kept_stroke_matches_a_fresh_fit_even_after_eviction() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = Path::from_svg("M2 4H25V8M9 2Q40 5 30 20").unwrap();
        let art = test_tone(|x, y| (x * 13 + y * 39) as u8);
        let mut brush = plain(&art);
        brush.ends = [0.25, 0.5];
        brush.profile = Some(Profile {
            stops: vec![[0., 1.], [0.5, 0.8], [1., 1.]],
        });
        for (pixel, weight) in [(0.5, 0.8), (0.5, 0.7), (1., 0.7), (2., 0.7)] {
            brush.profile.as_mut().unwrap().stops[1][1] = weight;
            let draw = |layouts| tone(&brush, &path, 8., pixel, None, layouts);
            let (footprint, first) = laid(draw(Some(&layouts))?.unwrap());
            let (_, again) = laid(draw(Some(&layouts))?.unwrap());
            assert!(Arc::ptr_eq(first.strips.arc(), again.strips.arc()));
            *layouts.0.borrow_mut() = Recent::default();
            for layouts in [None, Some(&layouts)] {
                let fresh = laid(draw(layouts)?.unwrap());
                assert_eq!(fresh, (footprint.clone(), first.clone()));
                assert!(!Arc::ptr_eq(fresh.1.strips.arc(), first.strips.arc()));
            }
        }
        Ok(())
    }

    #[test]
    fn a_kept_stroke_shows_the_tone_it_is_asked_for_and_pays_for_its_outline() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = Path::from_svg("M2 4H25V8M9 2Q40 5 30 20").unwrap();
        let (a, b) = (test_tone(|_, _| 64), test_tone(|_, _| 200));
        let draw = |art, pixel| tone(&plain(art), &path, 8., pixel, None, Some(&layouts));
        let before = draw(&a, 1.)?.unwrap().mark;
        let after = draw(&b, 2.)?.unwrap().mark;
        assert_eq!((before.pixel, after.pixel), (1., 2.));
        assert!(Arc::ptr_eq(before.footprint.arc(), after.footprint.arc()));
        let ribbon = |tone| match tone {
            Tone::Bent(mut ribbons) => ribbons.pop().unwrap(),
            Tone::Scattered { .. } => unreachable!(),
        };
        let (before, after) = (ribbon(before.tone), ribbon(after.tone));
        assert!(Arc::ptr_eq(before.strips.arc(), after.strips.arc()));
        assert_eq!(before.artwork.bytes()[0], 64);
        assert_eq!(after.artwork.bytes()[0], 200);

        let mut fresh = Budget::default();
        let space = FitSpace::new((&path).into(), 8., 2.)?;
        let mut pieces = Laid::default();
        coverage_in(&plain(&b), &space, None, &mut fresh, Some(&mut pieces))?;
        assert_eq!(pieces.pieces.len(), 2);
        let charged = layouts.0.borrow().entries[0].budget;
        assert!(charged.points > 0.);
        assert_eq!((fresh.points, fresh.clips), (charged.points, charged.clips));
        Ok(())
    }

    #[test]
    fn changes_to_measured_inputs_miss_and_returning_to_a_fit_hits() -> Result<()> {
        let layouts = BrushLayouts::default();
        let art = test_tone(|_, _| 128);
        let mut brush = plain(&art);
        let fit = |brush: &Brush<'_>, weight, width, pixel| -> Result<_> {
            let path = PathBuilder::new()
                .move_to((0., 0.))
                .conic_to((8., 1.), (32., 8.), weight)
                .detach();
            let space = FitSpace::new((&path).into(), width, pixel)?;
            Ok(layouts.fit(brush, &space, pixel)?.1)
        };
        let original = fit(&brush, 0.5, 4., 1.)?;
        fit(&brush, 0.5f32.next_up(), 4., 1.)?;
        fit(&brush, 0.5, 4.1, 1.)?;
        fit(&brush, 0.5, 4., 0.75)?;
        brush.ends[0] = 2.;
        fit(&brush, 0.5, 4., 1.)?;
        brush.profile = Some(Profile {
            stops: vec![[0., 0.5], [1., 1.]],
        });
        fit(&brush, 0.5, 4., 1.)?;
        brush.ends[0] = 0.;
        brush.profile = None;
        let again = fit(&brush, 0.5, 4., 1.)?;
        assert!(Arc::ptr_eq(original.arc(), again.arc()));
        assert_eq!(layouts.0.borrow().entries.len(), 6);
        Ok(())
    }

    #[test]
    fn retention_is_bounded_and_evicted_geometry_can_be_fitted_again() -> Result<()> {
        let layouts = BrushLayouts::default();
        let art = test_tone(|_, _| 128);
        let brush = plain(&art);
        let path = Path::from_svg("M1 2H7").unwrap();
        let fit = |width| -> Result<_> {
            let space = FitSpace::new((&path).into(), width, 1.)?;
            let (footprint, strips) = layouts.fit(&brush, &space, 1.)?;
            Ok((footprint.path, strips))
        };
        let first = fit(2.)?;
        let original = Arc::downgrade(first.1.arc());
        let kept = ((*first.1).clone(), first.0.clone());
        drop(first);
        for index in 1..=ENTRIES {
            fit(2. + index as f32 / 100.)?;
        }
        assert!(original.upgrade().is_none());
        let again = fit(2.)?;
        assert_eq!(((*again.1).clone(), again.0), kept);
        let recent = layouts.0.borrow();
        assert!(recent.bytes <= BYTES && recent.entries.len() <= ENTRIES);
        assert_eq!(
            recent.bytes,
            recent.entries.iter().map(|e| e.bytes).sum::<usize>()
        );
        Ok(())
    }
}
