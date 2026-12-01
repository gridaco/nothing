//! Resolve operand contours and combine their filled regions in local space.
use super::{Contour, Result, elements, geometry, path, value};
use crate::{Context, text};
use kurbo::{Affine, BezPath, Shape};
use linesweeper::{BinaryOp, FillRule, binary_op};
use roxmltree::Node;

pub(super) fn contour(ctx: &mut Context, node: Node) -> Result<Contour> {
    region(ctx, node).map(region_contour)
}

pub(super) fn region(ctx: &mut Context, node: Node) -> Result<BezPath> {
    let op = match value(ctx, node, "type", "")?.as_str() {
        "union" => BinaryOp::Union,
        "intersection" => BinaryOp::Intersection,
        "subtraction" => BinaryOp::Difference,
        "exclusion" => BinaryOp::Xor,
        _ => return Err(ctx.error(node, "unknown boolean operation")),
    };

    let mut operands = elements(node).filter(|operand| operand.has_tag_name("shape"));
    let first = operands
        .next()
        .ok_or_else(|| ctx.error(node, "boolean requires operands"))?;
    let mut result = operand_region(ctx, first)?;
    for operand in operands {
        let region = operand_region(ctx, operand)?;
        result = combine(&result, &region, op).map_err(|error| ctx.error(operand, &error))?;
    }
    Ok(result)
}

pub(super) fn text_contour(ctx: &mut Context, node: Node) -> Result<Contour> {
    glyph_region(ctx, node).map(region_contour)
}

fn region_contour(region: BezPath) -> Contour {
    Contour {
        path: region.to_svg(),
        closed: true,
        trim_curve: None,
        boundary: None,
    }
}

fn operand_region(ctx: &mut Context, operand: Node) -> Result<BezPath> {
    if crate::render::attachments::takes_locator(operand) {
        ctx.report(operand, "an operand of a boolean takes no locator")?;
    }
    if elements(operand).any(|child| matches!(crate::tag(child), "shape" | "group" | "sequence")) {
        ctx.report(operand, "drawables inside an operand are not drawn")?;
    }
    let source = geometry(operand);
    let region = match source.tag_name().name() {
        "text" => glyph_region(ctx, source)?,
        "boolean" => region(ctx, source)?,
        _ => {
            let contour = super::contour(ctx, source)?;
            if contour.path.trim().is_empty() {
                BezPath::new()
            } else {
                if source.has_tag_name("path")
                    && contour
                        .trim_curve
                        .as_ref()
                        .is_some_and(super::trim::has_multiple_subpaths)
                {
                    return Err(
                        ctx.error(source, "boolean requires a single-subpath operand contour")
                    );
                }
                if !contour.closed {
                    return Err(ctx.error(source, "boolean requires a closed operand contour"));
                }
                match contour.trim_curve {
                    Some(curve) => curve,
                    None => {
                        path::curve(&contour.path).map_err(|error| ctx.error(source, &error))?
                    }
                }
            }
        }
    };

    let transform = ctx
        .transform(operand)?
        .parse::<svgtypes::Transform>()
        .map_err(|error| ctx.error(operand, &error.to_string()))?;
    let transform = Affine::new([
        transform.a,
        transform.b,
        transform.c,
        transform.d,
        transform.e,
        transform.f,
    ]);
    let region = transform * region;
    if !transform.is_finite() || !valid_bounds(&region) {
        return Err(ctx.error(
            operand,
            "boolean operand exceeds the finite coordinate range",
        ));
    }
    if transform.determinant() == 0.0 {
        return Ok(BezPath::new());
    }
    if matches!(source.tag_name().name(), "path" | "polygon") && !region.is_empty() {
        // These operands have no authored winding rule yet. If the two
        // common rules disagree anywhere, their filled region is ambiguous.
        let bounds = region.bounding_box();
        let extent = [bounds.x0, bounds.x1, bounds.y0, bounds.y1]
            .into_iter()
            .map(f64::abs)
            .fold(0.0, f64::max);
        let tolerance = (extent * (64.0 * f64::EPSILON)).max(1e-6);
        let topology = linesweeper::topology::Topology::from_path(&region, tolerance)
            .map_err(|_| ctx.error(source, "boolean requires a closed operand contour"))?;
        let ambiguous = topology.contours(|winding| winding != 0 && winding % 2 == 0);
        if ambiguous.contours().next().is_some() {
            return Err(ctx.error(source, "boolean operand needs an explicit winding rule"));
        }
    }
    Ok(region)
}

fn glyph_region(ctx: &mut Context, node: Node) -> Result<BezPath> {
    let mut glyphs = text::glyph_geometry(ctx, node)?;
    if glyphs.iter().any(|glyph| !valid_bounds(glyph)) {
        return Err(ctx.error(node, "glyph outline exceeds the finite coordinate range"));
    }
    // A glyph's counters follow its own winding. Union separately outlined
    // glyphs so oppositely wound overlapping glyphs cannot cancel one another.
    // Merge in pairs instead of resweeping the entire line for each glyph.
    while glyphs.len() > 1 {
        let mut next = Vec::with_capacity(glyphs.len().div_ceil(2));
        let mut pairs = glyphs.into_iter();
        while let Some(first) = pairs.next() {
            let merged = match pairs.next() {
                Some(second) => combine(&first, &second, BinaryOp::Union)
                    .map_err(|error| ctx.error(node, &error))?,
                None => first,
            };
            next.push(merged);
        }
        glyphs = next;
    }
    Ok(glyphs.pop().unwrap_or_default())
}

fn valid_bounds(path: &BezPath) -> bool {
    path.is_finite() && finite_rect(path.bounding_box())
}

fn finite_rect(bounds: kurbo::Rect) -> bool {
    bounds.is_finite() && bounds.width().is_finite() && bounds.height().is_finite()
}

fn combine(a: &BezPath, b: &BezPath, op: BinaryOp) -> Result<BezPath> {
    match (a.is_empty(), b.is_empty(), op) {
        (true, _, BinaryOp::Difference | BinaryOp::Intersection)
        | (_, true, BinaryOp::Intersection) => return Ok(BezPath::new()),
        (true, _, _) => return Ok(b.clone()),
        (_, true, _) => return Ok(a.clone()),
        _ => {}
    }

    let a_bounds = a.bounding_box();
    let b_bounds = b.bounding_box();
    if !finite_rect(a_bounds.union(b_bounds)) {
        return Err("combined boolean bounds exceed the finite coordinate range".into());
    }
    if a_bounds.x1 < b_bounds.x0
        || b_bounds.x1 < a_bounds.x0
        || a_bounds.y1 < b_bounds.y0
        || b_bounds.y1 < a_bounds.y0
    {
        return Ok(match op {
            BinaryOp::Union | BinaryOp::Xor => a.iter().chain(b.iter()).collect(),
            BinaryOp::Intersection => BezPath::new(),
            BinaryOp::Difference => a.clone(),
        });
    }
    let contours = binary_op(a, b, FillRule::NonZero, op)
        .map_err(|error| format!("could not resolve boolean boundary: {error}"))?;
    let result = contours
        .contours()
        .flat_map(|contour| contour.path.iter())
        .collect();
    if !valid_bounds(&result) {
        return Err("boolean result exceeds the finite coordinate range".into());
    }
    Ok(result)
}
