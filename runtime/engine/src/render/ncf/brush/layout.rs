//! Reuse the footprint and the columns of a stretched stroke while nothing
//! that they depend on changes.
use super::{Brush, Profile, fit::FitSpace, lay, polygons::Budget, strips};
use anyhow::Result;
use nothing_picture::{Contour, Outline, Shared, Strips};
use std::{cell::RefCell, collections::VecDeque};

// Count what the columns, the footprint and the contours take, and cap even
// the smallest entries.
const BYTES: usize = 10 << 20;
const ENTRIES: usize = 512;

/// Inputs to a plain stretch after trim and conversion to fit units. The PNG
/// contributes only its dimensions.
struct Inputs {
    contours: Vec<Contour>,
    width: f64,
    unit: f64,
    size: [f32; 2],
    ends: [f32; 2],
    profile: Option<Profile>,
}

impl Inputs {
    fn of(brush: &Brush<'_>, space: &FitSpace<'_>) -> Self {
        Self {
            contours: space.contours.to_vec(),
            width: space.width,
            unit: space.unit,
            size: brush.art.size(),
            ends: brush.ends,
            profile: brush.profile.clone(),
        }
    }

    fn are(&self, brush: &Brush<'_>, space: &FitSpace<'_>) -> bool {
        self.width == space.width
            && self.unit == space.unit
            && self.size == brush.art.size()
            && self.ends == brush.ends
            && self.profile == brush.profile
            && self.contours == *space.contours
    }

    fn bytes(&self) -> usize {
        let contours = self.contours.iter();
        let curves = contours.map(|contour| size_of_val(contour) + size_of_val(&*contour.curves));
        let stops = self
            .profile
            .iter()
            .map(|profile| size_of_val(&*profile.stops));
        curves.sum::<usize>() + stops.sum::<usize>()
    }
}

struct Layout {
    inputs: Inputs,
    footprint: Shared<Outline>,
    strips: Shared<Strips>,
    bytes: usize,
}

#[derive(Default)]
struct Recent {
    entries: VecDeque<Layout>,
    bytes: usize,
}

impl Recent {
    fn insert(&mut self, layout: Layout) {
        if layout.bytes > BYTES {
            return;
        }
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
        contours: &[Contour],
        width: f64,
        window: Option<[f64; 2]>,
    ) -> Option<Shared<Outline>> {
        let (super::Artwork::Tone(_), super::Kind::Stretch, None) =
            (brush.art, &brush.kind, window)
        else {
            return None;
        };
        let space = FitSpace::new(brush, contours, width, 1.);
        let recent = self.0.borrow();
        let mut entries = recent.entries.iter();
        let entry = entries.find(|entry| entry.inputs.are(brush, &space))?;
        Some(entry.footprint.clone())
    }

    /// Where a stretch brush without a reveal lands.
    pub(super) fn fit(
        &self,
        brush: &Brush<'_>,
        space: &FitSpace<'_>,
    ) -> Result<(Shared<Outline>, Shared<Strips>)> {
        let mut recent = self.0.borrow_mut();
        let mut entries = recent.entries.iter();
        if let Some(index) = entries.position(|entry| entry.inputs.are(brush, space)) {
            let entry = recent.entries.remove(index).unwrap();
            let found = (entry.footprint.clone(), entry.strips.clone());
            recent.entries.push_back(entry);
            return Ok(found);
        }
        let mut budget = Budget::default();
        let laid = lay(brush, space, None, &mut budget)?;
        let footprint = Shared::new(laid.footprint);
        let strips = Shared::new(Strips {
            scale: space.unit as f32,
            pieces: laid.pieces.into_iter().map(|(piece, _)| piece).collect(),
        });
        if !footprint.is_empty() {
            strips::check(&strips, &mut budget)?;
            let inputs = Inputs::of(brush, space);
            recent.insert(Layout {
                bytes: size_of::<Layout>()
                    + inputs.bytes()
                    + footprint.bytes()
                    + strips::bytes(&strips),
                inputs,
                footprint: footprint.clone(),
                strips: strips.clone(),
            });
        }
        Ok((footprint, strips))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Artwork, Kind, ToneMark,
        tests::{contours, test_tone},
        tone,
    };
    use super::*;
    use nothing_picture::{Curve, Ribbon, Tone};
    use std::sync::Arc;

