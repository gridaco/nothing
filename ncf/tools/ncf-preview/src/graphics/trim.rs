use kurbo::{BezPath, ParamCurve, ParamCurveArclen, PathEl, PathSeg, TranslateScale};

/// Integrate to a tolerance of 1e-10 of the contour's longest control-box
/// dimension. Invert distance to parameter to 1e-10 of each cut segment's
/// length. Only the location of a cut is approximate; its geometry remains
/// the original line, quadratic, or cubic restricted to that parameter range.
const RELATIVE_ACCURACY: f64 = 1e-10;

pub(super) fn covers_full_turn(start: f64, end: f64) -> bool {
    if start < 0.0 && end > 0.0 {
        return end - start >= 1.0;
    }
    // For decimal lap shifts compare the outer endpoint with inner + 1:
    // 1.4 - 0.4 rounds below 1. Use the exact integer boundary when available.
    let (inner, outer) = if end <= 0.0 {
        (-end, -start)
    } else {
        (start, end)
    };
    if outer.fract() == 0.0 {
        inner <= outer - 1.0
    } else {
        outer >= inner + 1.0
    }
}

pub(super) fn turn_ranges(start: f64, end: f64) -> [(f64, f64); 2] {
    let crosses_seam = start.floor() != end.floor();
    let (start, end) = (start.rem_euclid(1.0), end.rem_euclid(1.0));
    if crosses_seam {
        [(start, 1.0), (0.0, end)]
    } else {
        [(start, end), (0.0, 0.0)]
    }
}

pub(super) fn has_multiple_subpaths(path: &BezPath) -> bool {
    path.elements()
        .windows(2)
        .any(|pair| matches!(pair[1], PathEl::MoveTo(_)) || matches!(pair[0], PathEl::ClosePath))
}

pub(super) fn extract(path: &BezPath, start: f64, end: f64) -> Result<BezPath, &'static str> {
    if start >= end {
        return Ok(BezPath::new());
    }
    if covers_full_turn(start, end) {
        return Ok(path.clone()); // Keep Z and its seam join, including on a zero-length contour.
    }
    if has_multiple_subpaths(path) {
        return extract_compound(path, start, end);
    }
    let measured = MeasuredContour::new(path)?;
    let mut selected = BezPath::new();
    let mut move_to_start = true;
    for (from, to) in turn_ranges(start, end) {
        if from < to {
            append_range(
                &mut selected,
                &mut move_to_start,
                &measured,
                from * measured.length,
                to * measured.length,
            )?;
        }
    }
    Ok(selected)
}

/// One or more laps of a single closed contour. Leave the run open at the
/// two trim endpoints, with every interior seam a join of the same piece.
pub(super) fn laps(path: &BezPath, seam: f64, span: f64) -> Result<BezPath, &'static str> {
    let measured = MeasuredContour::new(path)?;
    let mut selected = BezPath::new();
    let mut move_to_start = true;
    let end = seam + span;
    for pass in 0..end.ceil() as usize {
        let from = if pass == 0 { seam } else { 0.0 };
        let to = (end - pass as f64).min(1.0);
        append_range(
            &mut selected,
            &mut move_to_start,
            &measured,
            from * measured.length,
            to * measured.length,
        )?;
    }
    Ok(selected)
}

fn extract_compound(path: &BezPath, start: f64, end: f64) -> Result<BezPath, &'static str> {
    // The SVG parser inserts a move before any command following Z, so each
    // slice also has its own implicit closing segment in the length measure.
    let mut contours = Vec::new();
    let mut common_scale: f64 = 0.0;
    let elements = path.elements();
    let mut origins = elements
        .iter()
        .enumerate()
        .filter_map(|(i, element)| matches!(element, PathEl::MoveTo(_)).then_some(i))
        .chain(std::iter::once(elements.len()))
        .peekable();
    while let Some(from) = origins.next() {
        let Some(&to) = origins.peek() else { break };
        let subpath = BezPath::from_vec(elements[from..to].to_vec());
        let measured = MeasuredContour::new(&subpath)?;
        if measured.length > 0.0 {
            let scale = measured.to_local.scale;
            common_scale = common_scale.max(scale);
            contours.push((subpath, measured));
        }
    }

    // Each contour was normalized independently for integration. Convert to
    // one common unit before accumulating so the weights are local distances.
    let mut total = 0.0;
    let mut offsets = Vec::with_capacity(contours.len());
    for (_, measured) in &contours {
        let length = measured.length * (measured.to_local.scale / common_scale);
        let next = total + length;
        if !next.is_finite() || next == total {
            return Err("contour stretches exceed preview precision");
        }
        offsets.push((total, next, length));
        total = next;
    }

    let mut selected = BezPath::new();
    for ((subpath, measured), (offset, next, length)) in contours.into_iter().zip(offsets) {
        let from = offset / total;
        let to = next / total;
        if end <= from || start >= to {
            continue;
        }
        if start <= from && end >= to {
            for element in subpath {
                selected.push(element);
            }
            continue;
        }
        let distance = |position: f64| {
            if position <= from {
                0.0
            } else if position >= to {
                measured.length
            } else {
                ((position * total - offset) / length) * measured.length
            }
        };
        let mut move_to_start = true;
        append_range(
            &mut selected,
            &mut move_to_start,
            &measured,
            distance(start),
            distance(end),
        )?;
    }
    Ok(selected)
}

