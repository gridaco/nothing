//! A scattered brush: whole copies of the artwork at even distances along the
//! path as it is written, not along the trimmed pieces a stretch refits.
use super::{
    ToneMark,
    artwork::Art,
    distance::Route,
    fit::FitSpace,
    placement::{self, Pattern, Placement, Variation},
    polygons::{Budget, POINTS, polygon_points},
};
use crate::render::ncf::{
    Element,
    geometry::{boxed_geometry, corner_radii},
    moment::Moment,
    pixel_grid::PixelGrid,
    place,
};
use anyhow::{Result, bail, ensure};
use kurbo::BezPath;
use nothing_format::ncf::{UnqualifiedAttributes, curve};
use nothing_picture::{Overlap, Place};
use skia_safe::{IRect, Matrix, Path, PathBuilder, Point, Rect, RoundOut};

/// Most copies one scattered piece may place.
const COPIES: usize = 65_536;
/// Most pixels a scattered mark of tonal artwork may cover.
const PIXELS: usize = 16_777_216;
/// Most times the copies of a scattered mark may cover a pixel, over all
/// pixels.
const VISITS: u64 = 67_108_864;

/// Place whole copies at fixed distances from each authored subpath's start.
pub(super) struct Scatter {
    pub(super) spacing: f64,
    pub(super) phase: f64,
    pub(super) orient: bool,
    pub(super) overlap: Overlap,
    pub(super) variation: Variation,
}

