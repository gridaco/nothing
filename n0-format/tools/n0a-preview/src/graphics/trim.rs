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
    if has_multiple_subpaths(path) {
        return Err("trim requires a single subpath");
    }
    if start >= end {
        return Ok(BezPath::new());
    }
    if covers_full_turn(start, end) {
        return Ok(path.clone()); // Keep Z and its seam join, including on a zero-length contour.
    }
    let measured = MeasuredContour::new(path)?;
    let mut selected = BezPath::new();
    for (from, to) in turn_ranges(start, end) {
        if from < to {
            append_range(
                &mut selected,
                &measured,
                from * measured.length,
                to * measured.length,
            )?;
        }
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
        if selected.elements().is_empty() {
            selected.move_to(part.start());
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
    fn multiple_subpaths_refuse_even_when_the_interval_is_full_or_empty() {
        for data in ["M0 0 L5 5 M1 2 L3 4", "M0 0 L5 5 Z L8 2"] {
            let path = BezPath::from_svg(data).unwrap();
            for (start, end) in [(0.0, 0.0), (0.1, 0.7), (0.0, 1.0)] {
                assert_eq!(
                    extract(&path, start, end),
                    Err("trim requires a single subpath")
                );
            }
        }
    }
}
