//! Lower one sampled local geometry and its drawing operations to standalone SVG.
use crate::Context;
use crate::xml::UnqualifiedAttributes;
use base64::{Engine, engine::general_purpose::STANDARD};
use kurbo::BezPath;
use roxmltree::Node;
use std::fmt::Write;

pub(crate) mod attachment;
mod boolean;
mod box_shadow;
mod brush;
pub(crate) mod clip;
pub(crate) mod mesh;
pub(crate) mod path;
mod rounded_rect;
mod trim;

use rounded_rect::RoundedRect;

type Result<T> = std::result::Result<T, String>;
type Point = (f64, f64);

fn elements<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(|child| {
        child.is_element() && !matches!(child.tag_name().name(), "animate" | "morph-target")
    })
}

pub(crate) fn geometry<'a, 'i>(shape: Node<'a, 'i>) -> Node<'a, 'i> {
    // Document validation checks the cardinality before lowering.
    elements(shape)
        .find(|n| crate::schema::GEOMETRIES.contains(&crate::tag(*n)))
        .unwrap()
}

fn fill_rule(ctx: &Context, source: Node) -> Result<String> {
    if source.has_tag_name("path") {
        value(ctx, source, "fill-rule", "nonzero")
    } else {
        Ok("nonzero".into())
    }
}

pub(crate) fn geometry_coverage(ctx: &mut Context, shape: Node) -> Result<String> {
    let source = geometry(shape);
    let geometry = if source.has_tag_name("text") {
        boolean::text_contour(ctx, source)?
    } else {
        contour(ctx, source)?
    };
    Ok(format!(
        r#"<path fill="white" fill-rule="{}" d="{}"/>"#,
        fill_rule(ctx, source)?,
        geometry.path
    ))
}

fn nonnegative(ctx: &Context, node: Node, name: &str) -> Result<f64> {
    let value = ctx.required(node, name)?;
    if value < 0.0 {
        Err(ctx.error(node, &format!("{name} must be nonnegative")))
    } else {
        Ok(value)
    }
}

fn registration(ctx: &Context, node: Node) -> Result<(Point, Point)> {
    let anchor = (
        ctx.scalar(node, "anchor-u", 0.5)?,
        ctx.scalar(node, "anchor-v", 0.5)?,
    );
    let offset = (
        ctx.scalar(node, "offset-x", 0.0)?,
        ctx.scalar(node, "offset-y", 0.0)?,
    );
    Ok((anchor, offset))
}

fn value(ctx: &Context, node: Node, name: &str, default: &str) -> Result<String> {
    ctx.string(
        node,
        name,
        node.unqualified_attribute(name).unwrap_or(default),
    )
}

fn unit(ctx: &Context, node: Node, name: &str) -> Result<f64> {
    let value = ctx.required(node, name)?;
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(ctx.error(node, &format!("{name} must be between zero and one")))
    }
}

pub(crate) fn color_css(c: [f64; 4]) -> String {
    let [r, g, b, _] = c.map(|v| v * 255.0);
    if [r, g, b].iter().all(|v| (*v - v.round()).abs() < 1e-12) {
        format!(
            "#{:02x}{:02x}{:02x}",
            r.round() as u8,
            g.round() as u8,
            b.round() as u8
        )
    } else {
        format!("rgb({}%,{}%,{}%)", c[0] * 100.0, c[1] * 100.0, c[2] * 100.0)
    }
}

fn solid_stack(ctx: &Context, owner: Node) -> Result<[f64; 4]> {
    let mut dst = [0.0; 4];
    for paint in elements(owner).filter(|n| n.has_tag_name("paint")) {
        let source = elements(paint)
            .next()
            .ok_or_else(|| ctx.error(paint, "paint needs a value"))?;
        if !source.has_tag_name("solid") {
            return Err(ctx.error(source, "this paint stack requires solid paints"));
        }
        let src = ctx.color(source, "color")?;
        let mode = value(ctx, paint, "blend-mode", "normal")?;
        let alpha = src[3] + dst[3] * (1.0 - src[3]);
        for c in 0..3 {
            let blend = match mode.as_str() {
                "normal" => src[c],
                "multiply" => src[c] * dst[c],
                "screen" => src[c] + dst[c] - src[c] * dst[c],
                _ => return Err(ctx.error(paint, "unknown paint blend mode")),
            };
            let premul = src[3] * ((1.0 - dst[3]) * src[c] + dst[3] * blend)
                + (1.0 - src[3]) * dst[3] * dst[c];
            dst[c] = if alpha == 0.0 { 0.0 } else { premul / alpha };
        }
        dst[3] = alpha;
    }
    Ok(dst)
}

