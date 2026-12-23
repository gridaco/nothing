//! What a stroke draws along a contour: the pieces its trim keeps, the side
//! it lies on, and the region it covers or the brushed mark it leaves.
use super::{
    Element,
    brush::{self, Pieces},
    child,
    geometry::Geometry,
    moment::Moment,
    outline::Region,
};
use anyhow::{Context, Result, bail, ensure};
use skia_safe::{
    ContourMeasure, ContourMeasureIter, Paint, Path, PathBuilder, PathOp, PathVerb, paint,
    path_utils,
};

/// What a stroke draws: the region it covers, or a brushed mark of tonal
/// artwork.
pub(super) enum Mark {
    Region(Region),
    Tone(brush::ToneMark),
}

/// The region a stroke covers. For a brush with tonal artwork it is the
/// footprint of the mark.
#[cfg(feature = "host-audio")]
pub(super) fn region(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
) -> Result<Path> {
    Ok(match mark(ctx, node, geometry, None)? {
        Mark::Region(region) => region.path,
        Mark::Tone(mark) => mark.footprint.path,
    })
}

/// What a stroke draws. `pixel`, the length of one device pixel in local
/// units, sets the precision of the fit. Without a device use local units
/// and return a tonal mark as its footprint.
pub(super) fn mark(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
    pixel: Option<f32>,
) -> Result<Mark> {
    let width = ctx.required(node, "stroke-width")?;
    ensure!(width >= 0., "stroke-width must be nonnegative");
    let brush = brush::of(ctx, node)?;
    if brush.is_none() {
        brush::unbrushed(ctx, node)?;
    }
    if brush.is_some() {
        // Glyph and boolean outlines have no authored start or direction
        // to fit artwork to, and artwork has no side to move toward.
        ensure!(
            !matches!(geometry.kind, "text" | "boolean"),
            "{}",
            ctx.error(
                child(node, "brush").unwrap_or(node),
                "a brush requires a directed contour"
            )
        );
        ensure!(
            ctx.string(node, "stroke-align", "center")? == "center",
            "{}",
            ctx.error(node, "a brushed stroke is centered on its contour")
        );
    }
    let trimmed = child(node, "trim")
        .map(|trim| select(ctx, trim, geometry, brush.as_ref(), pixel.unwrap_or(1.)))
        .transpose()?;
    if width == 0. || geometry.region.path.is_empty() {
        return Ok(Mark::Region(Region::default()));
    }
    let cap = match ctx.string(node, "stroke-linecap", "butt")?.as_str() {
        "butt" => paint::Cap::Butt,
        "round" => paint::Cap::Round,
        "square" => paint::Cap::Square,
        other => bail!("unknown stroke-linecap {other}"),
    };
    let join = match ctx.string(node, "stroke-linejoin", "miter")?.as_str() {
        "miter" => paint::Join::Miter,
        "round" => paint::Join::Round,
        "bevel" => paint::Join::Bevel,
        other => bail!("unknown stroke-linejoin {other}"),
    };
    let limit = ctx.scalar(node, "stroke-miterlimit", 4.)?;
    // Authored values and keys require at least one. A target can extrapolate
    // below one, where every corner bevels because a miter ratio is at least one.
    let limit = if limit < 1.
        && nothing_format::ncf::motion::first_target(node, "stroke-miterlimit").is_some()
    {
        1.
    } else {
        limit
    };
    ensure!(limit >= 1., "stroke-miterlimit must be at least one");
    let align = ctx.string(node, "stroke-align", "center")?;
    let aligned = align != "center" && !geometry.is_open;
    if align != "center" {
        ensure!(
            matches!(align.as_str(), "inside" | "outside"),
            "unknown stroke-align {align}"
        );
        // Wholly open contours stay centered. A mixed path would need
        // different bands on either side of a pen lift, even after trimming.
        let mixed = geometry.is_open
            && geometry.is_compound
            && ContourMeasureIter::new(&geometry.region.path, false, None).any(|c| c.is_closed());
        ensure!(
            !mixed,
            "mixed open and closed subpaths require center stroke alignment"
        );
        ensure!(
            !matches!(geometry.kind, "text" | "boolean"),
            "text and boolean outlines require center stroke alignment"
        );
    }
    let (path, window) = match trimmed.as_ref() {
        Some(Selection::Pieces(path)) => (path, None),
        Some(Selection::Window(range)) => (&geometry.region.path, Some(*range)),
        None => (&geometry.region.path, None),
    };
    if path.is_empty() {
        return Ok(Mark::Region(Region::default()));
    }
    if let Some(brush) = brush {
        // Artwork replaces the band, its caps and its joins.
        // What the fit reports belongs to the brush.
        let at_brush = |error: anyhow::Error| {
            ctx.error(child(node, "brush").unwrap_or(node), format!("{error:#}"))
        };
        let layouts = ctx.kept.map(|kept| &kept.layouts);
        if pixel.is_none()
            && let Some(layouts) = layouts
            && let Some(footprint) = layouts.local_footprint(&brush, path, width, window)
        {
            return Ok(Mark::Region(footprint));
        }
        let sampled;
        let pieces = if brush.scatters() {
            sampled = brush::scatter_path(ctx, geometry.source).map_err(at_brush)?;
            Pieces::Scatter(&sampled)
        } else {
            Pieces::from(path)
        };
        if let Some(pixel) = pixel
            && let Some(mark) = brush::tone(&brush, pieces.clone(), width, pixel, window, layouts)
                .map_err(at_brush)?
        {
            return Ok(Mark::Tone(mark));
        }
        return brush::coverage(&brush, pieces, width, pixel.unwrap_or(1.), window)
            .map(|path| Mark::Region(path.into()))
            .map_err(at_brush);
    }
    let mut brush = Paint::default();
    brush
        .set_style(paint::Style::Stroke)
        .set_stroke_width(if aligned { width * 2. } else { width })
        .set_stroke_cap(cap)
        .set_stroke_join(join)
        .set_stroke_miter(limit);
    let mut outline = PathBuilder::new();
    ensure!(
        path_utils::fill_path_with_paint(path, &brush, &mut outline, None, None),
        "could not form stroke outline"
    );
    let outline = outline.detach();
    if aligned {
        // Trial for all-closed paths. Stroke the authored curves, then
        // choose the side using the full sampled interior. Simplifying the
        // path first would lose internal strokes and change trim distances.
        outline
            .op(
                &geometry.region.path,
                if align == "inside" {
                    PathOp::Intersect
                } else {
                    PathOp::Difference
                },
            )
            .context("could not align stroke")
            .map(|path| Mark::Region(path.into()))
    } else {
        Ok(Mark::Region(outline.into()))
    }
}

