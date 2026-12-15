//! Reuse local stretch geometry when the sampled stroke is unchanged.
//! No image, device coordinates, paint, or measured contour survives the draw.
use super::{
    Brush, Budget, Corner, FitSpace, Kind, Pieces, Stations, ToneGeometry, TonePiece, coverage_in,
    stretch_contours,
};
use anyhow::Result;
use skia_safe::Path;
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};

// Bound retained CPU data per painter. Count allocated vector capacities
// and Skia's estimate for the path, and cap even the smallest entries.
const BYTES: usize = 4 << 20;
const ENTRIES: usize = 512;

/// Inputs to a plain stretch after trim and conversion to fit units.
/// Compare exact bits, including signed zeros and conic weights. The PNG
/// contributes only its dimensions. Pixel size beyond the fit precision
/// still affects the mesh margin and must match for deferred evaluation.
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

/// Only a verified fit hit can share this allocation. Remember the exact
/// pixel size at which the mesh most recently passed its work and finite
/// coordinate checks. No path, vertices or source survive through the ID.
#[derive(Default)]
pub(super) struct FitId {
    pub(super) checked_pixel: Cell<Option<u32>>,
}

pub(super) struct Layout {
    pub(super) id: Rc<FitId>,
    key: Key,
    footprint: Path,
    stations: Box<[Rc<Stations>]>,
    budget: Budget,
    bytes: usize,
}

impl Layout {
    pub(super) fn restore<'a>(
        &self,
        brush: &'a Brush<'_>,
        space: &FitSpace<'_>,
        budget: &mut Budget,
        geometry: &mut ToneGeometry<'a>,
    ) -> Result<bool> {
        let mut stations = self.stations.iter();
        let mut matched = true;
        stretch_contours(brush, space, None, |contour, fit| {
            if let Some(stations) = stations.next() {
                geometry.pieces.push(TonePiece {
                    contour,
                    fit,
                    stations: stations.clone(),
                });
            } else {
                matched = false;
            }
            Ok(())
        })?;
        let matched = matched && stations.next().is_none();
        if matched {
            // Charge the same outline work before checking the mesh limit.
            budget.spend(self.budget.points, self.budget.clips)?;
        }
        Ok(matched)
    }
}

#[derive(Default)]
struct Recent {
    entries: VecDeque<Rc<Layout>>,
    bytes: usize,
}

#[derive(Default)]
pub(crate) struct BrushLayouts(RefCell<Recent>);

impl BrushLayouts {
    /// A bounds query fits at local precision, with its own work budget.
    /// Only a completed fit at that precision proves the same outline.
    /// Don't admit misses or displace the layouts needed by actual draws.
    #[cfg(any(feature = "skia-gpu", test))]
    pub(in crate::render::ncf) fn local_footprint(
        &self,
        brush: &Brush<'_>,
        path: &Path,
        width: f32,
        window: Option<[f64; 2]>,
    ) -> Option<Path> {
        let (super::Artwork::Tone(_), Kind::Stretch, None) = (brush.art, &brush.kind, window)
        else {
            return None;
        };
        let space = FitSpace::new(path.into(), width, 1.).ok()?;
        let key = Key::new(brush, &space)?;
        let recent = self.0.borrow();
        let entry = recent.entries.iter().find(|entry| entry.key == key)?;
        Some(entry.footprint.clone())
    }