// Paint coverage is applied once. The bottom paint supplies the mode of the
// assembled stack against earlier operations inside the drawable's isolation.
fn stack_blend(ctx: &Context, owner: Node) -> Result<String> {
    let bottom = elements(owner).find(|n| n.has_tag_name("paint")).unwrap();
    let mode = value(ctx, bottom, "blend-mode", "normal")?;
    match mode.as_str() {
        "normal" => Ok(String::new()),
        "multiply" | "screen" => Ok(format!(r#" style="mix-blend-mode:{mode}""#)),
        _ => Err(ctx.error(bottom, "unknown paint blend mode")),
    }
}

pub(crate) fn fill(ctx: &mut Context, node: Node) -> Result<String> {
    let color = solid_stack(ctx, node)?;
    let blend = stack_blend(ctx, node)?;
    Ok(format!(
        "fill=\"{}\" fill-opacity=\"{}\"{blend}",
        color_css(color),
        color[3]
    ))
}

fn paint(ctx: &mut Context, owner: Node, defs: &mut String, channel: &str) -> Result<String> {
    let blend = stack_blend(ctx, owner)?;
    let paints: Vec<_> = elements(owner)
        .filter(|n| n.has_tag_name("paint"))
        .collect();
    if let [entry] = paints.as_slice() {
        let source = elements(*entry)
            .next()
            .ok_or_else(|| ctx.error(*entry, "paint needs a value"))?;
        if source.has_tag_name("gradient") {
            let id = ctx.id();
            let kind = value(ctx, source, "type", "")?;
            let tag = match kind.as_str() {
                "linear" => "linearGradient",
                "radial" => "radialGradient",
                _ => {
                    return Err(ctx.error(
                        source,
                        &format!("preview does not support {kind} gradients"),
                    ));
                }
            };
            if value(ctx, source, "gradientUnits", "")? != "userSpaceOnUse" {
                return Err(ctx.error(source, "gradient requires gradientUnits=userSpaceOnUse"));
            }
            write!(
                defs,
                "<{tag} id=\"{id}\" gradientUnits=\"userSpaceOnUse\" color-interpolation=\"sRGB\""
            )
            .unwrap();
            let fields: &[&str] = if kind == "linear" {
                &["x1", "y1", "x2", "y2"]
            } else {
                &["cx", "cy", "r"]
            };
            let mut numbers = Vec::new();
            for &field in fields {
                let n = ctx.required(source, field)?;
                write!(defs, " {field}=\"{n}\"").unwrap();
                numbers.push(n);
            }
            if (kind == "linear" && numbers[0..2] == numbers[2..4])
                || (kind == "radial" && numbers[2] <= 0.0)
            {
                return Err(ctx.error(source, "degenerate gradient geometry"));
            }
            defs.push('>');
            let mut last: f64 = 0.0;
            for stop in elements(source) {
                let c = ctx.color(stop, "stop-color")?;
                last = last.max(unit(ctx, stop, "offset")?);
                write!(
                    defs,
                    "<stop offset=\"{last}\" stop-color=\"{}\" stop-opacity=\"{}\"/>",
                    color_css(c),
                    c[3]
                )
                .unwrap();
            }
            write!(defs, "</{tag}>").unwrap();
            return Ok(format!("{channel}=\"url(#{id})\"{blend}"));
        }
    }
    let c = solid_stack(ctx, owner)?;
    Ok(format!(
        "{channel}=\"{}\" {channel}-opacity=\"{}\"{blend}",
        color_css(c),
        c[3]
    ))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Boundary {
    Rect(f64, f64, f64, f64),
    RoundedRect(RoundedRect),
    Oval(f64, f64, f64, f64),
}
impl Boundary {
    fn bbox(self) -> (f64, f64, f64, f64) {
        match self {
            Self::Rect(x, y, w, h) => (x, y, x + w, y + h),
            Self::RoundedRect(rect) => {
                let (x, y, w, h) = rect.bounds();
                (x, y, x + w, y + h)
            }
            Self::Oval(cx, cy, rx, ry) => (cx - rx, cy - ry, cx + rx, cy + ry),
        }
    }
    fn contains(self, other: Self) -> bool {
        if self == other {
            return true;
        }
        let (l, t, r, b) = other.bbox();
        match self {
            Self::Rect(..) => {
                let (x, y, r1, b1) = self.bbox();
                x <= l && y <= t && r1 >= r && b1 >= b
            }
            Self::RoundedRect(rect) => {
                matches!(other, Self::RoundedRect(inner) if rect.contains_rounded(inner))
                    || [(l, t), (l, b), (r, t), (r, b)]
                        .into_iter()
                        .all(|point| rect.contains_point(point))
            }
            Self::Oval(cx, cy, rx, ry) if rx > 0.0 && ry > 0.0 => [(l, t), (l, b), (r, t), (r, b)]
                .iter()
                .all(|&(x, y)| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0),
            _ => false,
        }
    }
}

#[derive(Clone)]
struct Contour {
    path: String,
    closed: bool,
    trim_curve: Option<BezPath>,
    boundary: Option<Boundary>,
}

fn line_path(points: &[Point], close: bool) -> String {
    let mut path = String::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        let command = if i == 0 { "M" } else { "L" };
        write!(path, "{command}{x} {y}").unwrap();
    }
    if close && !path.is_empty() {
        path.push('Z');
    }
    path
}

impl Contour {
    fn polygon(points: Vec<Point>, closed: bool) -> Self {
        let path = line_path(&points, closed);
        let mut curve = BezPath::new();
        if let Some((&first, rest)) = points.split_first() {
            curve.move_to(first);
            for &point in rest {
                curve.line_to(point);
            }
            if closed {
                curve.close_path();
            }
        }
        Self {
            path,
            closed,
            trim_curve: Some(curve),
            boundary: None,
        }
    }
    fn rectangle(ctx: &Context, node: Node) -> Result<Self> {
        let width = nonnegative(ctx, node, "width")?;
        let height = nonnegative(ctx, node, "height")?;
        let ((u, v), (gx, gy)) = registration(ctx, node)?;
        let x = (-u).mul_add(width, gx);
        let y = (-v).mul_add(height, gy);
        let uniform = ctx.scalar(node, "corner-radius", 0.0)?;
        let radii = [
            ctx.scalar(node, "corner-top-left-radius", uniform)?,
            ctx.scalar(node, "corner-top-right-radius", uniform)?,
            ctx.scalar(node, "corner-bottom-right-radius", uniform)?,
            ctx.scalar(node, "corner-bottom-left-radius", uniform)?,
        ];
        let boundary = RoundedRect::new(x, y, width, height, radii)
            .map_or(Boundary::Rect(x, y, width, height), Boundary::RoundedRect);
        Self::registered(ctx, node, boundary)
    }
    fn oval(ctx: &Context, node: Node, rx: f64, ry: f64) -> Result<Self> {
        let ((u, v), (gx, gy)) = registration(ctx, node)?;
        // Measure from the center anchor. When the diameter exceeds f64's
        // range, apply the factor of two to the fraction to preserve the center.
        let center = |anchor: f64, offset: f64, radius: f64| {
            let shift = 0.5 - anchor;
            let diameter = 2.0 * radius;
            if diameter.is_finite() {
                shift.mul_add(diameter, offset)
            } else {
                (2.0 * shift).mul_add(radius, offset)
            }
        };
        let boundary = Boundary::Oval(center(u, gx, rx), center(v, gy, ry), rx, ry);
        Self::registered(ctx, node, boundary)
    }
    fn registered(ctx: &Context, node: Node, boundary: Boundary) -> Result<Self> {
        let (l, t, r, b) = boundary.bbox();
        if [l, t, r, b].into_iter().all(f64::is_finite) {
            Ok(Self::simple(boundary))
        } else {
            Err(ctx.error(node, "registered box is not finite"))
        }
    }
    fn simple(boundary: Boundary) -> Self {
        let mut result = match boundary {
            Boundary::Rect(x, y, w, h) => {
                Self::polygon(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)
            }
            Boundary::RoundedRect(rect) => Self {
                path: rect.path(),
                closed: true,
                trim_curve: None,
                boundary: None,
            },
            Boundary::Oval(x, y, rx, ry) => Self {
                path: format!(
                    "M{} {y}A{rx} {ry} 0 1 1 {} {y}A{rx} {ry} 0 1 1 {} {y}Z",
                    x + rx,
                    x - rx,
                    x + rx
                ),
                closed: true,
                trim_curve: None,
                boundary: None,
            },
        };
        let (l, t, r, b) = boundary.bbox();
        if r == l || t == b {
            result.path.clear();
            result.trim_curve = Some(BezPath::new());
        }
        result.boundary = Some(boundary);
        result
    }
}

fn parsed_path(ctx: &mut Context, node: Node) -> Result<Contour> {
    let data = ctx
        .sample
        .path_data(node)
        .map_err(|e| ctx.error(node, &e))?;
    let curve = path::curve(&data).map_err(|e| ctx.error(node, &e))?;
    let closed = curve
        .elements()
        .split(|element| matches!(element, kurbo::PathEl::MoveTo(_)))
        .all(|subpath| matches!(subpath.last(), None | Some(kurbo::PathEl::ClosePath)));
    Ok(Contour {
        path: data,
        closed,
        trim_curve: Some(curve),
        boundary: None,
    })
}

fn contour(ctx: &mut Context, node: Node) -> Result<Contour> {
    match sampled_contour(ctx, node) {
        Ok(geometry) => Ok(geometry),
        Err(error) => {
            ctx.report_invalid_geometry(node, error)?;
            Ok(Contour::polygon(Vec::new(), false))
        }
    }
}

fn sampled_contour(ctx: &mut Context, node: Node) -> Result<Contour> {
    let n = |name| ctx.required(node, name);
    let nn = |name| nonnegative(ctx, node, name);
    match node.tag_name().name() {
        "rect" => Contour::rectangle(ctx, node),
        "circle" => {
            let r = nn("r")?;
            Contour::oval(ctx, node, r, r)
        }
        "ellipse" => Contour::oval(ctx, node, nn("rx")?, nn("ry")?),
        "line" => Ok(Contour::polygon(
            vec![(n("x1")?, n("y1")?), (n("x2")?, n("y2")?)],
            false,
        )),
        "polygon" | "polyline" => {
            let points = ctx.sample.points(node).map_err(|e| ctx.error(node, &e))?;
            Ok(Contour::polygon(points, node.has_tag_name("polygon")))
        }
        "path" => parsed_path(ctx, node),
        "boolean" => boolean::contour(ctx, node),
        _ => Err(ctx.error(
            node,
            "preview requires a supported geometric contour in this role",
        )),
    }
}

fn trim_path(ctx: &Context, contour: &Contour, node: Node) -> Result<String> {
    let compound = contour
        .trim_curve
        .as_ref()
        .is_some_and(trim::has_multiple_subpaths);
    let wraps = contour.closed && !compound;
    let start = ctx.trim_endpoint(node, "start", wraps)?;
    let end = ctx.trim_endpoint(node, "end", wraps)?;
    if let Some(Boundary::RoundedRect(rect)) = contour.boundary {
        return rect
            .trim(&contour.path, start, end)
            .map_err(|message| ctx.error(node, message));
    }
    let oval;
    let curve = match (&contour.trim_curve, contour.boundary) {
        (Some(curve), _) => curve,
        (None, Some(Boundary::Oval(cx, cy, rx, ry))) => {
            oval = path::ellipse(cx, cy, rx, ry).map_err(|e| ctx.error(node, &e))?;
            &oval
        }
        _ => return Err(ctx.error(node, "trim requires one directed source contour")),
    };
    if trim::covers_full_turn(start, end) {
        return Ok(contour.path.clone());
    }
    trim::extract(curve, start, end)
        .map(|selected| selected.to_svg())
        .map_err(|message| ctx.error(node, message))
}

fn draw_fill(
    ctx: &mut Context,
    fill: Node,
    geometry: &Contour,
    rule: &str,
    defs: &mut String,
) -> Result<String> {
    if let Some(image) = fill.descendants().find(|n| n.has_tag_name("image")) {
        let (x, y, width, height) = match geometry.boundary {
            Some(Boundary::RoundedRect(rect)) => rect.bounds(),
            Some(Boundary::Rect(x, y, width, height)) => (x, y, width, height),
            _ => return Err(ctx.error(image, "image fill preview requires rectangle geometry")),
        };
        if elements(fill).count() != 1 {
            return Err(ctx.error(image, "image fill preview requires one paint"));
        }
        let blend = stack_blend(ctx, fill)?;
        if value(ctx, image, "preserveAspectRatio", "xMidYMid slice")? != "xMidYMid slice" {
            return Err(ctx.error(image, "image fill preview requires xMidYMid slice"));
        }
        let (media_type, bytes) = ctx.read_image(image)?;
        if geometry.path.is_empty() {
            return Ok(String::new());
        }
        let clip = if matches!(geometry.boundary, Some(Boundary::RoundedRect(_))) {
            let id = ctx.id();
            write!(
                defs,
                "<clipPath id=\"{id}\"><path d=\"{}\"/></clipPath>",
                geometry.path
            )
            .unwrap();
            format!(" clip-path=\"url(#{id})\"")
        } else {
            String::new()
        };
        let data = STANDARD.encode(bytes);
        return Ok(format!(
            r#"<image x="{x}" y="{y}" width="{width}" height="{height}" preserveAspectRatio="xMidYMid slice" overflow="hidden" xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="data:{media_type};base64,{data}"{clip}{blend}/>"#
        ));
    }
    let attrs = paint(ctx, fill, defs, "fill")?;
    Ok(format!(
        r#"<path d="{}" fill-rule="{rule}" {attrs}/>"#,
        geometry.path
    ))
}

pub(crate) fn shape(ctx: &mut Context, node: Node) -> Result<String> {
    let source = geometry(node);
    if !source.has_tag_name("rect")
        && let Some(shadow) = elements(node).find(|n| n.has_tag_name("box-shadow"))
    {
        return Err(ctx.error(shadow, "box-shadow requires rectangle geometry"));
    }
    // Glyph outlines and boolean results have no authored traversal order.
    if matches!(crate::tag(source), "text" | "boolean")
        && let Some(brush) = elements(node)
            .filter(|n| n.has_tag_name("stroke"))
            .find_map(|stroke| elements(stroke).find(|n| n.has_tag_name("brush")))
    {
        return Err(ctx.error(brush, "a brush requires a directed contour"));
    }
    if source.has_tag_name("text") {
        if let Some(stroke) = elements(node).find(|e| e.has_tag_name("stroke")) {
            return Err(ctx.error(stroke, "preview does not stroke text outlines"));
        }
        return crate::text::render(ctx, source);
    }
    let geometry = contour(ctx, source)?;
    let rule = fill_rule(ctx, source)?;
    let mut body = String::new();
    let mut defs = String::new();
    let mut inset_shadows = String::new();
    for shadow in elements(node).filter(|n| n.has_tag_name("box-shadow")) {
        let inset = match value(ctx, shadow, "inset", "false")?.as_str() {
            "true" => true,
            "false" => false,
            _ => return Err(ctx.error(shadow, "inset must be true or false")),
        };
        let output = if inset { &mut inset_shadows } else { &mut body };
        box_shadow::draw(ctx, shadow, &geometry, inset, &mut defs, output)?;
    }
    if let Some(fill) = elements(node).find(|e| e.has_tag_name("fill")) {
        body.push_str(&draw_fill(ctx, fill, &geometry, &rule, &mut defs)?);
    }
    body.push_str(&inset_shadows);
    for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
        if source.has_tag_name("boolean") {
            return Err(ctx.error(stroke, "preview cannot stroke a derived boolean boundary"));
        }
        let width = nonnegative(ctx, stroke, "stroke-width")?;
        let align = value(ctx, stroke, "stroke-align", "center")?;
        let cap = value(ctx, stroke, "stroke-linecap", "butt")?;
        let join = value(ctx, stroke, "stroke-linejoin", "miter")?;
        let limit = ctx.scalar(stroke, "stroke-miterlimit", 4.0)?;
        // SVG needs a limit of at least one. A target extrapolated below one
        // gives the same bevel at every corner as a limit of exactly one.
        let limit =
            if limit < 1.0 && crate::sample::first_target(stroke, "stroke-miterlimit").is_some() {
                1.0
            } else {
                limit
            };
        if !matches!(align.as_str(), "center" | "inside" | "outside")
            || !matches!(cap.as_str(), "butt" | "round" | "square")
            || !matches!(join.as_str(), "miter" | "round" | "bevel")
            || limit < 1.0
        {
            return Err(ctx.error(
                stroke,
                "invalid stroke alignment, cap, join, or miter limit",
            ));
        }
        if align != "center"
            && source.has_tag_name("path")
            && geometry
                .trim_curve
                .as_ref()
                .is_some_and(trim::has_multiple_subpaths)
        {
            return Err(ctx.error(
                stroke,
                "preview requires center alignment for paths with several subpaths",
            ));
        }
        // A width profile is Level 2, which N4 draws.
        let profiled = ["stroke-profile-widths", "stroke-profile-positions"]
            .iter()
            .any(|name| {
                stroke.has_unqualified_attribute(name)
                    || stroke.children().any(|n| {
                        n.has_tag_name("animate")
                            && n.unqualified_attribute("attributeName") == Some(*name)
                    })
            });
        if profiled {
            return Err(ctx.error(stroke, "preview does not draw a width profile"));
        }
        let trim = elements(stroke).find(|n| n.has_tag_name("trim"));
        if let Some(brush) = elements(stroke).find(|n| n.has_tag_name("brush")) {
            // Artwork replaces the band, its caps and its joins.
            if align != "center" {
                return Err(ctx.error(stroke, "a brushed stroke is centered on its contour"));
            }
            let pieces = brush::pieces(ctx, stroke, &geometry, trim)?;
            let attrs = paint(ctx, stroke, &mut defs, "fill")?;
            let outline = brush::coverage(ctx, brush, &pieces, width)?;
            if !outline.is_empty() {
                write!(
                    body,
                    "<path d=\"{outline}\" fill-rule=\"nonzero\" {attrs}/>"
                )
                .unwrap();
            }
            continue;
        }
        let path = match trim {
            Some(n) => trim_path(ctx, &geometry, n)?,
            None => geometry.path.clone(),
        };
        let attrs = paint(ctx, stroke, &mut defs, "stroke")?;
        // A partial, aligned stroke is still clipped against the FULL filled region.
        let (extra, width) = if geometry.closed && align != "center" {
            if align == "outside" {
                return Err(ctx.error(stroke, "preview requires center alignment here"));
            }
            let id = ctx.id();
            write!(
                defs,
                "<clipPath id=\"{id}\"><path clip-rule=\"{rule}\" d=\"{}\"/></clipPath>",
                geometry.path
            )
            .unwrap();
            (format!(" clip-path=\"url(#{id})\""), width * 2.0)
        } else {
            (String::new(), width)
        };
        if !path.is_empty() {
            write!(body,"<path d=\"{path}\" fill=\"none\" {attrs} stroke-width=\"{width}\" stroke-linecap=\"{cap}\" stroke-linejoin=\"{join}\" stroke-miterlimit=\"{limit}\"{extra}/>").unwrap();
        }
    }
    if !defs.is_empty() {
        body = format!("<defs>{defs}</defs>{body}");
    }
    Ok(body)
}

// Painted coverage can vary outside the original contour. Size the SVG
// mask from the complete rendered source in the owner's coordinates.
// A painted source is a drawable subtree. Let the scene walker schedule it
// with the enclosing host and clock, then finish its SVG mask below.
pub(crate) enum Mask<'a, 'i> {
    Ready(String),
    Paint {
        source: Node<'a, 'i>,
        kind: String,
        // A mesh source paints its triangles' coverage (true) or its paint (false).
        coverage: Option<bool>,
    },
}

pub(crate) fn painted_mask(
    ctx: &mut Context,
    kind: &str,
    source: Node,
    content: Option<&str>,
    picture: &str,
) -> Result<String> {
    use crate::render::filters::{region_attributes, source_bounds};

    let Some(bounds) = source_bounds(picture).map_err(|message| ctx.error(source, &message))?
    else {
        return Ok(String::new());
    };
    if !bounds.is_finite() || !bounds.width().is_finite() || !bounds.height().is_finite() {
        return Err(ctx.error(source, "mask region exceeds preview precision"));
    }
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return Ok(String::new());
    }
    let area = region_attributes(bounds);
    let Some(content) = content else {
        return Ok(format!(r#"<rect {area} fill="white"/>"#));
    };
    let id = ctx.id();
    Ok(format!(
        r#"<defs><mask id="{id}" maskUnits="userSpaceOnUse" maskContentUnits="userSpaceOnUse" {area} mask-type="{kind}" color-interpolation="sRGB">{picture}</mask></defs><g mask="url(#{id})">{content}</g>"#,
    ))
}

pub(crate) fn mask<'a, 'i>(
    ctx: &mut Context,
    node: Node<'a, 'i>,
    content: Option<&str>,
    host: &attachment::Host,
) -> Result<Mask<'a, 'i>> {
    let kind = value(ctx, node, "type", "")?;
    if let Some(mesh) = elements(node).find(|e| e.has_tag_name("mesh")) {
        // A mesh source: its paint's alpha or luminance, or for geometry its triangles' coverage.
        let svg_kind = if kind == "luminance" {
            "luminance"
        } else {
            "alpha"
        };
        return Ok(Mask::Paint {
            source: mesh,
            kind: svg_kind.into(),
            coverage: Some(kind == "geometry"),
        });
    }
    let source = elements(node)
        .find(|e| e.has_tag_name("shape"))
        .ok_or_else(|| ctx.error(node, "mask requires a source shape"))?;
    if matches!(kind.as_str(), "alpha" | "luminance")
        && elements(source).any(|e| {
            matches!(
                e.tag_name().name(),
                "filter" | "box-shadow" | "shape" | "group" | "sequence" | "text"
            )
        })
    {
        return Ok(Mask::Paint {
            source,
            kind,
            coverage: None,
        });
    }
    let source_geometry = geometry(source);
    let geometry = if kind == "geometry" && source_geometry.has_tag_name("text") {
        boolean::text_contour(ctx, source_geometry)?
    } else {
        contour(ctx, source_geometry)?
    };
    let coverage = match kind.as_str() {
        "geometry" => {
            if !geometry.closed && !geometry.path.trim().is_empty() {
                return Err(ctx.error(source, "a geometry mask requires a closed contour"));
            }
            1.0
        }
        "alpha" | "luminance" => {
            // A uniformly painted source has constant coverage inside its contour.
            // Clipping the assembled content once and multiplying opacity needs no
            // arbitrary SVG mask region or dependence on the target's object bounds.
            if let Some(n) =
                elements(source).find(|e| matches!(e.tag_name().name(), "stroke" | "mask"))
            {
                return Err(ctx.error(
                    n,
                    "preview supports only fill on an alpha/luminance mask source",
                ));
            }
            let color = match elements(source).find(|e| e.has_tag_name("fill")) {
                Some(fill) if fill.descendants().any(|n| n.has_tag_name("image")) => {
                    return Ok(Mask::Paint {
                        source,
                        kind,
                        coverage: None,
                    });
                }
                Some(fill) => solid_stack(ctx, fill)?,
                None => [0.0; 4],
            };
            let alpha = color[3] * ctx.scalar(source, "opacity", 1.0)?;
            if kind == "alpha" {
                alpha
            } else {
                alpha * (0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2])
            }
        }
        _ => return Err(ctx.error(node, "unknown mask type")),
    };
    let (transform, inspect) = ctx.placed_transform(source, host)?;
    let Some(content) = content else {
        return Ok(Mask::Ready(format!(
            r#"<path transform="{transform}" d="{}" fill="white" opacity="{coverage}"/>"#,
            geometry.path
        )));
    };
    let id = ctx.id();
    Ok(Mask::Ready(format!(
        "<defs><clipPath id=\"{id}\" clipPathUnits=\"userSpaceOnUse\"><path{inspect} transform=\"{transform}\" clip-rule=\"{}\" d=\"{}\"/></clipPath></defs><g clip-path=\"url(#{id})\" opacity=\"{coverage}\">{content}</g>",
        fill_rule(ctx, source_geometry)?,
        geometry.path
    )))
}
