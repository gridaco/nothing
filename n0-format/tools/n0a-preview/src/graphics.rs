//! Lower one sampled local geometry and its drawing operations to standalone SVG.
use crate::Context;
use base64::{Engine, engine::general_purpose::STANDARD};
use kurbo::BezPath;
use roxmltree::Node;
use std::fmt::Write;

mod trim;

type Result<T> = std::result::Result<T, String>;
type Point = (f64, f64);

fn elements<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children()
        .filter(|child| child.is_element() && child.tag_name().name() != "animate")
}

fn geometry<'a, 'i>(shape: Node<'a, 'i>) -> Node<'a, 'i> {
    // Document validation checks the cardinality before lowering.
    elements(shape)
        .find(|n| !matches!(n.tag_name().name(), "fill" | "stroke" | "mask"))
        .unwrap()
}

fn nonnegative(ctx: &Context, node: Node, name: &str) -> Result<f64> {
    let value = ctx.required(node, name)?;
    if value < 0.0 {
        Err(ctx.error(node, &format!("{name} must be nonnegative")))
    } else {
        Ok(value)
    }
}

fn value(ctx: &Context, node: Node, name: &str, default: &str) -> Result<String> {
    ctx.string(node, name, node.attribute(name).unwrap_or(default))
}

fn unit(ctx: &Context, node: Node, name: &str) -> Result<f64> {
    let value = ctx.required(node, name)?;
    if (0.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(ctx.error(node, &format!("{name} must be between zero and one")))
    }
}

