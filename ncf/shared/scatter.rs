//! Level 2 scatter placement. Both painters measure the authored path.
//! Trimming selects whole copies without changing their positions or facing.

/// Combine the alpha of distinct copies before applying the stroke paint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Overlap {
    Accumulate,
    Max,
}

impl Overlap {
    pub fn parse(value: Option<&str>) -> Option<Self> {
        match value {
            None | Some("accumulate") => Some(Self::Accumulate),
            Some("max") => Some(Self::Max),
            _ => None,
        }
    }

    /// Both inputs are coverages in [0, 1]. Keep fractional values until
    /// the complete mask has been sampled, including very faint tips.
    pub fn combine(self, a: f32, b: f32) -> f32 {
        match self {
            Self::Accumulate => a + (1. - a) * b,
            Self::Max => a.max(b),
        }
    }
}

/// Sample the PNG's alpha in artwork coordinates. The outer half pixels
/// repeat the edge samples, and the area beyond the box is transparent.
pub fn sample(alpha: &[u8], [width, height]: [usize; 2], [x, y]: [f64; 2]) -> f32 {
    if !(0.0..width as f64).contains(&x) || !(0.0..height as f64).contains(&y) {
        return 0.;
    }
    let axis = |v: f64, n: usize| {
        let pos = (v - 0.5).clamp(0., (n - 1) as f64);
        let i = pos as usize;
        (i, (i + 1).min(n - 1), (pos - i as f64) as f32)
    };
    let (left, right, u) = axis(x, width);
    let (top, bottom, v) = axis(y, height);
    let row = |j: usize| {
        let a = f32::from(alpha[j * width + left]);
        let b = f32::from(alpha[j * width + right]);
        a + (b - a) * u
    };
    let first = row(top);
    (first + (row(bottom) - first) * v) / 255.
}

/// Absolute placement and independently sampled variation for this frame.
#[derive(Clone, Copy)]
pub struct Pattern {
    pub spacing: f64,
    pub phase: f64,
    pub variation: Variation,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Variation {
    seed: u32,
    size: f64,
    angle: f64,
}

/// In contour units, a multiplier of the width, and clockwise degrees
/// relative to the orientation selected by the brush.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub distance: f64,
    pub scale: f64,
    pub rotation: f64,
}

impl Variation {
    pub fn new(seed: Option<&str>, size: f64, angle: f64) -> Result<Self, &'static str> {
        let digits = seed.unwrap_or("0");
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err("invalid seed");
        }
        let seed = digits.parse::<u32>().map_err(|_| "invalid seed")?;
        if !(0.0..=1.0).contains(&size) {
            return Err("invalid size-variation");
        }
        if !angle.is_finite() || angle < 0.0 {
            return Err("invalid angle-variation");
        }
        Ok(Self { seed, size, angle })
    }

    pub fn max_scale(self) -> f64 {
        1. + self.size
    }

    fn active(self) -> bool {
        self.size != 0. || self.angle != 0.
    }

    fn at(self, subpath: u32, index: i64, distance: f64) -> Placement {
        let mut copy = Placement {
            distance,
            scale: 1.,
            rotation: 0.,
        };
        if self.active() {
            // Feed both halves of the signed index in a specified order.
            // No state advances when another mark is hidden or an amount
            // is zero. Channel 0 is angle, channel 1 is size.
            let key = [self.seed, subpath, index as u32, (index >> 32) as u32]
                .into_iter()
                .fold(0, mix);
            let draw = |channel| f64::from(mix(key, channel)) / 2_147_483_648. - 1.;
            copy.rotation = (self.angle * draw(0)) % 360.;
            copy.scale += self.size * draw(1);
        }
        copy
    }
}

