//! What a stroke draws along a contour: the pieces its trim keeps, the side
//! it lies on, and the region it covers or the brushed mark it leaves.
use super::{Element, brush, child, geometry::Geometry, moment::Moment};
use anyhow::{Context, Result, bail, ensure};
use nothing_picture::{Cap, Contour, Curve, Join, Merge, Outline, Route, Shared, Stroke};

/// What a stroke draws: the region it covers, or a brushed mark of tonal
/// artwork.
pub(super) enum Mark {
    Region(Shared<Outline>),
    Tone(brush::ToneMark),
}

/// The region a stroke covers. For a brush with tonal artwork it is the
/// footprint of the mark.
#[cfg(feature = "host-audio")]
pub(super) fn region(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
) -> Result<Shared<Outline>> {
    Ok(match mark(ctx, node, geometry, None, false)? {
        Mark::Region(region) => region,
        Mark::Tone(mark) => mark.footprint,
    })
}

/// What a stroke draws. `pixel`, the length of one device pixel in local
/// units, sets the precision of the fit. Without a device use local units
/// and return a tonal mark as its footprint. If it is `boxed`, a shader works in a
/// box around it, and a brushed mark says where its ink ends.
pub(super) fn mark(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
    pixel: Option<f64>,
    boxed: bool,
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
    let region = &geometry.region;
    let nothing = || Ok(Mark::Region(Shared::default()));
    let selection = match child(node, "trim") {
        Some(trim) => select(ctx, trim, geometry, brush.as_ref())?,
        None => Selection::Whole,
    };
    if width == 0. || region.is_empty() {
        return nothing();
    }
    let cap = match &*ctx.string(node, "stroke-linecap", "butt")? {
        "butt" => Cap::Butt,
        "round" => Cap::Round,
        "square" => Cap::Square,
        other => bail!("unknown stroke-linecap {other}"),
    };
    let join = match &*ctx.string(node, "stroke-linejoin", "miter")? {
        "miter" => Join::Miter,
        "round" => Join::Round,
        "bevel" => Join::Bevel,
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
            matches!(&*align, "inside" | "outside"),
            "unknown stroke-align {align}"
        );
        // Wholly open contours stay centered. A mixed path would need
        // different bands on either side of a pen lift, even after trimming.
        let mixed = geometry.is_open
            && geometry.is_compound
            && (region.contours().iter()).any(|contour| contour.is_closed && !contour.is_point());
        ensure!(
            !mixed,
            "mixed open and closed subpaths require center stroke alignment"
        );
        ensure!(
            !matches!(geometry.kind, "text" | "boolean"),
            "text and boolean outlines require center stroke alignment"
        );
    }
    let (pieces, window) = match selection {
        Selection::Whole => (None, None),
        Selection::Pieces(pieces) if pieces.is_empty() => return nothing(),
        Selection::Pieces(pieces) => (Some(pieces), None),
        Selection::Window(window) => (None, Some(window)),
    };
    if let Some(brush) = brush {
        // Artwork replaces the band, its caps and its joins.
        // What the fit reports belongs to the brush.
        let at_brush = |error: anyhow::Error| {
            ctx.error(child(node, "brush").unwrap_or(node), format!("{error:#}"))
        };
        let contours = if brush.scatters() {
            brush::authored(ctx, geometry).map_err(at_brush)?
        } else {
            pieces.unwrap_or_else(|| region.contours())
        };
        let width = f64::from(width);
        let layouts = ctx.kept.map(|kept| &kept.layouts);
        if pixel.is_none()
            && let Some(layouts) = layouts
            && let Some(footprint) = layouts.local_footprint(&brush, &contours, width, window)
        {
            return Ok(Mark::Region(footprint));
        }
        // Copies have ink along all of their edges.
        let boxed = boxed && !brush.scatters();
        let told = |covered: Outline| match covered {
            Outline::Trace(trace) if boxed => brush::hull(&brush, &contours, width, window)
                .map(|hull| Outline::Trace(trace.with_hull(hull))),
            covered => Ok(covered),
        };
        if let Some(pixel) = pixel
            && let Some(mut mark) =
                brush::tone(&brush, &contours, width, pixel, window, layouts).map_err(at_brush)?
        {
            if boxed {
                let footprint = told(Outline::clone(&mark.footprint)).map_err(at_brush)?;
                mark.mark.footprint = Shared::new(footprint);
            }
            return Ok(Mark::Tone(mark));
        }
        return brush::coverage(&brush, &contours, width, pixel.unwrap_or(1.), window)
            .and_then(told)
            .map(|covered| Mark::Region(Shared::new(covered)))
            .map_err(at_brush);
    }
    let width = f64::from(width);
    let stroke = Stroke {
        width: if aligned { width * 2. } else { width },
        cap,
        join,
        limit: f64::from(limit),
    };
    let mut band = match &pieces {
        Some(pieces) => Outline::Trace(stroke.along(pieces)),
        None => region.stroked(&stroke),
    };
    if aligned {
        // Trial for all-closed paths. Stroke the authored curves, then
        // choose the side using the full sampled interior. Simplifying the
        // path first would lose internal strokes and change trim distances.
        let side = if align == "inside" {
            Merge::Intersection
        } else {
            Merge::Subtraction
        };
        band = Outline::merged(&[&band, region], side);
    }
    ensure!(
        band.is_finite(),
        "computed geometry exceeds native coordinates"
    );
    Ok(Mark::Region(Shared::new(band)))
}