    pub(super) fn fit<'a>(
        &self,
        brush: &'a Brush<'_>,
        space: &FitSpace<'_>,
        window: Option<[f64; 2]>,
        budget: &mut Budget,
        geometry: &mut ToneGeometry<'a>,
    ) -> Result<Path> {
        // Refit trims are already reflected in the path. Progressive
        // windows and scattered placements have different inputs.
        let (Kind::Stretch, None) = (&brush.kind, window) else {
            return coverage_in(brush, space, window, budget, Some(geometry));
        };
        let Some(key) = Key::new(brush, space) else {
            return coverage_in(brush, space, window, budget, Some(geometry));
        };
        let mut recent = self.0.borrow_mut();
        if let Some(index) = recent.entries.iter().position(|entry| entry.key == key) {
            let entry = &recent.entries[index];
            // A discarded stroke only needs the validated footprint.
            // A device draw can defer its mesh until after mask lookup.
            // The work budget belongs to this stroke alone.
            if let Some(pixel) = geometry.check_only
                && entry.id.checked_pixel.get() == Some(pixel)
            {
                let entry = recent.entries.remove(index).unwrap();
                geometry.verified = Some(entry.clone());
                let footprint = entry.footprint.clone();
                recent.entries.push_back(entry);
                return Ok(footprint);
            }
            let matched = entry.restore(brush, space, budget, geometry)?;
            let entry = recent.entries.remove(index).unwrap();
            if matched {
                let footprint = entry.footprint.clone();
                geometry.layout = Some(entry.id.clone());
                recent.entries.push_back(entry);
                return Ok(footprint);
            }
            recent.bytes -= entry.bytes;
            geometry.pieces.clear();
        }

        let footprint = coverage_in(brush, space, None, budget, Some(geometry))?;
        if footprint.is_empty() {
            return Ok(footprint);
        }
        let mut bytes = size_of::<Rc<Layout>>()
            + size_of::<Layout>()
            + 2 * size_of::<usize>()
            + size_of::<FitId>()
            + 2 * size_of::<usize>()
            + size_of_val(&*key.0)
            + footprint.approximate_bytes_used();
        for piece in &geometry.pieces {
            let stations = &piece.stations;
            bytes += size_of::<Rc<Stations>>()
                + 2 * size_of::<usize>()
                + size_of::<Stations>()
                + stations.corners.capacity() * size_of::<Corner>()
                + stations.runs.capacity() * size_of::<Vec<f32>>()
                + stations
                    .runs
                    .iter()
                    .map(|run| run.capacity() * size_of::<f32>())
                    .sum::<usize>();
        }
        if bytes <= BYTES {
            while recent.entries.len() >= ENTRIES || recent.bytes + bytes > BYTES {
                recent.bytes -= recent.entries.pop_front().unwrap().bytes;
            }
            recent.bytes += bytes;
            let id = geometry.layout.insert(Rc::default()).clone();
            recent.entries.push_back(Rc::new(Layout {
                id,
                key,
                footprint: footprint.clone(),
                stations: geometry.pieces.iter().map(|p| p.stations.clone()).collect(),
                budget: *budget,
                bytes,
            }));
        }
        Ok(footprint)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MeshUse, Profile, ToneMap, tests::test_tone, tone};
    use super::*;
    use skia_safe::PathBuilder;

    #[test]
    fn local_bounds_read_only_a_matching_draw_at_local_precision() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = Path::from_svg("M0 0Q8 8 15 0 M17 1L20 9").unwrap();
        let art = test_tone(|_, _| 64);
        let mut brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            ends: [0., 0.],
            profile: None,
        };
        let local = |brush: &Brush<'_>| layouts.local_footprint(brush, &path, 4., None);
        assert!(local(&brush).is_none());
        assert!(layouts.0.borrow().entries.is_empty());
        tone(
            &brush,
            &path,
            4.,
            0.5,
            None,
            Some((&layouts, MeshUse::Required)),
        )?;
        assert!(local(&brush).is_none());
        tone(
            &brush,
            &path,
            4.,
            2.,
            None,
            Some((&layouts, MeshUse::Required)),
        )?;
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
    fn a_discarded_mesh_needs_a_successful_check_at_the_same_margin() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = Path::from_svg("M2 4H25").unwrap();
        let art = test_tone(|_, _| 127);
        let brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            ends: [0., 0.],
            profile: None,
        };
        let draw = |width, pixel, discarded, window| -> Result<_> {
            let mark = tone(
                &brush,
                &path,
                width,
                pixel,
                window,
                Some((
                    &layouts,
                    if discarded {
                        MeshUse::Discarded
                    } else {
                        MeshUse::Required
                    },
                )),
            )?
            .unwrap();
            let ToneMap::Stretch(passes) = mark.map else {
                unreachable!()
            };
            Ok((mark.footprint, passes.len()))
        };
        let first = draw(8., 1., true, None)?;
        assert_eq!(first.1, 1);
        assert_eq!(draw(8., 1., true, None)?, (first.0.clone(), 0));
        assert_eq!(draw(8., 1., false, None)?, first);
        assert_eq!(draw(8., 2., true, None)?.1, 1);
        assert_eq!(draw(9., 2., true, None)?.1, 1);
        assert_eq!(draw(8., 2., true, Some([0., 1.]))?.1, 1);
        // The outline can fit even when the mesh margin overflows. A
        // failed finish must never turn the next attempt into a hit.
        for _ in 0..2 {
            let err = draw(8., f32::MAX, true, None).unwrap_err();
            assert!(err.to_string().contains("exceeds native coordinates"));
        }
        assert_eq!(draw(8., 2., true, None)?.1, 0);
        Ok(())
    }

    #[test]
    fn a_deferred_mesh_matches_a_fresh_fit_even_after_eviction() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = Path::from_svg("M2 4H25V8M9 2Q40 5 30 20").unwrap();
        let art = test_tone(|x, y| (x * 13 + y * 39) as u8);
        let mut brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            ends: [0.25, 0.5],
            profile: Some(Profile {
                stops: vec![[0., 1.], [0.5, 0.8], [1., 1.]],
            }),
        };
        for (pixel, weight) in [(0.5, 0.8), (0.5, 0.7), (1., 0.7), (2., 0.7)] {
            brush.profile.as_mut().unwrap().stops[1][1] = weight;
            let reuse = Some((&layouts, MeshUse::OnMaskMiss));
            let first = tone(&brush, &path, 8., pixel, None, reuse)?.unwrap();
            assert!(matches!(&first.map, ToneMap::Stretch(_)));
            let mark = tone(&brush, &path, 8., pixel, None, reuse)?.unwrap();
            let ToneMap::Verified(recipe) = &mark.map else {
                panic!("identical verified fit")
            };
            assert!(recipe.passes.get().is_none());
            *layouts.0.borrow_mut() = Recent::default();
            let fresh = tone(&brush, &path, 8., pixel, None, None)?.unwrap();
            let actual = mark.passes()?;
            let expected = fresh.passes()?;
            assert_eq!(actual.len(), 1);
            assert_eq!(actual[0].body.positions, expected[0].body.positions);
            assert_eq!(actual[0].body.texs, expected[0].body.texs);
            let fringe = actual[0].fringe.as_ref().unwrap();
            let other = expected[0].fringe.as_ref().unwrap();
            assert_eq!(fringe.positions, other.positions);
            assert_eq!(fringe.texs, other.texs);
            assert!(std::ptr::eq(actual, mark.passes()?));
        }
        Ok(())
    }

    #[test]
    fn a_hit_restores_outline_cost_but_uses_fresh_tone_and_margin() -> Result<()> {
        let layouts = BrushLayouts::default();
        let path = Path::from_svg("M2 4H25V8M9 2Q40 5 30 20").unwrap();
        let a = test_tone(|_, _| 64);
        let b = test_tone(|_, _| 200);
        let first = Brush {
            art: &a,
            kind: Kind::Stretch,
            ends: [0., 0.],
            profile: None,
        };
        let second = Brush {
            art: &b,
            kind: Kind::Stretch,
            ends: first.ends,
            profile: None,
        };
        let draw = |brush: &Brush<'_>, pixel, cache: Option<&BrushLayouts>| -> Result<_> {
            let mark = tone(
                brush,
                &path,
                8.,
                pixel,
                None,
                cache.map(|c| (c, MeshUse::Required)),
            )?
            .unwrap();
            let ToneMap::Stretch(mut passes) = mark.map else {
                unreachable!()
            };
            let pass = passes.pop().unwrap();
            Ok((
                mark.bounds,
                pass.image.unique_id(),
                pass.fringe.unwrap().positions,
            ))
        };
        let before = draw(&first, 1., Some(&layouts))?;
        let stations = Rc::clone(&layouts.0.borrow().entries[0].stations[0]);
        let after = draw(&second, 2., Some(&layouts))?;
        assert_ne!(before.1, after.1);
        assert_ne!(before.2, after.2);
        assert_eq!(after, draw(&second, 2., None)?);
        let space = FitSpace::new((&path).into(), 8., 2.)?;
        let mut budget = Budget::default();
        let mut geometry = ToneGeometry::default();
        layouts.fit(&second, &space, None, &mut budget, &mut geometry)?;
        assert_eq!(geometry.pieces.len(), 2);
        assert!(Rc::ptr_eq(&stations, &geometry.pieces[0].stations));
        let charged = layouts.0.borrow().entries[0].budget;
        assert!(charged.points > 0.);
        assert_eq!(
            (budget.points, budget.clips),
            (charged.points, charged.clips)
        );
        Ok(())
    }

    #[test]
    fn changes_to_measured_inputs_miss_and_returning_to_a_fit_hits() -> Result<()> {
        let layouts = BrushLayouts::default();
        let art = test_tone(|_, _| 128);
        let mut brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            ends: [0., 0.],
            profile: None,
        };
        let fit = |brush: &Brush<'_>, weight, width, pixel| -> Result<_> {
            let path = PathBuilder::new()
                .move_to((0., 0.))
                .conic_to((8., 1.), (32., 8.), weight)
                .detach();
            let space = FitSpace::new((&path).into(), width, pixel)?;
            let mut geometry = ToneGeometry::default();
            layouts.fit(brush, &space, None, &mut Budget::default(), &mut geometry)?;
            Ok(geometry.pieces.pop().unwrap().stations)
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
        assert!(Rc::ptr_eq(&original, &fit(&brush, 0.5, 4., 1.)?));
        assert_eq!(layouts.0.borrow().entries.len(), 6);
        Ok(())
    }

    #[test]
    fn retention_is_bounded_and_evicted_geometry_can_be_fitted_again() -> Result<()> {
        let layouts = BrushLayouts::default();
        let art = test_tone(|_, _| 128);
        let brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            ends: [0., 0.],
            profile: None,
        };
        let path = Path::from_svg("M1 2H7").unwrap();
        let fit = |width| -> Result<_> {
            let space = FitSpace::new((&path).into(), width, 1.)?;
            layouts.fit(
                &brush,
                &space,
                None,
                &mut Budget::default(),
                &mut ToneGeometry::default(),
            )
        };
        let first = fit(2.)?;
        let original = Rc::downgrade(&layouts.0.borrow().entries[0].stations[0]);
        for index in 1..=ENTRIES {
            fit(2. + index as f32 / 100.)?;
        }
        assert!(original.upgrade().is_none());
        assert_eq!(fit(2.)?, first);
        let recent = layouts.0.borrow();
        assert!(recent.bytes <= BYTES && recent.entries.len() <= ENTRIES);
        assert_eq!(
            recent.bytes,
            recent.entries.iter().map(|e| e.bytes).sum::<usize>()
        );
        Ok(())
    }
}