/// One local arc-length measure for both stroke cuts and attachment points.
pub(super) struct MeasuredContour {
    pub(super) segments: Vec<MeasuredSegment>,
    pub(super) length: f64,
    pub(super) to_local: TranslateScale,
}

pub(super) struct MeasuredSegment {
    pub(super) element: usize,
    pub(super) offset: f64,
    pub(super) length: f64,
    pub(super) curve: PathSeg,
    measure: PathSeg,
}

impl MeasuredContour {
    // The caller has established that there is at most one subpath.
    pub(super) fn new(path: &BezPath) -> Result<Self, &'static str> {
        let bounds = path.control_box();
        if !path.is_finite() {
            return Err("contour dimensions exceed preview precision");
        }
        let scale = numerical_scale(
            bounds
                .x0
                .abs()
                .max(bounds.x1.abs())
                .max(bounds.y0.abs())
                .max(bounds.y1.abs()),
        );
        let to_local = TranslateScale::scale(1.0 / scale);
        let normalized;
        let path = if scale == 1.0 {
            path
        } else {
            normalized = TranslateScale::scale(scale) * path;
            // Widely separated scales may exceed the dynamic range of one
            // measure. Refuse a lossy conversion instead of dropping a segment.
            if !normalized
                .iter()
                .zip(path.iter())
                .all(|(a, b)| to_local * a == b)
            {
                return Err("contour dimensions exceed preview precision");
            }
            &normalized
        };
        let bounds = path.control_box();
        let extent = bounds.width().max(bounds.height());
        if !extent.is_finite() {
            return Err("contour dimensions exceed preview precision");
        }
        let accuracy = (extent * RELATIVE_ACCURACY).max(f64::MIN_POSITIVE);
        let mut segments = Vec::new();
        let mut offset = 0.0;
        for element in 1..path.elements().len() {
            let Some(curve) = path.get_seg(element) else {
                continue;
            };
            // Degree elevation preserves t, including for a quadratic with
            // coincident controls whose analytic arclength is ill-conditioned.
            let measure = match curve {
                PathSeg::Quad(q) => PathSeg::Cubic(q.raise()),
                _ => curve,
            };
            let length = measure.arclen(accuracy);
            if length > 0.0 {
                if offset + length == offset {
                    return Err("contour stretches exceed preview precision");
                }
                segments.push(MeasuredSegment {
                    element,
                    offset,
                    length,
                    curve,
                    measure,
                });
            }
            offset += length;
            if !offset.is_finite() {
                return Err("contour length exceeds preview precision");
            }
        }
        Ok(Self {
            segments,
            length: offset,
            to_local,
        })
    }
}

/// Keep Bézier differences, squared speeds and extrema equations away from
/// overflow and underflow. A power of two preserves each control exactly.
pub(super) fn numerical_scale(magnitude: f64) -> f64 {
    if !magnitude.is_finite() || magnitude == 0.0 || (1e-60..=1e60).contains(&magnitude) {
        1.0
    } else {
        2.0_f64.powi(-magnitude.log2().floor().clamp(-1022.0, 1023.0) as i32)
    }
}

impl MeasuredSegment {
    pub(super) fn parameter(&self, distance: f64) -> f64 {
        if distance <= self.offset {
            0.0
        } else if distance >= self.offset + self.length {
            1.0
        } else {
            let accuracy = (self.length * RELATIVE_ACCURACY).max(f64::MIN_POSITIVE);
            self.measure
                .inv_arclen(distance - self.offset, accuracy)
                .clamp(0.0, 1.0)
        }
    }
}