enum Selection {
    /// Plain strokes and refitted artwork draw the retained pieces.
    Pieces(Path),
    /// Progressive and scatter both need the original path and a selection
    /// in fractions of its total drawn length.
    Window([f64; 2]),
}

fn select(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
    brush: Option<&brush::Brush<'_>>,
    pixel: f32,
) -> Result<Selection> {
    ensure!(
        !matches!(geometry.kind, "text" | "boolean"),
        "{}",
        ctx.error(node, "trim requires a directed contour")
    );
    let precision = if brush.is_some() {
        4. / pixel.min(1.)
    } else {
        4.
    };
    let mut contours = ContourMeasureIter::new(&geometry.region.path, false, Some(precision));
    let is_compound = geometry.is_compound;
    let single = if is_compound { None } else { contours.next() };
    let closed = !is_compound
        && single.as_ref().map_or_else(
            || {
                if geometry.kind == "path" {
                    geometry.region.path.verbs().last() == Some(&PathVerb::Close)
                } else {
                    !geometry.is_open
                }
            },
            |contour| contour.is_closed(),
        );
    let read = |name| {
        let valid = |value| closed || (0. ..=1.).contains(&value);
        if let Some(sample) = ctx.motion() {
            return sample
                .scalar_checked(node, name, None, valid)
                .map_err(|e| ctx.motion_error(node, e));
        }
        ctx.sample
            .scalar_checked(node, name, None, valid)
            .with_context(|| {
                let domain = if closed { "finite" } else { "in [0, 1]" };
                ctx.error(node, format!("trim {name} must be {domain}"))
            })
    };
    let start = read("start")?;
    let end = read("end")?;
    let range = end - start;
    if range <= 0. {
        return Ok(Selection::Pieces(Path::new()));
    }
    if brush.is_some_and(|brush| brush.progressive()) {
        ensure!(
            start >= 0. && end <= 1.,
            "{}",
            ctx.error(node, "progressive trim must stay within one authored lap")
        );
        return Ok(Selection::Window([start, end]));
    }
    if brush.is_some_and(|brush| brush.scatters()) {
        // Preserve the authored seam, original arc lengths, and tangent
        // on the far side of a cut that coincides with a corner.
        let window = if closed && covers_full_turn(start, end) {
            [0., 1.]
        } else if closed {
            let from = start.rem_euclid(1.);
            [from, from + range]
        } else {
            [start, end]
        };
        return Ok(Selection::Window(window));
    }
    if brush.is_some() && closed {
        ensure!(
            range <= LAPS,
            "{}",
            ctx.error(node, format!("a brushed trim runs at most {LAPS} laps"))
        );
    }
    if covers_full_turn(start, end) {
        let lap = single.as_ref().filter(|_| brush.is_some() && closed);
        let from = start.rem_euclid(1.);
        // A brush runs a span of more than one lap past its own start.
        if let Some(contour) = lap.filter(|_| range > 1. + LAP) {
            return Ok(Selection::Pieces(laps(contour, from, range)));
        }
        if let Some(contour) = lap.filter(|_| from > 0.) {
            let length = contour.length();
            let seam = (from * f64::from(length)) as f32;
            let mut path = PathBuilder::new();
            if contour.get_segment(seam, length, &mut path, true)
                && contour.get_segment(0., seam, &mut path, false)
            {
                path.close();
                return Ok(Selection::Pieces(path.detach()));
            }
        }
        return Ok(Selection::Pieces(geometry.region.path.clone()));
    }
    if is_compound {
        let contours: Vec<_> = contours.collect();
        let total = contours.iter().map(|c| f64::from(c.length())).sum::<f64>();
        ensure!(total.is_finite(), "nonfinite measured path length");
        return crate::render::path::segment_contours(&contours, total, [start, end])
            .map(Selection::Pieces);
    }
    let Some(contour) = single else {
        return Ok(Selection::Pieces(Path::new()));
    };
    let start = if closed { start.rem_euclid(1.) } else { start };
    let end = start + range;
    let length = f64::from(contour.length());
    let mut path = PathBuilder::new();
    let from = (start * length) as f32;
    let to = (end.min(1.) * length) as f32;
    let began = from < to && contour.get_segment(from, to, &mut path, true);
    if end > 1. {
        let to = ((end - 1.) * length) as f32;
        if to > 0. {
            let _ = contour.get_segment(0., to, &mut path, !began);
        }
    }
    Ok(Selection::Pieces(path.detach()))
}