impl Scatter {
    /// The sampled scattering of a brush.
    pub(super) fn of(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<Self> {
        ensure!(
            node.has_unqualified_attribute("spacing"),
            "{}",
            ctx.error(node, "a scatter brush needs spacing")
        );
        // Keep both distances at sample precision until placement
        // reduces the phase. Narrowing a long-running offset to f32
        // here can shift a copy by half a period or more.
        let spacing = ctx.sample.scalar(node, "spacing", None)?;
        ensure!(
            spacing > 0.,
            "{}",
            ctx.error(node, "brush spacing must be positive")
        );
        let orient = match ctx.string(node, "orient", "none")?.as_str() {
            "auto" => true,
            "none" => false,
            other => bail!(
                "{}",
                ctx.error(node, format!("unknown brush orient {other}"))
            ),
        };
        let phase = ctx.sample.scalar(node, "phase", Some(0.))?;
        let overlap = match ctx.sample.optional_string(node, "overlap")?.as_deref() {
            None | Some("accumulate") => Overlap::Accumulate,
            Some("max") => Overlap::Strongest,
            Some(other) => bail!(
                "{}",
                ctx.error(node, format!("unknown brush overlap {other:?}"))
            ),
        };
        let seed = ctx.sample.optional_string(node, "seed")?;
        let size = ctx.sample.scalar(node, "size-variation", Some(0.))?;
        let angle = ctx.sample.scalar(node, "angle-variation", Some(0.))?;
        let variation = Variation::new(seed.as_deref(), size, angle)
            .map_err(|message| ctx.error(node, message))?;
        Ok(Self {
            spacing,
            phase,
            orient,
            overlap,
            variation,
        })
    }

    /// Place the copies a trim selects. Tonal artwork also needs to know
    /// where each one stands.
    pub(super) fn lay(
        &self,
        (out, mut copies): (&mut PathBuilder, Option<&mut Vec<Place>>),
        (art, outline): (&Art, &Path),
        path: &BezPath,
        space: &FitSpace,
        window: Option<[f64; 2]>,
        budget: &mut Budget,
    ) -> Result<()> {
        let &Self {
            spacing,
            phase,
            orient,
            variation,
            ..
        } = self;
        let contours = Route::measure(path, budget)?;
        let total: f64 = contours.iter().map(|route| route.length).sum();
        ensure!(total.is_finite(), "nonfinite measured path length");
        let [start, end] = window.unwrap_or([0., 1.]);
        let mut offset = 0.;
        // Number the original nonempty subpaths before trim. A hidden
        // first subpath still contributes to every later copy's ID.
        for (subpath, contour) in contours.iter().enumerate() {
            let length = contour.length;
            let from = offset;
            offset += length;
            let interval = if [start, end] == [0., 1.] {
                [0., length]
            } else if contours.len() == 1 {
                // A single closed contour may cross the seam.
                [start * length, end * length]
            } else {
                let Some(bounds) =
                    placement::interval([start, end], [from, offset], total, spacing)
                else {
                    continue;
                };
                bounds
            };
            let placements = placement::placements(
                length,
                interval,
                contour.closed,
                Pattern {
                    spacing,
                    phase,
                    variation,
                },
                subpath,
                COPIES,
            )
            .map_err(anyhow::Error::msg)?;
            if !placements.is_empty() {
                place_copies(
                    (out, copies.as_deref_mut()),
                    art,
                    outline,
                    contour,
                    space,
                    (&placements, orient, variation.max_scale()),
                    budget,
                )?;
            }
        }
        Ok(())
    }
}

impl ToneMark {
    /// Refuse scattered copies that a painter would sample too often. They stand
    /// on these pixels.
    pub(in crate::render::ncf) fn check_copies(&self, pixels: &PixelGrid) -> Result<()> {
        let nothing_picture::Tone::Scattered {
            artwork, copies, ..
        } = &self.mark.tone
        else {
            return Ok(());
        };
        let footprint = self.footprint.path.compute_tight_bounds();
        let [width, height] = artwork.size().map(|side| side as f32);
        for (to_pixels, visible) in pixels.images(footprint) {
            let covered = to_pixels.map_rect(footprint).0.round_out();
            let Some(area) = IRect::intersect(&covered, &visible) else {
                continue;
            };
            ensure!(
                (area.width() as usize).saturating_mul(area.height() as usize) <= PIXELS,
                "a scatter mask needs too many pixels"
            );
            let mut visits = 0;
            for copy in copies.iter() {
                let placed = to_pixels * place::as_matrix(copy);
                let covered: IRect = placed.map_rect(Rect::from_wh(width, height)).0.round_out();
                if let Some(covered) = IRect::intersect(&covered, &area)
                    && placed.invert().is_some()
                {
                    visits += covered.width() as u64 * covered.height() as u64;
                    ensure!(visits <= VISITS, "scattered artwork needs too many samples");
                }
            }
        }
        Ok(())
    }
}

/// Scale the whole copy to the stroke width. Its tangent comes from the
/// authored contour even when the trim ends in the middle of a turn.
fn place_copies(
    (out, mut copies): (&mut PathBuilder, Option<&mut Vec<Place>>),
    art: &Art,
    outline: &Path,
    contour: &Route,
    space: &FitSpace,
    (placements, orient, max_scale): (&[Placement], bool, f64),
    budget: &mut Budget,
) -> Result<()> {
    let [art_width, art_height] = art.size;
    let scale = space.width / art_height;
    // Flatten once, at the largest allowed scale. Removing a larger copy
    // by trim must not change the surviving copies' curve approximations.
    let stride = space.scatter_step / (scale * max_scale as f32);
    let points = polygon_points(outline, stride, false);
    budget.spend(placements.len() as f64 * points, 0.)?;
    let polygons = art.polygons(outline, stride, false);
    for placed in placements {
        let (at, angle) = contour.frame(placed.distance);
        let mut matrix = Matrix::translate(at);
        if orient {
            matrix.pre_rotate(angle, None);
        }
        if placed.rotation != 0. {
            matrix.pre_rotate(placed.rotation as f32, None);
        }
        let copy_scale = scale * placed.scale as f32;
        matrix.pre_scale((copy_scale, copy_scale), None);
        matrix.pre_translate((-art_width / 2., -art_height / 2.));
        if let Some(copies) = &mut copies {
            copies.push(place::as_data(&matrix));
        }
        for polygon in &polygons {
            let mut placed = vec![Point::default(); polygon.len()];
            matrix.map_points(&mut placed, polygon);
            out.add_polygon(&placed, true);
        }
    }
    Ok(())
}

/// Resolve the same sample as the native outline without rounding endpoints
/// to Skia coordinates. Only scatter needs this path. Even a fraction of a
/// pixel lost before subtracting two coordinates can remove an entire copy.
pub(in crate::render::ncf) fn scatter_path(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
) -> Result<BezPath> {
    let kind = node.tag_name().name();
    let mut path = BezPath::new();
    match kind {
        "path" => {
            let data = ctx.path_data(node)?;
            return curve::curve_with_limit(&data, POINTS as usize).map_err(anyhow::Error::msg);
        }
        "line" => {
            let value = |key| ctx.number(node, key, None);
            path.move_to((value("x1")?, value("y1")?));
            path.line_to((value("x2")?, value("y2")?));
        }
        "polyline" | "polygon" => {
            let mut points = ctx.points(node)?.into_iter();
            if let Some([x, y]) = points.next() {
                path.move_to((x, y));
                for [x, y] in points {
                    path.line_to((x, y));
                }
                if kind == "polygon" {
                    path.close_path();
                }
            }
        }
        "rect" | "ellipse" | "circle" => {
            // Use the same boxed sample, including live editor overrides.
            let b = boxed_geometry(ctx, node)?;
            let [w, h] = b.size;
            let [u, v] = b.anchor;
            let [ox, oy] = b.offset;
            if kind != "rect" {
                return curve::ellipse(
                    (0.5 - u).mul_add(w, ox),
                    (0.5 - v).mul_add(h, oy),
                    w / 2.,
                    h / 2.,
                )
                .map_err(anyhow::Error::msg);
            }
            let x = (-u).mul_add(w, ox);
            let y = (-v).mul_add(h, oy);
            let (right, bottom) = (x + w, y + h);
            let radii = corner_radii(ctx, node)?;
            let scale = [w, h, w, h]
                .into_iter()
                .enumerate()
                .map(|(i, edge)| (edge, radii[i] + radii[(i + 1) % 4]))
                .filter(|&(_, sum)| sum > 0.)
                .map(|(edge, sum)| edge / sum)
                .fold(1., f64::min);
            let [tl, tr, br, bl] = radii.map(|r| r * scale);
            path.move_to((x + tl, y));
            for (radius, start, end) in [
                (tr, (right - tr, y), (right, y + tr)),
                (br, (right, bottom - br), (right - br, bottom)),
                (bl, (x + bl, bottom), (x, bottom - bl)),
                (tl, (x, y + tl), (x + tl, y)),
            ] {
                path.line_to(start);
                if radius > 0. {
                    curve::append_arc(
                        |el| {
                            path.push(el);
                            Ok(())
                        },
                        start.into(),
                        end.into(),
                        kurbo::Vec2::new(radius, radius),
                        0.,
                        false,
                        true,
                    )
                    .map_err(anyhow::Error::msg)?;
                }
            }
            path.close_path();
        }
        _ => bail!("a brush requires a directed contour"),
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            Artwork, Brush, Kind, coverage,
            tests::{artwork, covers, fitted, sampled_at, sampled_mark, test_tone},
            tone,
        },
        *,
    };
    use nothing_format::ncf::curve::{curve, ellipse};
    use std::path::Path as FilePath;