fn append_range(
    selected: &mut BezPath,
    move_to_start: &mut bool,
    measured: &MeasuredContour,
    start: f64,
    end: f64,
) -> Result<(), &'static str> {
    for entry in &measured.segments {
        let offset = entry.offset;
        let next = offset + entry.length;
        let left = start.max(offset);
        let right = end.min(next);
        if left >= right {
            continue;
        }
        let segment = entry.curve;
        let part = if left == offset && right == next {
            segment
        } else {
            segment.subsegment(entry.parameter(left)..entry.parameter(right))
        };
        let part = measured.to_local * part;
        if !part.is_finite() {
            return Err("trimmed coordinates exceed preview precision");
        }
        if *move_to_start {
            selected.move_to(part.start());
            *move_to_start = false;
        }
        selected.push(part.as_path_el()); // Interior joins share the same subpath.
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Point;

    fn near(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
    }

    #[test]
    fn cubic_with_cubed_parameter_ends_at_half_distance() {
        let path = BezPath::from_svg("M0 0 C0 0 0 0 80 0").unwrap();
        let cut = extract(&path, 0.0, 0.5).unwrap();
        let PathSeg::Cubic(part) = cut.segments().next().unwrap() else {
            panic!("expected a cubic");
        };
        near(part.end().x, 40.0);
        near(part.eval(0.5).x, 5.0);
    }

    #[test]
    fn quadratic_endpoints_satisfy_the_independent_distance_integral() {
        // x(t)=60t, y(t)=60t². Integrate 60 sqrt(1+4t²) analytically.
        let length = |t: f64| 30.0 * t * (1.0 + 4.0 * t * t).sqrt() + 15.0 * (2.0 * t).asinh();
        let path = BezPath::from_svg("M0 0 Q30 0 60 60").unwrap();
        let cut = extract(&path, 0.17, 0.83).unwrap();
        let PathSeg::Quad(part) = cut.segments().next().unwrap() else {
            panic!("expected a quadratic");
        };
        for (point, fraction) in [(part.start(), 0.17), (part.end(), 0.83)] {
            let t = point.x / 60.0;
            near(point.y, 60.0 * t * t);
            near(length(t), fraction * length(1.0));
        }
    }

    #[test]
    fn rounded_route_retains_its_interior_curves_and_joins() {
        let path =
            BezPath::from_svg("M0 0 L20 0 Q30 0 30 10 L30 20 C30 25 35 30 40 30 L60 30").unwrap();
        let cut = extract(&path, 0.1, 0.9).unwrap();
        let [
            PathEl::MoveTo(start),
            PathEl::LineTo(_),
            PathEl::QuadTo(..),
            PathEl::LineTo(_),
            PathEl::CurveTo(..),
            PathEl::LineTo(end),
        ] = cut.elements()
        else {
            panic!("unexpected geometry: {:?}", cut.elements());
        };
        assert!(0.0 < start.x && start.x < 20.0 && start.y == 0.0);
        assert!(40.0 < end.x && end.x < 60.0 && end.y == 30.0);
        assert_eq!(cut.elements()[2..5], path.elements()[2..5]);
    }

    #[test]
    fn closed_path_includes_return_segment_and_a_partial_cut_can_end_at_the_seam() {
        let path = BezPath::from_svg("M0 0 L30 0 L30 40 Z").unwrap();
        assert_eq!(extract(&path, 0.0, 1.0).unwrap(), path);
        let last = extract(&path, 0.75, 1.0).unwrap();
        let [PathEl::MoveTo(start), PathEl::LineTo(end)] = last.elements() else {
            panic!("expected an open segment with two caps");
        };
        near(start.x, 18.0);
        near(start.y, 24.0);
        assert_eq!(*end, Point::ORIGIN);
        assert!(extract(&path, 0.5, 0.5).unwrap().is_empty());
        assert!(extract(&path, 0.8, 0.2).unwrap().is_empty());
    }

    #[test]
    fn zero_length_curves_contribute_no_distance() {
        let path = BezPath::from_svg("M5 6 Q5 6 5 6 C5 6 5 6 5 6 L5 6").unwrap();
        assert!(extract(&path, 0.2, 0.9).unwrap().elements().is_empty());
    }

    #[test]
    fn compound_measure_weights_contours_in_the_same_local_units() {
        let path = BezPath::from_svg("M0 1e80 L100 1e80 M0 0 L300 0").unwrap();
        let cut = extract(&path, 0.125, 0.625).unwrap();
        assert_eq!(
            cut,
            BezPath::from_svg("M50 1e80 L100 1e80 M0 0 L150 0").unwrap()
        );
    }

    #[test]
    fn compound_measure_handles_totals_larger_than_f64() {
        let path = BezPath::from_svg("M0 0 L1e308 0 M0 1 L1e308 1").unwrap();
        let cut = extract(&path, 0.25, 0.75).unwrap();
        assert_eq!(
            cut,
            BezPath::from_svg("M5e307 0 L1e308 0 M0 1 L5e307 1").unwrap()
        );
    }
}