fn color_css(c: [f64; 4]) -> String {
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
    for (index, paint) in elements(owner)
        .filter(|n| n.has_tag_name("paint"))
        .enumerate()
    {
        let source = elements(paint)
            .next()
            .ok_or_else(|| ctx.error(paint, "paint needs a value"))?;
        if !source.has_tag_name("solid") {
            return Err(ctx.error(source, "this paint stack requires solid paints"));
        }
        let src = ctx.color(source, "color")?;
        let mode = value(ctx, paint, "blend-mode", "normal")?;
        if index == 0 && mode != "normal" {
            return Err(ctx.error(
                paint,
                "preview only supports normal blending onto the preceding drawing operation",
            ));
        }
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

pub(crate) fn fill(ctx: &mut Context, node: Node) -> Result<String> {
    let color = solid_stack(ctx, node)?;
    Ok(format!(
        "fill=\"{}\" fill-opacity=\"{}\"",
        color_css(color),
        color[3]
    ))
}

fn paint(ctx: &mut Context, owner: Node, defs: &mut String, channel: &str) -> Result<String> {
    let paints: Vec<_> = elements(owner)
        .filter(|n| n.has_tag_name("paint"))
        .collect();
    if let [entry] = paints.as_slice() {
        let source = elements(*entry)
            .next()
            .ok_or_else(|| ctx.error(*entry, "paint needs a value"))?;
        if source.has_tag_name("gradient") {
            if value(ctx, *entry, "blend-mode", "normal")? != "normal" {
                return Err(ctx.error(*entry, "preview requires normal blending for a gradient"));
            }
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
            return Ok(format!("{channel}=\"url(#{id})\""));
        }
    }
    let c = solid_stack(ctx, owner)?;
    Ok(format!(
        "{channel}=\"{}\" {channel}-opacity=\"{}\"",
        color_css(c),
        c[3]
    ))
}

// Simple region containment lets us emit exact compound paths for nested cutouts.
// A crossing boundary needs a path-intersection backend and is diagnosed.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Boundary {
    Rect(f64, f64, f64, f64),
    Oval(f64, f64, f64, f64),
}
impl Boundary {
    fn bbox(self) -> (f64, f64, f64, f64) {
        match self {
            Self::Rect(x, y, w, h) => (x, y, x + w, y + h),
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
            Self::Oval(cx, cy, rx, ry) if rx > 0.0 && ry > 0.0 => [(l, t), (l, b), (r, t), (r, b)]
                .iter()
                .all(|&(x, y)| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0),
            _ => false,
        }
    }
    fn disjoint(self, other: Self) -> bool {
        let (l, t, r, b) = self.bbox();
        let (l2, t2, r2, b2) = other.bbox();
        r <= l2 || r2 <= l || b <= t2 || b2 <= t
    }
}

struct Contour {
    path: String,
    closed: bool,
    trim_curve: Option<BezPath>,
    boundary: Option<Boundary>,
    evenodd: bool,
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
            evenodd: false,
        }
    }
    fn simple(boundary: Boundary) -> Self {
        let mut result = match boundary {
            Boundary::Rect(x, y, w, h) => {
                Self::polygon(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)
            }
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
                evenodd: false,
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

fn parsed_path(ctx: &Context, node: Node) -> Result<Contour> {
    use svgtypes::{PathParser, PathSegment::*};
    let data = value(ctx, node, "d", "")?;
    // The review profile requires a letter for each command; SVG also accepts implicit repeats.
    let explicit = data
        .bytes()
        .filter(|ch| matches!(ch, b'M' | b'L' | b'C' | b'Q' | b'Z'))
        .count();
    let mut count = 0;
    let mut closed = false;
    let mut moves = 0;
    let mut curve = BezPath::new();
    for segment in PathParser::from(data.as_str()) {
        let s = segment.map_err(|_| ctx.error(node, "invalid path data"))?;
        match s {
            MoveTo { abs: true, x, y } => curve.move_to((x, y)),
            LineTo { abs: true, x, y } => curve.line_to((x, y)),
            Quadratic {
                abs: true,
                x1,
                y1,
                x,
                y,
            } => curve.quad_to((x1, y1), (x, y)),
            CurveTo {
                abs: true,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => curve.curve_to((x1, y1), (x2, y2), (x, y)),
            ClosePath { abs: true } => curve.close_path(),
            _ => {
                return Err(ctx.error(
                    node,
                    "preview admits explicit absolute M L Q C Z path commands",
                ));
            }
        }
        count += 1;
        moves += usize::from(matches!(s, MoveTo { .. }));
        closed = matches!(s, ClosePath { .. });
    }
    if explicit != count || moves == 0 {
        return Err(ctx.error(node, "expected explicit path commands starting with M"));
    }
    Ok(Contour {
        path: data,
        closed: closed && moves == 1,
        trim_curve: Some(curve),
        boundary: None,
        evenodd: false,
    })
}

fn contour(ctx: &mut Context, node: Node) -> Result<Contour> {
    let n = |name| ctx.required(node, name);
    let nn = |name| nonnegative(ctx, node, name);
    match node.tag_name().name() {
        "rect" => Ok(Contour::simple(Boundary::Rect(
            n("x")?,
            n("y")?,
            nn("width")?,
            nn("height")?,
        ))),
        "circle" => {
            let r = nn("r")?;
            Ok(Contour::simple(Boundary::Oval(n("cx")?, n("cy")?, r, r)))
        }
        "ellipse" => Ok(Contour::simple(Boundary::Oval(
            n("cx")?,
            n("cy")?,
            nn("rx")?,
            nn("ry")?,
        ))),
        "line" => Ok(Contour::polygon(
            vec![(n("x1")?, n("y1")?), (n("x2")?, n("y2")?)],
            false,
        )),
        "polygon" | "polyline" => {
            let data = value(ctx, node, "points", "")?;
            let mut points = Vec::new();
            for word in data.split_whitespace() {
                let (x, y) = word
                    .split_once(',')
                    .ok_or_else(|| ctx.error(node, "expected x,y point pairs"))?;
                let number = |v: &str| {
                    v.parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| ctx.error(node, "invalid point coordinate"))
                };
                points.push((number(x)?, number(y)?));
            }
            if points.is_empty() {
                return Err(ctx.error(node, "expected point pairs"));
            }
            Ok(Contour::polygon(points, node.has_tag_name("polygon")))
        }
        "path" => parsed_path(ctx, node),
        "boolean" => boolean(ctx, node),
        _ => Err(ctx.error(
            node,
            "preview requires a supported geometric contour in this role",
        )),
    }
}

fn boolean(ctx: &mut Context, node: Node) -> Result<Contour> {
    let operation = value(ctx, node, "type", "")?;
    let mut regions: Vec<Boundary> = Vec::new();
    let mut empty = false;
    for (index, operand) in elements(node).enumerate() {
        let geo = contour(ctx, geometry(operand))?;
        let primitive = geo.boundary.ok_or_else(|| {
            ctx.error(
                operand,
                "boolean preview requires rectangle, circle or ellipse operands",
            )
        })?;
        // Allow axis-aligned transformation on operands while keeping exact primitive bounds.
        let v = |name, base| ctx.scalar(operand, name, base);
        if v("rotate", 0.0)? % 360.0 != 0.0 {
            return Err(ctx.error(operand, "boolean preview requires axis-aligned operands"));
        }
        let (sx, sy) = (v("scale-x", 1.0)?, v("scale-y", 1.0)?);
        let (px, py) = (v("pivot-x", 0.0)?, v("pivot-y", 0.0)?);
        let dx = v("translate-x", 0.0)? + px * (1.0 - sx);
        let dy = v("translate-y", 0.0)? + py * (1.0 - sy);
        let (l, t, r, b) = primitive.bbox();
        let (a, b1, c, d) = (sx * l + dx, sy * t + dy, sx * r + dx, sy * b + dy);
        let transformed = match primitive {
            Boundary::Rect(..) => {
                Boundary::Rect(a.min(c), b1.min(d), (a - c).abs(), (b1 - d).abs())
            }
            Boundary::Oval(..) => Boundary::Oval(
                (a + c) / 2.0,
                (b1 + d) / 2.0,
                (a - c).abs() / 2.0,
                (b1 - d).abs() / 2.0,
            ),
        };
        let degenerate = a == c || b1 == d;
        match operation.as_str() {
            "subtraction" => {
                if index == 0 {
                    empty = degenerate;
                    regions.push(transformed);
                } else if !empty && !degenerate {
                    let base = regions[0];
                    if transformed.contains(base) {
                        empty = true;
                    } else if !base.disjoint(transformed) {
                        if !base.contains(transformed) {
                            return Err(ctx.error(
                                operand,
                                "preview cannot resolve crossing boolean contours",
                            ));
                        }
                        if regions[1..].iter().any(|c| c.contains(transformed)) {
                            continue;
                        }
                        if regions[1..]
                            .iter()
                            .any(|hole| !hole.disjoint(transformed) && !transformed.contains(*hole))
                        {
                            return Err(ctx.error(
                                operand,
                                "preview cannot resolve overlapping cut boundaries",
                            ));
                        }
                        regions.retain(|r| *r == base || !transformed.contains(*r));
                        regions.push(transformed);
                    }
                }
            }
            _ => return Err(ctx.error(node, "preview currently supports boolean subtraction")),
        }
    }
    if regions.is_empty() {
        return Err(ctx.error(node, "boolean requires operands"));
    }
    let path = if empty {
        String::new()
    } else {
        regions
            .into_iter()
            .map(|r| Contour::simple(r).path)
            .collect::<Vec<_>>()
            .join(" ")
    };
    Ok(Contour {
        path,
        closed: true,
        trim_curve: None,
        boundary: None,
        evenodd: true,
    })
}

fn trim_path(ctx: &Context, contour: &Contour, node: Node) -> Result<String> {
    let start = ctx.trim_endpoint(node, "start", contour.closed)?;
    let end = ctx.trim_endpoint(node, "end", contour.closed)?;
    let curve = contour.trim_curve.as_ref().ok_or_else(|| {
        ctx.error(
            node,
            "preview trims lines, polylines, polygons, rectangles and single-subpath M/L/Q/C/Z paths",
        )
    })?;
    trim::extract(curve, start, end)
        .map(|selected| selected.to_svg())
        .map_err(|message| ctx.error(node, message))
}

fn draw_fill(
    ctx: &mut Context,
    fill: Node,
    geometry: &Contour,
    defs: &mut String,
) -> Result<String> {
    if let Some(image) = fill.descendants().find(|n| n.has_tag_name("image")) {
        let Some(Boundary::Rect(x, y, width, height)) = geometry.boundary else {
            return Err(ctx.error(image, "image fill preview requires rectangle geometry"));
        };
        let entry = image.parent_element().unwrap();
        if elements(fill).count() != 1 || value(ctx, entry, "blend-mode", "normal")? != "normal" {
            return Err(ctx.error(
                image,
                "image fill preview requires one normally blended paint",
            ));
        }
        if value(ctx, image, "preserveAspectRatio", "xMidYMid slice")? != "xMidYMid slice" {
            return Err(ctx.error(image, "image fill preview requires xMidYMid slice"));
        }
        let bytes = ctx.read_png(image)?;
        let invalid = |e| {
            ctx.error(
                image,
                &format!("invalid PNG {:?}: {e}", image.attribute("href").unwrap()),
            )
        };
        let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        decoder.ignore_checksums(false);
        let mut reader = decoder.read_info().map_err(invalid)?;
        if reader.info().animation_control.is_some() {
            return Err(ctx.error(image, "image fill preview requires a still PNG"));
        }
        // A truncated IDAT stream can have a perfectly valid header. Verify the
        // pixels one scanline at a time before exporting the original PNG bytes.
        while reader.next_row().map_err(invalid)?.is_some() {}
        reader.finish().map_err(invalid)?;
        let data = STANDARD.encode(bytes);
        return Ok(format!(
            r#"<image x="{x}" y="{y}" width="{width}" height="{height}" preserveAspectRatio="xMidYMid slice" overflow="hidden" xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="data:image/png;base64,{data}"/>"#
        ));
    }
    let attrs = paint(ctx, fill, defs, "fill")?;
    let rule = if geometry.evenodd {
        "evenodd"
    } else {
        "nonzero"
    };
    Ok(format!(
        r#"<path d="{}" fill-rule="{rule}" {attrs}/>"#,
        geometry.path
    ))
}

pub(crate) fn shape(ctx: &mut Context, node: Node) -> Result<String> {
    let source = geometry(node);
    if source.has_tag_name("text") {
        if let Some(stroke) = elements(node).find(|e| e.has_tag_name("stroke")) {
            return Err(ctx.error(stroke, "preview does not stroke text outlines"));
        }
        return crate::text::render(ctx, source);
    }
    let geometry = contour(ctx, source)?;
    let mut body = String::new();
    let mut defs = String::new();
    if let Some(fill) = elements(node).find(|e| e.has_tag_name("fill")) {
        body.push_str(&draw_fill(ctx, fill, &geometry, &mut defs)?);
    }
    for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
        if source.has_tag_name("boolean") {
            return Err(ctx.error(stroke, "preview cannot stroke a derived boolean boundary"));
        }
        let width = nonnegative(ctx, stroke, "stroke-width")?;
        let align = value(ctx, stroke, "stroke-align", "center")?;
        let cap = value(ctx, stroke, "stroke-linecap", "butt")?;
        let join = value(ctx, stroke, "stroke-linejoin", "miter")?;
        let limit = ctx.scalar(stroke, "stroke-miterlimit", 4.0)?;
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
            && geometry.path.matches('M').count() > 1
        {
            return Err(ctx.error(
                stroke,
                "preview requires center alignment for paths with several subpaths",
            ));
        }
        let trim = elements(stroke).find(|n| n.has_tag_name("trim"));
        let path = match trim {
            Some(n) => trim_path(ctx, &geometry, n)?,
            None => geometry.path.clone(),
        };
        let attrs = paint(ctx, stroke, &mut defs, "stroke")?;
        // A partial, aligned stroke is still clipped against the FULL filled region.
        let (extra, width) = if geometry.closed && align != "center" {
            if align == "outside" || geometry.evenodd {
                return Err(ctx.error(stroke, "preview requires center alignment here"));
            }
            let id = ctx.id();
            write!(
                defs,
                "<clipPath id=\"{id}\"><path d=\"{}\"/></clipPath>",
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

pub(crate) fn mask(ctx: &mut Context, node: Node, content: &str) -> Result<String> {
    let kind = value(ctx, node, "type", "")?;
    let source = elements(node)
        .find(|e| e.has_tag_name("shape"))
        .ok_or_else(|| ctx.error(node, "mask requires a source shape"))?;
    let geometry = contour(ctx, geometry(source))?;
    let coverage = match kind.as_str() {
        "geometry" => {
            if !geometry.closed {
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
    let transform = ctx.transform(source)?;
    let rule = if geometry.evenodd {
        "evenodd"
    } else {
        "nonzero"
    };
    let id = ctx.id();
    Ok(format!(
        "<defs><clipPath id=\"{id}\" clipPathUnits=\"userSpaceOnUse\"><path transform=\"{transform}\" clip-rule=\"{rule}\" d=\"{}\"/></clipPath></defs><g clip-path=\"url(#{id})\" opacity=\"{coverage}\">{content}</g>",
        geometry.path
    ))
}