    /// The footprint of a plain stretch, with its one ribbon.
    fn laid(mark: ToneMark) -> (Shared<Outline>, Ribbon) {
        let Tone::Bent(mut ribbons) = mark.mark.tone else {
            panic!("a stretched mark")
        };
        assert_eq!(ribbons.len(), 1);
        (mark.footprint, ribbons.pop().unwrap())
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
        let path = contours("M0 0Q8 8 15 0 M17 1L20 9");
        let art = test_tone(|_, _| 64);
        let mut brush = plain(&art);
        let local = |brush: &Brush<'_>| layouts.local_footprint(brush, &path, 4., None);
        assert!(local(&brush).is_none());
        assert!(layouts.0.borrow().entries.is_empty());
        tone(&brush, &path, 4., 0.5, None, Some(&layouts))?;
        assert!(local(&brush).is_none());
        tone(&brush, &path, 4., 2., None, Some(&layouts))?;
        let fresh = super::super::coverage(&brush, &path, 4., 1., None)?;
        assert_eq!(local(&brush), Some(Shared::new(fresh)));
        assert!(layouts.local_footprint(&brush, &path, 5., None).is_none());
        assert!(
            layouts
                .local_footprint(&brush, &path, 4., Some([0., 0.5]))
                .is_none()
        );
        let other = contours("M0 0Q8 8 15 0 M17 1L20 10");
        assert!(layouts.local_footprint(&brush, &other, 4., None).is_none());
        brush.profile = Some(Profile {
            stops: vec![[0., 1.], [1., 0.5]],
        });
        assert!(local(&brush).is_none());
        assert_eq!(layouts.0.borrow().entries.len(), 2);
        Ok(())
    }

    #[test]
    fn a_stroke_stays_the_same_until_its_pixels_are_shorter_than_a_unit() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = contours("M2 4H25");
        let art = test_tone(|_, _| 127);
        let brush = plain(&art);
        let draw = |width, pixel, window| -> Result<_> {
            let mark = tone(&brush, &path, width, pixel, window, Some(&layouts))?.unwrap();
            Ok((laid(mark), layouts.0.borrow().entries.len()))
        };
        let (first, _) = draw(8., 1., None)?;
        for pixel in [1., 2., 1e9] {
            assert_eq!(draw(8., pixel, None)?, (first.clone(), 1));
        }
        assert_eq!(draw(9., 2., None)?.1, 2);
        assert_eq!(draw(8., 2., Some([0., 1.]))?, (first.clone(), 2));
        let (finer, entries) = draw(8., 0.5, None)?;
        assert_eq!((finer.1.strips.scale, entries), (0.5, 3));
        assert_eq!(draw(8., 2., None)?, (first, 3));
        Ok(())
    }

    #[test]
    fn a_kept_stroke_matches_a_fresh_fit_even_after_eviction() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = contours("M2 4H25V8M9 2Q40 5 30 20");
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
    fn a_kept_stroke_shows_the_tone_it_is_asked_for() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = contours("M2 4H25V8M9 2Q40 5 30 20");
        let (a, b) = (test_tone(|_, _| 64), test_tone(|_, _| 200));
        let draw = |art, pixel| tone(&plain(art), &path, 8., pixel, None, Some(&layouts));
        let before = draw(&a, 1.)?.unwrap().mark;
        let after = draw(&b, 2.)?.unwrap().mark;
        assert!(Arc::ptr_eq(before.footprint.arc(), after.footprint.arc()));
        let ribbon = |tone| match tone {
            Tone::Bent(mut ribbons) => ribbons.pop().unwrap(),
            Tone::Scattered { .. } => unreachable!(),
        };
        let (before, after) = (ribbon(before.tone), ribbon(after.tone));
        assert!(Arc::ptr_eq(before.strips.arc(), after.strips.arc()));
        assert_eq!(before.artwork.bytes()[0], 64);
        assert_eq!(after.artwork.bytes()[0], 200);
        Ok(())
    }

    #[test]
    fn a_refused_stroke_is_refused_again() {
        let layouts = BrushLayouts::default();
        let path = contours("M2 4H25");
        let art = test_tone(|_, _| 127);
        for _ in 0..2 {
            let width = f32::MAX.into();
            let drawn = tone(&plain(&art), &path, width, 1., None, Some(&layouts));
            let error = drawn.err().unwrap().to_string();
            assert!(error.contains("needs too many points"), "{error}");
        }
        assert!(layouts.0.borrow().entries.is_empty());
    }

    #[test]
    fn changes_to_measured_inputs_miss_and_returning_to_a_fit_hits() -> Result<()> {
        let layouts = BrushLayouts::default();
        let art = test_tone(|_, _| 128);
        let mut brush = plain(&art);
        let fit = |brush: &Brush<'_>, weight, width, pixel| -> Result<_> {
            let curve = Curve::conic([0., 0.], [8., 1.], [32., 8.], weight);
            let path = [Contour::new(vec![curve], false).unwrap()];
            let space = FitSpace::new(brush, &path, width, pixel);
            Ok(layouts.fit(brush, &space)?.1)
        };
        let original = fit(&brush, 0.5, 4., 1.)?;
        fit(&brush, 0.5f64.next_up(), 4., 1.)?;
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
        let path = contours("M1 2H7");
        let fit = |width| layouts.fit(&brush, &FitSpace::new(&brush, &path, width, 1.));
        let first = fit(2.)?;
        let original = Arc::downgrade(first.1.arc());
        let kept = ((*first.1).clone(), first.0.clone());
        drop(first);
        for index in 1..=ENTRIES {
            fit(2. + index as f64 / 100.)?;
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
