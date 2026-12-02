use super::{Element, PictureContext, elements, text};
use anyhow::{Context, Result, bail, ensure};
use skia_safe::{
    ContourMeasureIter, Paint, Path, PathBuilder, PathDirection, PathOp, PathVerb, Point, RRect,
    Rect, paint, path_utils,
};

pub(super) struct Geometry<'a, 'input> {
    pub(super) path: Path,
    pub(super) paint_bounds: Rect,
    pub(super) fills: Vec<(Path, Element<'a, 'input>)>,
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
    ctx: &PictureContext<'_>,
    node: Element<'a, 'input>,
    appearance: bool,
) -> Result<Geometry<'a, 'input>> {
    let kind = node.tag_name().name();
    let mut is_open = matches!(kind, "line" | "polyline");
    let mut host_bounds = None;
    let mut is_compound = false;
    let path = match kind {
        "rect" => {
            let (bounds, radii) = rectangle(ctx, node)?;
            host_bounds = Some(bounds);
            if bounds.is_empty() {
                return Ok(Geometry {
                    path: Path::new(),
                    paint_bounds: bounds,
                    fills: Vec::new(),
                    kind,
                    is_open,
                    is_compound,
                    host_bounds,
                });
            }
            rounded_path(bounds, radii)
        }
        "circle" | "ellipse" => {
            let [cx, cy] = [ctx.scalar(node, "cx", 0.)?, ctx.scalar(node, "cy", 0.)?];
            let [rx, ry] = if kind == "circle" {
                [ctx.required(node, "r")?; 2]
            } else {
                [ctx.required(node, "rx")?, ctx.required(node, "ry")?]
            };
            ensure!(rx >= 0. && ry >= 0., "ellipse radii must be nonnegative");
            let bounds = Rect::new(cx - rx, cy - ry, cx + rx, cy + ry);
            host_bounds = Some(bounds);
            if rx == 0. || ry == 0. {
                Path::new()
            } else {
                Path::oval_with_start_index(bounds, PathDirection::CW, 0)
            }
        }
        "line" => Path::line(
            (ctx.required(node, "x1")?, ctx.required(node, "y1")?),
            (ctx.required(node, "x2")?, ctx.required(node, "y2")?),
        ),
        "polyline" | "polygon" => {
            let points = ctx.string(node, "points", "")?;
            let points = points
                .split_whitespace()
                .map(|pair| {
                    let (x, y) = pair.split_once(',').context("expected an x,y point pair")?;
                    Ok(Point::new(
                        super::finite_scalar(x.parse()?)?,
                        super::finite_scalar(y.parse()?)?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            Path::polygon(&points, kind == "polygon", None, None)
        }
        "path" => {
            let data = ctx.string(node, "d", "")?;
            if data.trim().is_empty() {
                Path::new()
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
                path.with_fill_type(rule)
            }
        }
        "boolean" => boolean(ctx, node)?,
        "text" => {
            let text = text::geometry(ctx, node, appearance)?;
            let bounds = text.path.compute_tight_bounds();
            return Ok(Geometry {
                path: text.path,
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
    ensure!(
        path.is_finite() && path.is_valid(),
        "computed geometry exceeds native coordinates"
    );
    let paint_bounds = path.compute_tight_bounds();
    let host_bounds = host_bounds.or_else(|| (!path.is_empty()).then_some(paint_bounds));
    Ok(Geometry {
        path,
        paint_bounds,
        fills: Vec::new(),
        kind,
        is_open,
        is_compound,
        host_bounds,
    })
}

pub(super) fn rectangle(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
) -> Result<(Rect, [f32; 4])> {
    let [x, y] = [ctx.scalar(node, "x", 0.)?, ctx.scalar(node, "y", 0.)?];
    let [w, h] = [ctx.required(node, "width")?, ctx.required(node, "height")?];
    ensure!(
        w >= 0. && h >= 0.,
        "rectangle dimensions must be nonnegative"
    );
    let default = ctx.scalar(node, "corner-radius", 0.)?;
    let mut radii = [0.; 4];
    for (radius, name) in
        radii
            .iter_mut()
            .zip(["top-left", "top-right", "bottom-right", "bottom-left"])
    {
        *radius = ctx.scalar(node, &format!("corner-{name}-radius"), f64::from(default))?;
        ensure!(*radius >= 0., "corner radii must be nonnegative");
    }
    let bounds = Rect::from_xywh(x, y, w, h);
    Ok((bounds, fit_radii(bounds, radii)))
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

pub(super) fn rounded_path(bounds: Rect, radii: [f32; 4]) -> Path {
    if radii == [0.; 4] {
        Path::rect(bounds, None)
    } else {
        let rounded = RRect::new_rect_radii(bounds, &radii.map(|r| Point::new(r, r)));
        Path::rrect_with_start_index(rounded, PathDirection::CW, 0)
    }
}

fn boolean(ctx: &PictureContext<'_>, node: Element<'_, '_>) -> Result<Path> {
    let operation = match ctx.string(node, "type", "")?.as_str() {
        "union" => PathOp::Union,
        "intersection" => PathOp::Intersect,
        "subtraction" => PathOp::Difference,
        "exclusion" => PathOp::XOR,
        name => bail!("unknown boolean operation {name}"),
    };
    let mut operands = elements(node).filter(|n| n.has_tag_name("shape"));
    let first = operands.next().context("expected boolean operands")?;
    let operand = |shape| {
        let geometry = element(shape)?;
        let source = resolve(ctx, geometry, false)?;
        ensure!(
            !source.is_open,
            "{}",
            ctx.error(geometry, "an open contour cannot be a boolean operand")
        );
        let Some(matrix) = super::transform(ctx, shape)? else {
            return Ok(Path::new());
        };
        source
            .path
            .try_make_transform(&matrix)
            .with_context(|| ctx.error(shape, "transformed geometry exceeds native coordinates"))
    };
    let mut region = operand(first)?;
    for shape in operands {
        region = region
            .op(&operand(shape)?, operation)
            .context("could not combine boolean regions")?;
    }
    Ok(region)
}

pub(super) fn stroke(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
) -> Result<Path> {
    let width = ctx.required(node, "stroke-width")?;
    ensure!(width >= 0., "stroke-width must be nonnegative");
    let trimmed = super::child(node, "trim")
        .map(|trim| trim_path(ctx, trim, geometry))
        .transpose()?;
    if width == 0. || geometry.path.is_empty() {
        return Ok(Path::new());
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
    ensure!(limit >= 1., "stroke-miterlimit must be at least one");
    let align = ctx.string(node, "stroke-align", "center")?;
    let aligned = align != "center" && !geometry.is_open;
    if align != "center" {
        ensure!(
            matches!(align.as_str(), "inside" | "outside"),
            "unknown stroke-align {align}"
        );
        ensure!(
            !matches!(geometry.kind, "text" | "boolean")
                && ContourMeasureIter::new(&geometry.path, false, None).count() <= 1,
            "inside and outside stroke alignment require one simple closed contour"
        );
    }
    let path = trimmed.as_ref().unwrap_or(&geometry.path);
    if path.is_empty() {
        return Ok(Path::new());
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
        outline
            .op(
                &geometry.path,
                if align == "inside" {
                    PathOp::Intersect
                } else {
                    PathOp::Difference
                },
            )
            .context("could not align stroke")
    } else {
        Ok(outline)
    }
}

fn trim_path(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
) -> Result<Path> {
    ensure!(
        !matches!(geometry.kind, "text" | "boolean"),
        "{}",
        ctx.error(node, "trim requires a directed contour")
    );
    let mut contours = ContourMeasureIter::new(&geometry.path, false, Some(4.));
    let is_compound = geometry.is_compound;
    let single = if is_compound { None } else { contours.next() };
    let closed = !is_compound
        && single.as_ref().map_or_else(
            || {
                if geometry.kind == "path" {
                    geometry.path.verbs().last() == Some(&PathVerb::Close)
                } else {
                    !geometry.is_open
                }
            },
            |contour| contour.is_closed(),
        );
    let read = |name| {
        ctx.sample
            .scalar_checked(node, name, None, |value| {
                closed || (0. ..=1.).contains(&value)
            })
            .with_context(|| {
                let domain = if closed { "finite" } else { "in [0, 1]" };
                ctx.error(node, format!("trim {name} must be {domain}"))
            })
    };
    let start = read("start")?;
    let end = read("end")?;
    let range = end - start;
    if range <= 0. {
        return Ok(Path::new());
    }
    if covers_full_turn(start, end) {
        return Ok(geometry.path.clone());
    }
    if is_compound {
        let contours: Vec<_> = contours.collect();
        let total = contours.iter().map(|c| f64::from(c.length())).sum::<f64>();
        ensure!(total.is_finite(), "nonfinite measured path length");
        return super::super::path::segment_contours(&contours, total, [start, end]);
    }
    let Some(contour) = single else {
        return Ok(Path::new());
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
    Ok(path.detach())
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