/// A brushed span that passes one lap by less than this share of a lap is
/// one lap.
const LAP: f64 = 1e-9;
/// Most laps one brushed piece may run.
const LAPS: f64 = 64.;

/// `laps` laps of a closed contour as one open piece that begins `from` of
/// the way round. Each pass through the seam keeps the contour's corner
/// there, and the piece ends past its own start.
fn laps(contour: &ContourMeasure, from: f64, laps: f64) -> Path {
    let length = f64::from(contour.length());
    let mut path = PathBuilder::new();
    let (mut at, to) = (from, from + laps);
    let mut first = true;
    while at < to {
        let lap = at.floor();
        let (a, b) = (at - lap, (to - lap).min(1.));
        if b > a && contour.get_segment((a * length) as f32, (b * length) as f32, &mut path, first)
        {
            first = false;
        }
        at = lap + 1.;
    }
    path.detach()
}

// Compare lap endpoints before rounding their difference (e.g. 0.4 to 1.4).
fn covers_full_turn(start: f64, end: f64) -> bool {
    if start < 0. && end > 0. {
        return end - start >= 1.;
    }
    let (inner, outer) = if end <= 0. {
        (-end, -start)
    } else {
        (start, end)
    };
    if outer.fract() == 0. {
        inner <= outer - 1.
    } else {
        outer >= inner + 1.
    }
}

#[cfg(test)]
mod tests {
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;
    use crate::render::ncf::Scene;
    use crate::render::ncf::testing::*;
    use anyhow::Result;
    use nothing_format::ncf::NcfDocument;
    use std::sync::Arc;