    #[test]
    fn scattered_tones_keep_their_facing_and_spacing_at_device_scale() -> Result<()> {
        // Only the corner is selected. It faces the outgoing vertical
        // tangent, so the four bands of steps.png run top to bottom.
        let file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets/steps.png");
        let art = Artwork::open(&file)?;
        let at = |scale: f32| -> Result<Vec<f32>> {
            let pixel = 1. / scale;
            let path = kurbo::Affine::scale(f64::from(pixel)) * curve("M40 100H100V160").unwrap();
            let brush = Brush {
                art: &art,
                kind: Kind::Scatter(Scatter {
                    variation: Variation::default(),
                    overlap: Overlap::Accumulate,
                    spacing: 60. / f64::from(scale),
                    phase: 0.,
                    orient: true,
                }),
                profile: None,
                ends: [0.; 2],
            };
            let mark = tone(&brush, &path, 20. * pixel, pixel, Some([0.25, 0.5]), None)?.unwrap();
            let place = Place {
                across: [scale, 0., 5.].map(f64::from),
                down: [0., scale, 2.].map(f64::from),
            };
            Ok(sampled_at(&mark, place))
        };
        let native = at(1.)?;
        for (y, value) in [
            (40, 0.),
            (60, 255.),
            (90, 192.),
            (110, 128.),
            (135, 64.),
            (160, 0.),
        ] {
            assert_eq!(native[y * 200 + 105], value);
        }
        assert_eq!(native[102 * 200 + 45], 0.);
        assert_eq!(native, at(128.)?);
        Ok(())
    }

