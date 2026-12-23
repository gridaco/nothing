use super::{
    Element,
    brush::Pieces,
    elements,
    moment::Moment,
    outline::{self, Region},
    text,
};
use anyhow::{Context, Result, bail, ensure};
use kurbo::BezPath;
use nothing_format::ncf::curve;
use nothing_picture::Outline;
use skia_safe::{
    ContourMeasure, ContourMeasureIter, Paint, Path, PathBuilder, PathDirection, PathOp, PathVerb,
    Point, RRect, Rect, paint, path_utils,
};

pub(super) struct Geometry<'a, 'input> {
    source: Element<'a, 'input>,
    pub(super) region: Region,
    pub(super) paint_bounds: Rect,
    pub(super) fills: Vec<(Region, Element<'a, 'input>)>,
    pub(super) kind: &'input str,
    pub(super) is_open: bool,
    pub(super) is_compound: bool,
    pub(super) host_bounds: Option<Rect>,
}

pub(super) fn element<'a, 'input>(shape: Element<'a, 'input>) -> Result<Element<'a, 'input>> {
    elements(shape)
        .find(|n| {
            matches!(
                n.tag_name().name(),
                "rect"
                    | "circle"
                    | "ellipse"
                    | "line"
                    | "polyline"
                    | "polygon"
                    | "path"
                    | "boolean"
                    | "text"
            )
        })
        .context("shape needs geometry")
}

