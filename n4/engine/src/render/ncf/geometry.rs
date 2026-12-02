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
        host_bounds,
    })
}

pub(super) fn compound(path: &Path) -> bool {
    path.verbs()
        .iter()
        .filter(|&&verb| verb == PathVerb::Move)
        .take(2)
        .count()
        > 1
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
    let trimmed = super::child(node, "trim")
        .map(|trim| trim_path(ctx, trim, geometry))
        .transpose()?;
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
    ensure!(
        geometry.kind != "path" || !compound(&geometry.path),
        "{}",
        ctx.error(node, "compound-path trim is outside NCF Level 1")
    );
    let mut contours = ContourMeasureIter::new(&geometry.path, false, Some(4.));
    let Some(contour) = contours.next() else {
        return Ok(Path::new());
    };
    ensure!(
        contours.next().is_none(),
        "{}",
        ctx.error(node, "compound-path trim is outside NCF Level 1")
    );
    let start = ctx.required(node, "start")?;
    let end = ctx.required(node, "end")?;
    let range = end - start;
    if !contour.is_closed() {
        ensure!(
            (0. ..=1.).contains(&start) && (0. ..=1.).contains(&end),
            "{}",
            ctx.error(node, "open-contour trim must be in [0, 1]")
        );
    }
    if range <= 0. {
        return Ok(Path::new());
    }
    if range >= 1. {
        return Ok(geometry.path.clone());
    }
    let start = if contour.is_closed() {
        start.rem_euclid(1.)
    } else {
        start
    };
    let end = start + range;
    let length = contour.length();
    let mut path = PathBuilder::new();
    let began = contour.get_segment(start * length, end.min(1.) * length, &mut path, true);
    if end > 1. {
        let _ = contour.get_segment(0., (end - 1.) * length, &mut path, !began);
    }
    Ok(path.detach())
}