    #[test]
    fn coincident_opaque_copies_do_not_darken_a_partial_pixel() -> Result<()> {
        let file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets/full.png");
        let art = Artwork::open(&file)?;
        let route = curve("M40.5 40H60M40.5 40H60").unwrap();
        for overlap in [Overlap::Strongest, Overlap::Accumulate] {
            let brush = Brush {
                art: &art,
                kind: Kind::Scatter(Scatter {
                    variation: Variation::default(),
                    overlap,
                    spacing: 40.,
                    phase: 0.,
                    orient: false,
                }),
                profile: None,
                ends: [0.; 2],
            };
            let mark = tone(&brush, &route, 20., 1., None, None)?.unwrap();
            let alpha = sampled_mark(&mark);
            // Half of this pixel belongs to both copies. The other half
            // belongs to neither. Combining averages would give 75%.
            assert_eq!(alpha[40 * 200 + 30], 128.);
            assert_eq!(alpha[40 * 200 + 31], 255.);
        }
        Ok(())
    }

    #[test]
    fn dense_scatter_checks_visible_work_before_sampling() -> Result<()> {
        // All 2,001 copies cover the entire 200 x 200 canvas. The mark
        // fits the mask budget but repeated visits would exceed it.
        let file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets/full.png");
        let art = Artwork::open(&file)?;
        let brush = Brush {
            art: &art,
            kind: Kind::Scatter(Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: 0.01,
                phase: 0.,
                orient: false,
            }),
            profile: None,
            ends: [0.; 2],
        };
        let route = curve("M90 100H110").unwrap();
        let mark = tone(&brush, &route, 240., 1., None, None)?.unwrap();
        let check = |side| mark.check_copies(&PixelGrid::new([side; 2], [1.; 2]));
        let error = check(200).unwrap_err();
        assert!(error.to_string().contains("too many samples"));
        // Only pixels that can show should cost visits.
        check(2)
    }

    #[test]
    fn scattered_copies_start_at_the_authored_contour_origin() {
        let tip = artwork(20., 10., r#"<path d="M0 0H20V10H0Z"/>"#);
        let kind = || {
            Kind::Scatter(Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: 30.,
                phase: 0.,
                orient: false,
            })
        };
        let mark = fitted(&tip, kind(), "M0 0H100", 10.);
        for center in [0., 30., 60., 90.] {
            assert!(covers(&mark, center + 9., 4.) && covers(&mark, center - 9., -4.));
            assert!(!covers(&mark, center + 11., 0.) && !covers(&mark, center, 6.));
        }
        assert!(!covers(&mark, 120., 0.));
        // Moving the original path moves the centers with it.
        let mark = fitted(&tip, kind(), "M50 0H130", 10.);
        assert!(covers(&mark, 50., 0.) && covers(&mark, 80., 0.) && covers(&mark, 110., 0.));
        assert!(!covers(&mark, 65., 0.) && !covers(&mark, 135., 0.));
        // A copy lands on the end of a piece when the spacing divides it.
        let mark = fitted(&tip, kind(), "M0 0H120", 20.);
        assert!(covers(&mark, 120., 9.) && covers(&mark, 139., 0.));
    }

    #[test]
    fn trim_filters_centers_without_cutting_or_reorienting_tips() {
        let tip = Artwork::Ink(artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#));
        let mark = |route: &str, start, end, phase| {
            let brush = Brush {
                art: &tip,
                kind: Kind::Scatter(Scatter {
                    variation: Variation::default(),
                    overlap: Overlap::Accumulate,
                    spacing: 60.,
                    phase,
                    orient: true,
                }),
                profile: None,
                ends: [0.; 2],
            };
            coverage(&brush, &curve(route).unwrap(), 10., 1., Some([start, end])).unwrap()
        };
        // The cut ends at the turn. The surviving copy still faces down.
        let turn = mark("M0 0H60V60", 0.2, 0.5, 0.);
        assert!(covers(&turn, 60., 8.));
        assert!(!covers(&turn, 68., 0.) && !covers(&turn, 29., 0.));
        assert!(mark("M0 0H120", 0.2, 0.4, 0.).is_empty());
        // Whole copies remain visible past the cut. Phase moves the centers.
        let shifted = mark("M0 0H120", 0.1, 0.2, 20.);
        assert!(covers(&shifted, 28., 0.));
        let backward = mark("M0 0H120", 0.25, 0.4, -20.);
        assert!(covers(&backward, 48., 0.));
        // The second contour's first center is 60 units from the original
        // start of the second contour when its zero center is outside trim.
        let compound = mark("M0 0H40M100 0H220", 0.375, 0.875, 0.);
        assert!(covers(&compound, 168., 0.) && !covers(&compound, 125., 0.));
        let lift = mark("M0 0H40M100 0H220", 0., 0.25, 0.);
        assert!(covers(&lift, 5., 0.) && !covers(&lift, 105., 0.));
        // 0.07 * 100 rounds above 7. The trim ends exactly at the lift.
        let lift = mark("M0 0H7M100 0H193", 0., 0.07, 0.);
        assert!(covers(&lift, 5., 0.) && !covers(&lift, 105., 0.));
        let seam = mark("M0 0H60V60H0Z", 0.875, 1.25, 0.);
        assert!(covers(&seam, 5., 0.) && covers(&seam, 60., 5.));
        assert!(!covers(&seam, 55., 60.) && !covers(&seam, 0., 25.));
    }

    #[test]
    fn seeded_tips_turn_after_facing_and_scale_about_the_center() {
        // Seed 1701, subpath 0, copy 0 gives +63.50 degrees and a scale
        // of 0.88 for these amounts. The forward half of a 40 x 20 box
        // points down and left when placed on a downward tangent.
        let tip = artwork(40., 20., r#"<path d="M20 0H40V20H20Z"/>"#);
        let mark = |angle, size| {
            fitted(
                &tip,
                Kind::Scatter(Scatter {
                    variation: Variation::new(Some("1701"), size, angle).unwrap(),
                    overlap: Overlap::Accumulate,
                    spacing: 200.,
                    phase: 20.,
                    orient: true,
                }),
                "M100 80V200",
                20.,
            )
        };
        let varied = mark(66., 0.35);
        assert!(covers(&varied, 86., 107.) && !covers(&varied, 114., 93.));
        assert!(!covers(&varied, 83., 108.5));
        assert!(covers(&mark(66., 0.), 83., 108.5));
        assert!(covers(&mark(0., 0.35), 100., 116.));
        assert!(!covers(&mark(0., 0.35), 100., 119.));
        assert!(covers(&mark(0., 0.), 100., 119.));
    }

    #[test]
    fn a_seeded_png_travels_unchanged_across_phase_and_spacing_wraps() -> Result<()> {
        let file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets/steps.png");
        let art = Artwork::open(&file)?;
        // Follow copy 2 on a horizontal route. Shift the whole path back
        // so that the copy always lands at (100,100), with no neighbors.
        let at = |phase, spacing, seed| -> Result<Vec<f32>> {
            let d = phase + 2. * spacing;
            let route = curve(&format!("M{} 100h512", 100. - d)).unwrap();
            let brush = Brush {
                art: &art,
                kind: Kind::Scatter(Scatter {
                    variation: Variation::new(Some(seed), 0.35, 66.).unwrap(),
                    overlap: Overlap::Accumulate,
                    spacing,
                    phase,
                    orient: false,
                }),
                profile: None,
                ends: [0.; 2],
            };
            let window = [(d - 20.) / 512., (d + 20.) / 512.];
            let mark = tone(&brush, &route, 20., 1., Some(window), None)?.unwrap();
            Ok(sampled_mark(&mark))
        };
        let reference = at(0., 96., "1701")?;
        assert!(reference.iter().any(|&a| a > 0.));
        for (phase, spacing) in [
            (-1., 96.),
            (1., 96.),
            (95., 96.),
            (96., 96.),
            (97., 96.),
            (100., 99.),
            (100., 100.),
            (100., 101.),
        ] {
            assert!(
                at(phase, spacing, "1701")? == reference,
                "{phase} / {spacing}"
            );
        }
        assert!(at(0., 96., "1702")? != reference);
        Ok(())
    }

    #[test]
    fn scatter_preserves_the_remainder_of_a_long_phase() {
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let mark = fitted(
            &tip,
            Kind::Scatter(Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: 50.,
                phase: 10_000_000_025.,
                orient: false,
            }),
            "M0 0H100",
            10.,
        );
        // 200 million complete periods and 25. A phase rounded to f32
        // before taking the remainder would put the first copy at 0.
        assert!(covers(&mark, 30., 0.) && covers(&mark, 80., 0.));
        assert!(!covers(&mark, 5., 0.) && !covers(&mark, 55., 0.));
    }

    #[test]
    fn oriented_copies_face_the_way_the_contour_leaves() {
        // A tip that inks only its leading half.
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let facing = |orient| {
            fitted(
                &tip,
                Kind::Scatter(Scatter {
                    variation: Variation::default(),
                    overlap: Overlap::Accumulate,
                    spacing: 60.,
                    phase: 0.,
                    orient,
                }),
                "M0 0H60V60",
                10.,
            )
        };
        let upright = facing(false);
        assert!(covers(&upright, 65., 0.) && !covers(&upright, 60., 8.));
        let turned = facing(true);
        assert!(covers(&turned, 5., 0.) && covers(&turned, 60., 8.) && !covers(&turned, 68., 0.));
        // The last copy sits on the end and faces the way it arrived.
        assert!(covers(&turned, 60., 68.));
    }

    #[test]
    fn scatter_selects_the_same_slot_at_a_half_circle_at_every_scale() -> Result<()> {
        // Four copies on a circle. The third center lies exactly at
        // trim.end. A chord sum shortens the circle and hides this copy.
        let path = ellipse(100., 100., 80., 80.).unwrap();
        let ink = Artwork::Ink(artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#));
        let gray = test_tone(|_, _| 128);
        let quarter = 40. * std::f64::consts::PI;
        let mut brush = Brush {
            art: &ink,
            kind: Kind::Scatter(Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: quarter,
                phase: 0.,
                orient: true,
            }),
            profile: None,
            ends: [0.; 2],
        };
        for pixel in [1., 1. / 1.39, 1. / 128.] {
            brush.art = &ink;
            let shape = coverage(&brush, &path, 10., pixel, Some([0., 0.5]))?;
            assert!(covers(&shape, 20., 94.) && !covers(&shape, 20., 106.));
            assert!(!covers(&shape, 106., 20.));
            brush.art = &gray;
            let alpha = |range| -> Result<_> {
                let mark = tone(&brush, &path, 8., pixel, Some(range), None)?.unwrap();
                Ok(sampled_mark(&mark))
            };
            let half = alpha([0., 0.5])?;
            assert_eq!(half[100 * 200 + 20], 128.);
            assert_eq!(half[20 * 200 + 100], 0.);
            let wrap = alpha([0.85, 1.15])?;
            assert_eq!(wrap[100 * 200 + 180], 128.);
            assert_eq!(wrap[100 * 200 + 20], 0.);
            brush.kind = Kind::Scatter(Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: quarter,
                phase: quarter * 0.5,
                orient: true,
            });
            let shifted = tone(&brush, &path, 8., pixel, Some([0., 0.125]), None)?.unwrap();
            let alpha = sampled_mark(&shifted);
            assert_eq!(alpha[156 * 200 + 156], 128.);
            assert_eq!(alpha[100 * 200 + 180], 0.);
            if let Kind::Scatter(scatter) = &mut brush.kind {
                scatter.phase = 0.;
            }
        }
        Ok(())
    }

    #[test]
    fn scatter_measures_curves_and_corner_headings_in_local_units() -> Result<()> {
        // A parabola with analytic arc length, a symmetric cubic with
        // speed 300(1 - 2t + 2t²), and a straight cubic with a zero tangent.
        let path =
            curve("M0 0Q50 100 100 0 M0 0C0 100 100 100 100 0H140 M0 0C0 0 0 0 0 100").unwrap();
        let routes = Route::measure(&path, &mut Budget::default())?;
        let parabola = 50. * 5_f64.sqrt() + 25. * 2_f64.asinh();
        assert!((routes[0].length - parabola).abs() < 1e-7);
        assert_eq!(routes[0].frame(parabola * 0.5).0, Point::new(50., 50.));
        assert!((routes[1].length - 240.).abs() < 1e-7);
        assert_eq!(routes[1].frame(100.).0, Point::new(50., 75.));
        assert_eq!(routes[1].frame(200.).1, 0.);
        assert_eq!(routes[2].frame(0.).1, 90.);
        assert_eq!(routes[2].frame(10.).0, Point::new(0., 10.));
        let path = curve("M40 40H136.8V160").unwrap();
        let routes = Route::measure(&path, &mut Budget::default())?;
        assert_eq!(routes[0].frame(96.8).1, 90.);
        assert_eq!(routes[0].frame(96.799).1, 0.);
        Ok(())
    }

    #[test]
    fn a_closed_lap_places_no_second_copy_on_its_seam() {
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let mark = fitted(
            &tip,
            Kind::Scatter(Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: 40.,
                phase: 0.,
                orient: true,
            }),
            "M0 0H40V40H0Z",
            10.,
        );
        // The copy at the seam faces along the first edge only.
        assert!(covers(&mark, 5., 0.) && !covers(&mark, 2., -8.));
        assert!(covers(&mark, 40., 5.) && covers(&mark, 35., 40.) && covers(&mark, 0., 35.));
    }
}