pub(super) fn resolve<'a, 'input>(
    ctx: &Moment<'_>,
    node: Element<'a, 'input>,
    appearance: bool,
) -> Result<Geometry<'a, 'input>> {
    let kind = node.tag_name().name();
    let mut is_open = matches!(kind, "line" | "polyline");
    let mut host_bounds = None;
    let mut is_compound = false;
    let region = match kind {
        "rect" => {
            let (bounds, radii) = rectangle(ctx, node)?;
            host_bounds = Some(bounds);
            if bounds.is_empty() {
                Region::default()
            } else {
                Region::exact(rounded_path(bounds, radii), rounded_box(bounds, radii))
            }
        }
        "circle" | "ellipse" => {
            let bounds = boxed_geometry(ctx, node)?.bounds;
            host_bounds = Some(bounds);
            if bounds.is_empty() {
                Region::default()
            } else {
                // The contour starts at the rightmost point.
                Region::exact(
                    Path::oval_with_start_index(bounds, PathDirection::CW, 1),
                    Outline::Ellipse(outline::bounds(bounds)),
                )
            }
        }
        "line" => Path::line(
            (ctx.required(node, "x1")?, ctx.required(node, "y1")?),
            (ctx.required(node, "x2")?, ctx.required(node, "y2")?),
        )
        .into(),
        "polyline" | "polygon" => {
            let points = ctx
                .points(node)?
                .into_iter()
                .map(|[x, y]| {
                    Ok(Point::new(
                        super::finite_scalar(x)?,
                        super::finite_scalar(y)?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            Path::polygon(&points, kind == "polygon", None, None).into()
        }
        "path" => {
            let data = ctx.path_data(node)?;
            if data.trim().is_empty() {
                Region::default()
            } else {
                let path = super::super::path::parse_geometry(&data)?;
                // Inspect validated path data before Skia coalesces move-only contours.
                // After the initial move, another move or a nonfinal close starts a subpath.
                let commands = data.trim();
                let body = commands.strip_suffix(['Z', 'z']).unwrap_or(commands);
                is_compound = body
                    .bytes()
                    .skip(1)
                    .any(|b| matches!(b, b'M' | b'm' | b'Z' | b'z'));
                is_open = ContourMeasureIter::new(&path, false, None).any(|c| !c.is_closed());
                let rule = match ctx.string(node, "fill-rule", "nonzero")?.as_str() {
                    "nonzero" => skia_safe::PathFillType::Winding,
                    "evenodd" => skia_safe::PathFillType::EvenOdd,
                    rule => bail!(
                        "{}",
                        ctx.error(node, format!("unknown path fill-rule {rule}"))
                    ),
                };
                path.with_fill_type(rule).into()
            }
        }
        "boolean" => boolean(ctx, node)?.into(),
        "text" => {
            let text = text::geometry(ctx, node, appearance)?;
            let bounds = text.region.path.compute_tight_bounds();
            return Ok(Geometry {
                source: node,
                region: text.region,
                paint_bounds: bounds,
                fills: text.fills,
                kind,
                is_open,
                is_compound,
                host_bounds: Some(text.bounds),
            });
        }
        _ => bail!(
            "{}",
            ctx.error(node, format!("unsupported geometry {kind}"))
        ),
    };
    let path = &region.path;
    ensure!(
        path.is_finite() && path.is_valid(),
        "computed geometry exceeds native coordinates"
    );
    let paint_bounds = host_bounds.unwrap_or_else(|| path.compute_tight_bounds());
    let host_bounds = host_bounds.or_else(|| (!path.is_empty()).then_some(paint_bounds));
    Ok(Geometry {
        source: node,
        region,
        paint_bounds,
        fills: Vec::new(),
        kind,
        is_open,
        is_compound,
        host_bounds,
    })
}

pub(crate) struct EditorBoxedGeometry {
    pub bounds: Rect,
    pub anchor: [f64; 2],
    pub offset: [f64; 2],
    pub size: [f64; 2],
}

pub(super) fn boxed_geometry(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
) -> Result<EditorBoxedGeometry> {
    let overrides = ctx
        .pose
        .and_then(|patch| patch.geometry(ctx.file.doc.path(), node.range().start, ctx.sample.time))
        .copied()
        .unwrap_or_default();
    let dimension = |name, index: usize| {
        let value = if let Some(value) = overrides[index] {
            value
        } else {
            ctx.number(node, name, None)?
        };
        ensure!(
            value.is_finite() && value >= 0.,
            "{}",
            ctx.error(node, format!("{name} must be finite and nonnegative"))
        );
        Ok(value)
    };
    let size = match node.tag_name().name() {
        "rect" => [dimension("width", 0)?, dimension("height", 1)?],
        "circle" => [dimension("r", 0)? * 2.; 2],
        "ellipse" => [dimension("rx", 0)? * 2., dimension("ry", 1)? * 2.],
        _ => unreachable!("boxed geometry has a rectangular or elliptical geometry owner"),
    };
    let anchor = [
        ctx.number(node, "anchor-u", Some(0.5))?,
        ctx.number(node, "anchor-v", Some(0.5))?,
    ];
    let offset = [
        ctx.number(node, "offset-x", Some(0.))?,
        ctx.number(node, "offset-y", Some(0.))?,
    ];
    let left = offset[0] - anchor[0] * size[0];
    let top = offset[1] - anchor[1] * size[1];
    let to_native = |value| {
        super::finite_scalar(value)
            .with_context(|| ctx.error(node, "computed geometry exceeds native coordinates"))
    };
    let bounds = Rect::new(
        to_native(left)?,
        to_native(top)?,
        to_native(left + size[0])?,
        to_native(top + size[1])?,
    );
    ensure!(
        bounds.width().is_finite() && bounds.height().is_finite(),
        "{}",
        ctx.error(node, "computed geometry exceeds native coordinates")
    );
    Ok(EditorBoxedGeometry {
        bounds,
        anchor,
        offset,
        size,
    })
}

pub(super) fn rectangle(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<(Rect, [f32; 4])> {
    let bounds = boxed_geometry(ctx, node)?.bounds;
    let radii = corner_radii(ctx, node)?.map(|r| r as f32);
    Ok((bounds, fit_radii(bounds, radii)))
}

fn corner_radii(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<[f64; 4]> {
    let read = |key: &str, base| {
        let value = ctx.number(node, key, Some(base))?;
        super::finite_scalar(value)
            .with_context(|| ctx.error(node, format!("{key} exceeds native coordinates")))?;
        Ok::<_, anyhow::Error>(value)
    };
    let default = read("corner-radius", 0.)?;
    let mut radii = [0.; 4];
    for (radius, name) in
        radii
            .iter_mut()
            .zip(["top-left", "top-right", "bottom-right", "bottom-left"])
    {
        *radius = read(&format!("corner-{name}-radius"), default)?;
        ensure!(*radius >= 0., "corner radii must be nonnegative");
    }
    Ok(radii)
}

/// Resolve the same sample as the native outline without rounding endpoints
/// to Skia coordinates. Only scatter needs this path. Even a fraction of a
/// pixel lost before subtracting two coordinates can remove an entire copy.
fn scatter_path(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<BezPath> {
    let kind = node.tag_name().name();
    let mut path = BezPath::new();
    match kind {
        "path" => {
            let data = ctx.path_data(node)?;
            return curve::curve_with_limit(&data, super::brush::POINTS as usize)
                .map_err(anyhow::Error::msg);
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

pub(super) fn fit_radii(bounds: Rect, radii: [f32; 4]) -> [f32; 4] {
    let (w, h) = (bounds.width(), bounds.height());
    let scale = [w, h, w, h]
        .into_iter()
        .enumerate()
        .map(|(i, edge)| (edge, radii[i] + radii[(i + 1) % 4]))
        .filter(|&(_, sum)| sum > 0.)
        .map(|(edge, sum)| edge / sum)
        .fold(1., f32::min);
    radii.map(|r| r * scale)
}

/// The box that `rounded_path` runs around, exactly.
pub(super) fn rounded_box(bounds: Rect, radii: [f32; 4]) -> Outline {
    Outline::Box {
        bounds: outline::bounds(bounds),
        radii,
    }
}

fn rounded_path(bounds: Rect, radii: [f32; 4]) -> Path {
    if radii == [0.; 4] {
        Path::rect(bounds, None)
    } else {
        let rounded = RRect::new_rect_radii(bounds, &radii.map(|r| Point::new(r, r)));
        Path::rrect_with_start_index(rounded, PathDirection::CW, 0)
    }
}

struct BooleanFrame<'a, 'input> {
    operands: roxmltree::Children<'a, 'input>,
    operation: PathOp,
    region: Option<Path>,
}

fn boolean_frame<'a, 'input>(
    ctx: &Moment<'_>,
    node: Element<'a, 'input>,
) -> Result<BooleanFrame<'a, 'input>> {
    let operation = match ctx.string(node, "type", "")?.as_str() {
        "union" => PathOp::Union,
        "intersection" => PathOp::Intersect,
        "subtraction" => PathOp::Difference,
        "exclusion" => PathOp::XOR,
        name => bail!("unknown boolean operation {name}"),
    };
    Ok(BooleanFrame {
        operands: node.children(),
        operation,
        region: None,
    })
}

fn boolean(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<Path> {
    // Fold in document order. Complete a nested region in local space before
    // applying its shape transform and resuming the enclosing operation.
    let mut parents = Vec::new();
    let mut current = boolean_frame(ctx, node)?;
    loop {
        let (shape, path) = if let Some(shape) = current.operands.find(|n| n.has_tag_name("shape"))
        {
            let source = element(shape)?;
            if source.has_tag_name("boolean") {
                parents.push((current, shape));
                current = boolean_frame(ctx, source)?;
                continue;
            }
            let geometry = resolve(ctx, source, false)?;
            ensure!(
                !geometry.is_open,
                "{}",
                ctx.error(source, "an open contour cannot be a boolean operand")
            );
            (shape, geometry.region.path)
        } else {
            let path = current.region.context("expected boolean operands")?;
            ensure!(
                path.is_finite() && path.is_valid(),
                "computed geometry exceeds native coordinates"
            );
            let Some((parent, shape)) = parents.pop() else {
                return Ok(path);
            };
            current = parent;
            (shape, path)
        };
        let operand = match super::place::transform(ctx, shape)? {
            Some(matrix) => path.try_make_transform(&matrix).with_context(|| {
                ctx.error(shape, "transformed geometry exceeds native coordinates")
            })?,
            None => Path::new(),
        };
        current.region = Some(match current.region {
            None => operand,
            Some(region) => region
                .op(&operand, current.operation)
                .context("could not combine boolean regions")?,
        });
    }
}

/// What a stroke draws: coverage as a path, or a brushed mark of tonal
/// artwork.
pub(super) enum Mark<'a> {
    Path(Path),
    Tone(super::brush::ToneMark<'a>),
}

/// The region a stroke covers. For a brush with tonal artwork it is the
/// footprint of the mark.
pub(super) fn stroke(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
) -> Result<Path> {
    Ok(match stroke_mark(ctx, node, geometry, None)? {
        Mark::Path(path) => path,
        Mark::Tone(mark) => mark.footprint().clone(),
    })
}

/// What a stroke draws. `pixel`, the length of one device pixel in local
/// units, sets the precision of the fit. Without a device use local units
/// and return a tonal mark as its footprint.
pub(super) fn stroke_mark<'a>(
    ctx: &Moment<'a>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
    pixel: Option<f32>,
) -> Result<Mark<'a>> {
    let width = ctx.required(node, "stroke-width")?;
    ensure!(width >= 0., "stroke-width must be nonnegative");
    let brush = super::brush::of(ctx, node)?;
    if brush.is_none() {
        super::brush::unbrushed(ctx, node)?;
    }
    if brush.is_some() {
        // Glyph and boolean outlines have no authored start or direction
        // to fit artwork to, and artwork has no side to move toward.
        ensure!(
            !matches!(geometry.kind, "text" | "boolean"),
            "{}",
            ctx.error(
                super::child(node, "brush").unwrap_or(node),
                "a brush requires a directed contour"
            )
        );
        ensure!(
            ctx.string(node, "stroke-align", "center")? == "center",
            "{}",
            ctx.error(node, "a brushed stroke is centered on its contour")
        );
    }
    let trimmed = super::child(node, "trim")
        .map(|trim| select(ctx, trim, geometry, brush.as_ref(), pixel.unwrap_or(1.)))
        .transpose()?;
    if width == 0. || geometry.region.path.is_empty() {
        return Ok(Mark::Path(Path::new()));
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
        return Ok(Mark::Path(Path::new()));
    }
    if let Some(brush) = brush {
        // Artwork replaces the band, its caps and its joins.
        // What the fit reports belongs to the brush.
        let at_brush = |error: anyhow::Error| {
            ctx.error(
                super::child(node, "brush").unwrap_or(node),
                format!("{error:#}"),
            )
        };
        #[cfg(feature = "skia-gpu")]
        if pixel.is_none()
            && let Some(batch) = ctx.brushes
            && let Some(footprint) = batch.layouts().local_footprint(&brush, path, width, window)
        {
            return Ok(Mark::Path(footprint));
        }
        let sampled;
        let pieces = if brush.scatters() {
            sampled = scatter_path(ctx, geometry.source).map_err(at_brush)?;
            Pieces::Scatter(&sampled)
        } else {
            Pieces::from(path)
        };
        if let Some(pixel) = pixel {
            #[cfg(feature = "skia-gpu")]
            let layouts = ctx.brushes.map(|batch| {
                (
                    batch.layouts(),
                    batch.mesh_use(ctx.layers.discarded, ctx.layers.filtered),
                )
            });
            #[cfg(not(feature = "skia-gpu"))]
            let layouts = None;
            if let Some(mark) =
                super::brush::tone(&brush, pieces.clone(), width, pixel, window, layouts)
                    .map_err(at_brush)?
            {
                return Ok(Mark::Tone(mark));
            }
        }
        return super::brush::coverage(&brush, pieces, width, pixel.unwrap_or(1.), window)
            .map(Mark::Path)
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
            .map(Mark::Path)
    } else {
        Ok(Mark::Path(outline))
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
    brush: Option<&super::brush::Brush<'_>>,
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
        return super::super::path::segment_contours(&contours, total, [start, end])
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
    use crate::media::VideoReader;
    use crate::project::FrameRate;
    use crate::render::ncf::Scene;
    use crate::render::ncf::testing::*;
    use anyhow::Result;
    use nothing_format::ncf::NcfDocument;
    use std::cell::RefCell;
    use std::path::Path;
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
                    let (_, rgba) = scene.paint_rig_cpu(frame, FrameRate(24, 1))?;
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
        let draw = |path, align| stroke(path, align, "")?.paint_rig_cpu(0, FrameRate(24, 1));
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
    fn rectangle_registration_defaults_to_center_on_each_omitted_axis() -> Result<()> {
        let scene = fixture("conformance/boxed-geometry/centered-rectangle.nothing", &[])?;
        let reader = RefCell::new(VideoReader::default());
        for (frame, moving) in [
            (0, (26..38, 20..28)),
            (4, (28..36, 18..30)),
            (8, (28..36, 14..34)),
        ] {
            let raster = scene.paint_frame(
                [80, 56],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )?;
            let boxes = [moving, (56..66, 8..14), (56..66, 21..27), (51..61, 40..46)];
            for y in 0..56 {
                for x in 0..80 {
                    let white = boxes
                        .iter()
                        .any(|(xs, ys)| xs.contains(&x) && ys.contains(&y));
                    assert_eq!(
                        pixel(&raster, x, y),
                        if white { [255; 4] } else { [0; 4] },
                        "frame {frame} at ({x}, {y})"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn boxed_clearance_resizes_about_the_sampled_anchor() -> Result<()> {
        let scene = fixture("conformance/boxed-geometry/clearance.nothing", &[])?;
        let reader = RefCell::new(VideoReader::default());
        for (frame, edges) in [
            (0, [[56, 88], [56, 88]]),
            (4, [[36, 84], [40, 88]]),
            (8, [[16, 80], [24, 88]]),
            (0, [[56, 88], [56, 88]]),
        ] {
            let raster = scene.paint_frame(
                [112, 48],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )?;
            for (y, [left, right]) in [12, 36].into_iter().zip(edges) {
                for (x, rgba) in [
                    (left - 1, [0; 4]),
                    (left, [255, 128, 64, 255]),
                    (right - 1, [255, 128, 64, 255]),
                    (right, [0; 4]),
                ] {
                    assert_eq!(pixel(&raster, x, y), rgba, "frame {frame} ({x}, {y})");
                }
            }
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
                &RefCell::default(),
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
                &RefCell::default(),
                None,
            )?;
            assert_eq!(pixel(&raster, probe.0, probe.1)[3], alpha, "{start}..{end}");
        }
        Ok(())
    }

    #[test]
    fn canonical_rectangle_and_editable_cutout_match_upstream_probes() -> Result<()> {
        let fps = FrameRate(24, 1);
        let time = SampleTime::at(0, None, 0);
        let rectangle = fixture("conformance/rectangle.nothing", &[])?;
        let raster = rectangle.paint_frame([64, 64], time, fps, true, &RefCell::default(), None)?;
        assert_eq!(pixel(&raster, 12, 12), [0xCD, 0x68, 0x43, 0xFF]);
        assert_eq!(pixel(&raster, 4, 4), [0; 4]);
        assert_eq!(pixel(&raster, 50, 20), [0; 4]);

        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Bold.ttf");
        let cutout = fixture("conformance/cutout.nothing", &[("PT Serif", 700, &font)])?;
        let raster = cutout.paint_frame([304, 64], time, fps, true, &RefCell::default(), None)?;
        assert_eq!(pixel(&raster, 16, 32), [51, 102, 255, 255]);
        assert_eq!(pixel(&raster, 48, 32), [0; 4]);
        for x in [148, 175, 209, 229, 243] {
            assert_eq!(pixel(&raster, x, 30), [0; 4], "{x}");
        }
        for x in [156, 185, 202, 219] {
            assert_eq!(pixel(&raster, x, 24), [41, 84, 126, 255], "{x}");
        }
        assert!((113..296).all(|x| pixel(&raster, x, 36) == [255; 4]));
        Ok(())
    }

    #[test]
    fn compact_svg_flags_and_trim_match_upstream_probes() -> Result<()> {
        let scene = fixture("examples/path-syntax.nothing", &[])?;
        for (frame, expected) in [
            (0, [0, 0, 0]),
            (12, [255, 255, 0]),
            (24, [255, 255, 255]),
            (12, [255, 255, 0]),
        ] {
            let raster = scene.paint_frame(
                [120, 92],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            let observed = [(31, 64), (51, 56), (88, 64)].map(|(x, y)| pixel(&raster, x, y)[3]);
            assert_eq!(observed, expected, "frame {frame}");
        }
        Ok(())
    }

    #[test]
    fn path_morph_paints_and_moves_its_vertex_attachment() -> Result<()> {
        let scene = source(
            r##"<scene width="36" height="36" frame-rate="24">
                <shape>
                    <path d="M4 4 H28 V12 H4 Z">
                        <animate attributeName="d" fill="freeze">
                            <key frame="0" value="M4 4 H28 V12 H4 Z" ease="linear"/>
                            <key frame="8" value="M4 4 H28 V28 H4 Z"/>
                        </animate>
                    </path>
                    <fill><paint><solid color="#0080FFFF"/></paint></fill>
                    <shape vertex="2">
                        <circle r="2"/>
                        <fill><paint><solid color="#FF0000FF"/></paint></fill>
                    </shape>
                </shape>
            </scene>"##,
        )?;
        let reader = RefCell::default();
        for (frame, bottom) in [(0, 12), (4, 20), (8, 28), (4, 20), (0, 12)] {
            let raster = scene.paint_frame(
                [36, 36],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )?;
            for (x, y, expected) in [
                (10, bottom - 1, [0, 128, 255, 255]),
                (10, bottom, [0; 4]),
                (28, bottom - 3, [0; 4]),
                (28, bottom, [255, 0, 0, 255]),
                (28, bottom + 3, [0; 4]),
            ] {
                assert_eq!(
                    pixel(&raster, x, y),
                    expected,
                    "frame {frame} at ({x}, {y})"
                );
            }
        }
        Ok(())
    }
}