/// Fixed 32-bit arithmetic for brush variation. The finalizer is fmix32.
fn mix(state: u32, input: u32) -> u32 {
    let mut x = (state ^ input).wrapping_add(0x9e37_79b9);
    x = (x ^ (x >> 16)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}

fn tolerance(length: f64, spacing: f64) -> f64 {
    1e-5 * length.min(spacing)
}

/// Intersect a compound trim with one positive-length contour. A cut at
/// a pen lift must not give the adjacent contour a tiny visible sliver
/// and therefore a whole new copy. Only internal joins need this guard.
pub fn interval(
    [start, end]: [f64; 2],
    [from, to]: [f64; 2],
    total: f64,
    spacing: f64,
) -> Option<[f64; 2]> {
    if to <= from || end <= start {
        return None;
    }
    let length = to - from;
    let eps = tolerance(length, spacing);
    let lo = start * total - from;
    let hi = end * total - from;
    if (from > 0. && hi <= eps) || (to < total && lo >= length - eps) {
        return None;
    }
    let bounds = [lo.max(0.), hi.min(length)];
    (bounds[0] < bounds[1]).then_some(bounds)
}

/// Placements in slot order on one original contour. A closed interval may
/// wrap through the seam. Repeated visits to a slot produce just one copy.
pub fn placements(
    length: f64,
    [start, end]: [f64; 2],
    closed: bool,
    Pattern {
        spacing,
        phase,
        variation,
    }: Pattern,
    subpath: usize,
    limit: usize,
) -> Result<Vec<Placement>, &'static str> {
    const TOO_MANY: &str = "brush spacing places too many copies";
    if !spacing.is_finite() || spacing <= 0. {
        return Err("brush spacing must be positive");
    }
    if ![phase, length, start, end].iter().all(|v| v.is_finite()) {
        return Err("scatter needs finite phase, length and trim distances");
    }
    let mut result = Vec::new();
    if length <= 0. || end <= start {
        return Ok(result);
    }
    // Reduce only after sampling the scalar track. A key one spacing
    // farther along must travel through every intermediate position.
    let origin = phase.rem_euclid(spacing);
    // Decimal periods and sampled splines can round to either side of
    // a period. Interpolation can miss by more than one ulp.
    // Bound the snap by a billionth of a slot even after long travel.
    let rounding = (phase.abs().max(spacing) * 1e-12).min(spacing * 1e-9);
    let origin = if origin <= rounding || spacing - origin <= rounding {
        0.
    } else {
        origin
    };
    // Reducing phase is only for locating the first visible slot. In
    // distance = phase + k * spacing, k stays with the traveling copy.
    // Recover the signed period after snapping the decimal remainder.
    // Reserve two fractional bits to distinguish a period from its neighbor.
    // Uniform marks never need the quotient, even at extreme phases.
    let periods = if variation.active() {
        let turns = phase / spacing;
        if turns.abs() >= (1_u64 << 51) as f64 {
            return Err("brush phase exceeds variation precision");
        }
        (turns - origin / spacing).round() as i64
    } else {
        0
    };
    let subpath = u32::try_from(subpath).map_err(|_| "too many brush subpaths")?;
    let mut last_slot = None;
    let mut count = 0;
    // Bound the tolerance by the spacing to avoid spanning
    // adjacent slots. Never move a retained center to a moving trim edge.
    let eps = tolerance(length, spacing);
    // A lap that measures an integer number of steps has that many
    // slots at every phase. A blanket exclusion band would lose the
    // last one just before a period ends, then restore it at zero.
    let steps = (length / spacing).round();
    let whole_steps = steps >= 1. && (steps * spacing - length).abs() <= eps;
    let mut include = |lo: f64, hi: f64| -> Result<(), &'static str> {
        // Skip hidden copies analytically. Advance by integer index to keep
        // the very same center at every sample, even after a long trim.
        let first = ((lo - origin) / spacing).ceil().max(0.);
        let last = ((hi - origin) / spacing).floor();
        if last < first {
            return Ok(());
        }
        // Above this value adjacent integer indices are indistinguishable.
        if last >= 9_007_199_254_740_992. || last - first > limit as f64 {
            return Err(TOO_MANY);
        }
        for i in first as u64..=last as u64 {
            let distance = origin + i as f64 * spacing;
            if closed {
                // The seam belongs to the start. For a lap with a
                // partial last spacing the outgoing slot disappears
                // as soon as it reaches the end, even at nonzero phase.
                let past_end = if whole_steps {
                    i as f64 >= steps
                } else {
                    distance >= length - eps
                };
                if past_end {
                    continue;
                }
            }
            // For a nearly complete lap the two tolerance bands can
            // touch the same slot. The seam window was emitted first.
            if last_slot == Some(i) {
                continue;
            }
            last_slot = Some(i);
            if count == limit {
                return Err(TOO_MANY);
            }
            count += 1;
            // A retained final slot at or beyond a closed seam uses the
            // start's outgoing tangent, but keeps its own index and draw.
            let distance = if closed && distance >= length {
                0.
            } else {
                distance.min(length)
            };
            let copy = variation.at(subpath, i as i64 - periods, distance);
            if copy.scale > 0. {
                result.push(copy);
            }
        }
        Ok(())
    };
    if !closed {
        let lo = start.max(0.);
        let hi = end.min(length);
        if lo < hi {
            include(lo - eps, hi + eps)?;
        }
    } else if end - start >= length - 2. * eps {
        include(0., length + eps)?;
    } else {
        // Expand before splitting. Either cut can touch a center on
        // the other side of the seam. Visit slots in authored order.
        let span = end - start;
        let start = start.rem_euclid(length);
        let lo = start - eps;
        let hi = start + span + eps;
        if lo <= 0. {
            include(0., hi)?;
            include(length + lo, length + eps)?;
        } else if hi >= length {
            include(0., hi - length)?;
            include(lo, length + eps)?;
        } else {
            include(lo, hi)?;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Keep every original placement test on the unvaried path.
    fn centers(
        length: f64,
        window: [f64; 2],
        closed: bool,
        spacing: f64,
        phase: f64,
        limit: usize,
    ) -> Result<Vec<f64>, &'static str> {
        let pattern = Pattern {
            spacing,
            phase,
            variation: Variation::default(),
        };
        Ok(placements(length, window, closed, pattern, 0, limit)?
            .into_iter()
            .map(|c| c.distance)
            .collect())
    }

    #[test]
    fn stable_draws_match_the_independent_reference() {
        // Seed, subpath, signed copy, angle word, size word.
        for (seed, subpath, index, angle, size) in [
            (0, 0, 0, 2175549128u32, 2579251332u32),
            (1701, 0, -1, 1138572965, 3966688248),
            (1701, 0, 0, 4213638128, 1420230709),
            (1701, 0, 6, 4139517408, 2891547278),
            (1701, 0, 4294967296, 667388800, 1348794039),
            (1701, 1, 0, 3258427559, 3381279673),
        ] {
            let setup = Variation {
                seed,
                size: 1.,
                angle: 1.,
            };
            let copy = setup.at(subpath, index, 0.);
            assert_eq!(copy.rotation, f64::from(angle) / 2147483648. - 1.);
            assert_eq!(copy.scale, f64::from(size) / 2147483648.);
            let turn = Variation { size: 0., ..setup }.at(subpath, index, 0.);
            let grow = Variation { angle: 0., ..setup }.at(subpath, index, 0.);
            assert_eq!((turn.rotation, turn.scale), (copy.rotation, 1.));
            assert_eq!((grow.rotation, grow.scale), (0., copy.scale));
        }
    }

    #[test]
    fn size_and_rotation_follow_the_signed_copy_across_a_period() {
        let variation = Variation::new(Some("1701"), 0.35, 66.).unwrap();
        for (phase, spacing) in [
            (-97., 96.),
            (-96., 96.),
            (-95., 96.),
            (-1., 96.),
            (0., 96.),
            (1., 96.),
            (95., 96.),
            (96., 96.),
            (97., 96.),
            (216., 107.),
            (216., 108.),
            (216., 109.),
            (100., 101.),
            (100., 100.),
            (100., 99.),
        ] {
            let d = phase + 6. * spacing;
            let pattern = Pattern {
                spacing,
                phase,
                variation,
            };
            let at = placements(1200., [d - 10., d + 10.], false, pattern, 0, 1).unwrap();
            assert_eq!(at, [variation.at(0, 6, d)]);
            let all = placements(1200., [0., 1200.], false, pattern, 0, 20).unwrap();
            assert!(all.contains(&at[0]));
        }
    }

    #[test]
    fn a_wrapped_selection_and_decimal_phase_keep_the_original_index() {
        let variation = Variation::new(Some("1701"), 0.35, 66.).unwrap();
        for (phase, k) in [(0.3, -3), (-0.3, 3), (0., 0)] {
            let pattern = Pattern {
                spacing: 0.1,
                phase,
                variation,
            };
            let at = placements(1., [0.96, 1.04], true, pattern, 1, 1).unwrap();
            assert_eq!(at, [variation.at(1, k, 0.)]);
            let lap = placements(1., [0.96, 2.04], true, pattern, 1, 10).unwrap();
            assert_eq!(lap.len(), 10);
            assert_eq!(lap[0], at[0]);
        }
    }

    #[test]
    fn spline_rounding_keeps_the_entering_copy_and_its_seed() {
        // At frame 2 of 10, phase 0..500 on spline (0,0,1,1) is 100.
        // A numerical solve can land at 99.99999999998715 instead.
        let variation = Variation::new(Some("1701"), 0.35, 66.).unwrap();
        for closed in [false, true] {
            let row = |phase| {
                let pattern = Pattern {
                    spacing: 100.,
                    phase,
                    variation,
                };
                placements(300., [0., 300.], closed, pattern, 0, 4).unwrap()
            };
            for phase in [99.99999999998715, 100.00000000001285] {
                assert_eq!(row(phase), row(100.));
                assert_eq!(row(-phase), row(-100.));
            }
            assert_eq!(row(100.)[0], variation.at(0, -1, 0.));
            assert_eq!(row(100.).len(), if closed { 3 } else { 4 });
        }
    }

    #[test]
    fn variation_limits_leave_uniform_strokes_unchanged() {
        for bad in ["", "1.5", "-1", "+1", "4294967296", " 42"] {
            assert!(Variation::new(Some(bad), 0., 0.).is_err());
        }
        assert!(Variation::new(None, -1., 0.).is_err());
        assert!(Variation::new(None, 1.01, 1.).is_err());
        assert!(Variation::new(None, 1., -1.).is_err());
        let uniform = Variation::new(Some("4294967295"), 0., 0.).unwrap();
        let row = |variation| {
            placements(
                100.,
                [0., 100.],
                false,
                Pattern {
                    spacing: 10.,
                    phase: 1e30,
                    variation,
                },
                0,
                11,
            )
        };
        assert_eq!(row(uniform), row(Variation::default()));
        assert!(row(Variation::new(None, 1., 0.).unwrap()).is_err());
    }

    #[test]
    fn each_tip_contributes_once_before_the_paint() {
        let over = Overlap::parse(None).unwrap();
        assert_eq!(over, Overlap::Accumulate);
        assert_eq!(Overlap::parse(Some("accumulate")), Some(over));
        assert_eq!(Overlap::parse(Some("max")), Some(Overlap::Max));
        assert_eq!(Overlap::parse(Some("")), None);
        for (rule, expected) in [(over, 0.875), (Overlap::Max, 0.5)] {
            assert_eq!(rule.combine(rule.combine(0.5, 0.5), 0.5), expected);
            assert_eq!(rule.combine(0.5, 0.), 0.5);
            assert_eq!(rule.combine(1., 0.5), 1.);
        }
        let faint = (0..512).fold(0., |a, _| over.combine(a, 1. / 255.));
        assert!((faint - (1. - (254.0_f64 / 255.).powi(512)) as f32).abs() < 1e-6);
    }

    #[test]
    fn the_tips_box_contains_the_outer_half_pixels() {
        let at = |x, y| sample(&[255, 0, 0, 0], [2, 2], [x, y]);
        assert_eq!(at(0.1, 0.1), 1.);
        assert_eq!(at(1., 1.), 0.25);
        assert_eq!(at(-0.01, 0.1), 0.);
        assert_eq!(at(0.1, 2.), 0.);
        assert_eq!(sample(&[128], [1, 1], [0.9, 0.9]), 128. / 255.);
    }

    #[test]
    fn trim_never_renumbers_a_copy() {
        let at = |window| centers(200., window, false, 50., 0., 5).unwrap();
        assert_eq!(at([0., 200.]), [0., 50., 100., 150., 200.]);
        assert_eq!(at([20., 120.]), [50., 100.]);
        assert!(at([21., 42.]).is_empty());
        assert!(at([100., 100.]).is_empty());
        assert_eq!(at([50., 100.]), [50., 100.]);
        assert_eq!(at([49.99999, 100.]), [50., 100.]);
    }

    #[test]
    fn decimal_periods_keep_the_first_center() {
        let row = |phase| centers(1., [0., 1.], false, 0.1, phase, 11).unwrap();
        assert_eq!(row(0.3), row(0.));
        assert_eq!(row(-0.3), row(0.));
        assert_eq!(row(1e-12)[0], 1e-12);
    }

    #[test]
    fn phase_is_signed_and_periodic_after_interpolation() {
        for p in [10., 60., -40.] {
            assert_eq!(
                centers(200., [22., 160.], false, 50., p, 3).unwrap(),
                [60., 110., 160.]
            );
        }
        assert_eq!(centers(200., [0., 40.], false, 50., 25., 1).unwrap(), [25.]);
    }

    #[test]
    fn each_original_slot_survives_a_lap_at_most_once() {
        let at = |window| centers(480., window, true, 120., 0., 4).unwrap();
        assert_eq!(at([120., 599.99999]), [0., 120., 240., 360.]);
        assert_eq!(at([60., 540.]), [0., 120., 240., 360.]);
        assert_eq!(at([60., 1060.]), [0., 120., 240., 360.]);
        assert_eq!(at([-130., 20.]), [0., 360.]);
        assert_eq!(at([350., 480.]), [0., 360.]);
        assert_eq!(
            centers(480., [450., 630.], true, 100., 64., 3).unwrap(),
            [64., 464.]
        );
    }

    #[test]
    fn cuts_at_pen_lifts_do_not_expose_the_next_contour() {
        let a = 24.0999984741;
        let b = 24.1000061035;
        let len = a + b;
        assert_eq!(interval([0., 0.5], [a, len], len, 40.), None);
        assert_eq!(interval([0.5, 1.], [0., b], len, 40.), None);
        assert!(interval([0., 0.501], [a, len], len, 40.).is_some());
        assert!(interval([0., 1e-8], [0., a], len, 40.).is_some());
        assert!(interval([1. - 1e-8, 1.], [a, len], len, 40.).is_some());
    }

    #[test]
    fn closed_cuts_reach_across_the_seam_once() {
        let row = |window, phase| centers(400., window, true, 100., phase, 4).unwrap();
        assert_eq!(row([300., 399.9994], 0.), [0., 300.]);
        assert_eq!(row([300., 399.998], 0.), [300.]);
        assert_eq!(row([0., 1.], -0.0001), [399.9999]);
        assert!(row([0.002, 1.], -0.0001).is_empty());
        assert_eq!(row([0.0005, 399.9994], 0.), [0., 100., 200., 300.]);
        assert_eq!(row([399.9994, 400.0006], 0.), [0.]);
        assert!(row([0., 0.], 0.).is_empty());
    }

    #[test]
    fn a_retained_final_slot_uses_the_start_frame_with_its_own_draw() {
        let variation = Variation::new(Some("1701"), 0.35, 66.).unwrap();
        // Slot 4 lands at 400 exactly. Slot -1 lands at 400.0004.
        for (phase, k) in [(-0.0008, 4), (500.0006, -1)] {
            let pattern = Pattern {
                spacing: 100.0002,
                phase,
                variation,
            };
            let seam = variation.at(1, k, 0.);
            let lap = placements(400., [0., 400.], true, pattern, 1, 4).unwrap();
            assert_eq!(lap.len(), 4);
            assert_eq!(lap[3], seam);
            for window in [[399., 401.], [0., 1.], [399., 400.]] {
                let cut = placements(400., window, true, pattern, 1, 1).unwrap();
                assert_eq!(cut, [seam]);
            }
            let open = placements(400., [399., 400.], false, pattern, 1, 1).unwrap();
            assert_eq!(open, [variation.at(1, k, 400.)]);
        }
    }

    #[test]
    fn a_closed_endpoint_has_one_owner_even_with_phase() {
        for length in [399.99996, 400., 400.00004] {
            for phase in [-0.0001, -0.00001, 0., 0.00001, 0.0001] {
                let row = centers(length, [0., length], true, 100., phase, 4).unwrap();
                assert_eq!(row.len(), 4);
            }
        }
        for length in [481.19999, 481.2, 481.20001220703125] {
            let row = |closed| centers(length, [0., length], closed, 120., 1.2, 5).unwrap();
            assert_eq!(row(true).len(), 4);
            assert_eq!(row(false).len(), 5);
        }
        assert_eq!(
            centers(481.202, [0., 481.202], true, 120., 1.2, 5)
                .unwrap()
                .len(),
            5
        );
        assert_eq!(centers(1e6, [0., 0.99998], false, 1., 0., 1).unwrap(), [0.]);
        assert_eq!(
            centers(1e6, [0., 0.999999], false, 1., 0., 2).unwrap(),
            [0., 1.]
        );
    }

    #[test]
    fn bounds_apply_to_visible_slots_and_bad_numbers_are_rejected() {
        assert_eq!(
            centers(1e9, [1e9 - 1., 1e9], false, 1., 0., 2).unwrap(),
            [1e9 - 1., 1e9]
        );
        assert!(centers(1e9, [0., 1e9], false, 1., 0., 2).is_err());
        assert!(centers(20., [0., 20.], false, 1e-300, 0., 3).is_err());
        assert!(centers(20., [0., 20.], false, 0., 0., 3).is_err());
        assert!(centers(20., [0., 20.], false, 5., f64::NAN, 3).is_err());
    }
}