/// What a trim keeps of a contour.
enum Selection {
    Whole,
    /// Plain strokes and refitted artwork draw the retained pieces.
    Pieces(Vec<Contour>),
    /// Progressive and scatter both need the original contour and a selection
    /// in fractions of its total drawn length.
    Window([f64; 2]),
}

fn select(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
    brush: Option<&brush::Brush<'_>>,
) -> Result<Selection> {
    ensure!(
        !matches!(geometry.kind, "text" | "boolean"),
        "{}",
        ctx.error(node, "trim requires a directed contour")
    );
    let contours = geometry.region.contours();
    // Those that go somewhere.
    let routes: Vec<_> = contours.iter().filter_map(Route::along).collect();
    let single = routes.first().filter(|_| !geometry.is_compound);
    let last = contours.last().map(|contour| contour.is_closed);
    let closed = !geometry.is_compound && last.unwrap_or(!geometry.is_open);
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
        return Ok(Selection::Pieces(Vec::new()));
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
        let lap = single.filter(|_| brush.is_some() && closed);
        let from = start.rem_euclid(1.);
        let selection = match lap {
            // A brush runs a span of more than one lap past its own start.
            Some(route) if range > 1. + LAP => Contour::new(laps(route, from, range), false),
            // Its artwork begins where the trim does.
            Some(route) if from > 0. => Contour::new(laps(route, from, 1.), true),
            _ => return Ok(Selection::Whole),
        };
        return Ok(Selection::Pieces(selection.into_iter().collect()));
    }
    if geometry.is_compound {
        return Ok(Selection::Pieces(between(&routes, [start, end])));
    }
    let from = if closed { start.rem_euclid(1.) } else { start };
    let piece = single.and_then(|route| Contour::new(laps(route, from, range), false));
    Ok(Selection::Pieces(piece.into_iter().collect()))
}

/// What lies between two shares of the length of several contours.
fn between(routes: &[Route], [start, end]: [f64; 2]) -> Vec<Contour> {
    let total: f64 = routes.iter().map(Route::length).sum();
    let mut pieces = Vec::new();
    let mut before = 0.;
    for route in routes {
        let length = route.length();
        // Compare shares of the whole, so that a cut between two contours
        // leaves no tiny rest of either.
        let [from, to] = [before, before + length].map(|end| end / total);
        if start < to && from < end {
            let cut = |share: f64| share * total - before;
            let a = if start <= from { 0. } else { cut(start) };
            let b = if to <= end { length } else { cut(end) };
            let is_whole = start <= from && to <= end;
            pieces.extend(Contour::new(
                route.part(a, b),
                is_whole && route.is_closed(),
            ));
        }
        before += length;
    }
    pieces
}

/// A brushed span that passes one lap by less than this share of a lap is
/// one lap.
const LAP: f64 = 1e-9;
/// Most laps one brushed piece may run.
const LAPS: f64 = 64.;

/// The curves of so many laps in one piece that begins `from` of the way
/// round. A pass through the seam keeps the contour's corner there, and more
/// than one lap ends past its own start.
fn laps(route: &Route, from: f64, laps: f64) -> Vec<Curve> {
    let mut curves = Vec::new();
    let (mut at, to) = (from, from + laps);
    while at < to {
        let lap = at.floor();
        let along = |share: f64| (share - lap).min(1.) * route.length();
        curves.extend(route.part(along(at), along(to)));
        at = lap + 1.;
    }
    curves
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