    fn stroke(path: &str, align: &str, trim: &str) -> Result<Scene> {
        let xml = format!(
            r##"<scene width="64" height="64" frame-rate="24">
              <shape>
                <path d="{path}">
                  <animate attributeName="fill-rule" fill="freeze">
                    <key frame="0" value="nonzero" ease="hold"/>
                    <key frame="1" value="evenodd"/>
                  </animate>
                </path>
                <stroke stroke-width="4" stroke-align="{align}">
                  {trim}
                  <paint><solid color="#FFFFFFFF"/></paint>
                </stroke>
              </shape>
            </scene>"##
        );
        Scene::prepare(
            Arc::new(NcfDocument::parse("align.nothing", xml)?),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )
    }

    #[test]
    fn closed_compound_alignment_uses_the_full_sampled_interior_even_after_trim() -> Result<()> {
        let rings = "M8 8H56V56H8Z M24 24H40V40H24Z";
        // The two perimeters measure 192 and 64. Select only the inner
        // square's top edge. The outer still determines which side is in.
        let top = "<trim start='0.75' end='0.8125'/>";
        for align in ["inside", "outside"] {
            let inside = align == "inside";
            for trim in ["", top] {
                let scene = stroke(rings, align, trim)?;
                for frame in [0, 1] {
                    let rgba = scene.paint_own_size(frame)?.rgba;
                    // The same winding fills both sides of the inner contour.
                    // Even-odd removes the center, turning it into a hole.
                    let hole = frame == 1;
                    for (y, covered) in [
                        (5, trim.is_empty() && !inside),
                        (10, trim.is_empty() && inside),
                        (21, inside),
                        (26, inside != hole),
                        (32, false),
                        (37, trim.is_empty() && inside != hole),
                        (42, trim.is_empty() && inside),
                    ] {
                        assert_eq!(
                            rgba[4 * (y * 64 + 32) + 3],
                            if covered { 255 } else { 0 },
                            "{align}, {trim}, frame {frame}, y={y}"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn open_subpaths_center_and_mixed_alignment_still_requires_a_choice() -> Result<()> {
        let open = "M8 8H56 M24 24H40";
        let mixed = "M8 8H56V56H8Z M24 24H40";
        let draw =
            |path, align| -> Result<_> { Ok(stroke(path, align, "")?.paint_own_size(0)?.rgba) };
        let center = draw(open, "center")?;
        draw(mixed, "center")?;
        for align in ["inside", "outside"] {
            assert!(draw(open, align)? == center);
            let error = draw(mixed, align).unwrap_err();
            assert!(
                format!("{error:#}").contains("mixed open and closed"),
                "{error:#}"
            );
        }
        Ok(())
    }

    #[test]
    fn compound_trim_preserves_pen_lifts_and_closing_joins() -> Result<()> {
        let scene = fixture("conformance/compound-trim.nothing", &[])?;
        for frame in [7, 0, 5, 6, 8, 6] {
            let raster = scene.paint_frame(
                [96, 64],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )?;
            for (x, y, covered) in [
                (8, 10, frame > 0),
                (56, 10, frame >= 6),
                (64, 10, false),
                (72, 10, frame > 6),
                (79, 10, frame > 6),
                (86, 10, frame == 8),
                (6, 28, frame >= 6),
                (72, 30, frame > 6),
                (38, 55, false),
                (47, 55, true),
                (57, 55, true),
                (64, 55, false),
                (70, 55, true),
                (81, 55, true),
                (86, 55, false),
            ] {
                assert_eq!(
                    pixel(&raster, x, y)[3],
                    if covered { 255 } else { 0 },
                    "frame {frame} at ({x}, {y})"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn trim_keeps_the_seam_join_only_for_a_complete_contour() -> Result<()> {
        for (path, start, end, probe, alpha) in [
            ("M8 10h16v4h-16z M40 10h40", "0", "0.4999999999", (6, 8), 0),
            ("M8 10h16v4h-16z M40 10h40", "0", "0.5", (6, 8), 255),
            ("M8 10h16v4h-16z", "0.4", "1.4", (25, 8), 255),
        ] {
            let raster = source(&format!(
                r##"<scene width="96" height="24"><shape>
              <path d="{path}"/><stroke stroke-width="6" stroke-linecap="butt">
              <trim start="{start}" end="{end}"/><paint><solid color="#FFFFFFFF"/></paint>
              </stroke></shape></scene>"##
            ))?
            .paint_frame(
                [96, 24],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )?;
            assert_eq!(pixel(&raster, probe.0, probe.1)[3], alpha, "{start}..{end}");
        }
        Ok(())
    }
}
