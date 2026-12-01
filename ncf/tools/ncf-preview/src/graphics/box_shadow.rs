use super::{Boundary, Contour, Result, RoundedRect, color_css};
use crate::{
    Context,
    render::filters::{blur_bounds, gaussian, region_attributes},
};
use kurbo::Rect;
use roxmltree::Node;
use std::fmt::Write;

pub(super) fn draw(
    ctx: &mut Context,
    node: Node,
    geometry: &Contour,
    inset: bool,
    defs: &mut String,
    body: &mut String,
) -> Result<()> {
    let dx = ctx.scalar(node, "dx", 0.0)?;
    let dy = ctx.scalar(node, "dy", 0.0)?;
    let sigma = ctx.scalar(node, "sigma", 0.0)?;
    let spread = ctx.scalar(node, "spread", 0.0)?;
    let color = ctx.color(node, "color")?;
    if sigma < 0.0 {
        return Err(ctx.error(node, "sigma must be nonnegative"));
    }

    if geometry.path.is_empty() {
        return Ok(());
    }
    let original = geometry.boundary.unwrap();
    let ((x, y, width, height), radii) = match original {
        Boundary::Rect(x, y, width, height) => ((x, y, width, height), [0.0; 4]),
        Boundary::RoundedRect(rect) => (rect.bounds(), rect.radii()),
        Boundary::Oval(..) => unreachable!("box-shadow requires a rectangle"),
    };
    let spread = if inset { -spread } else { spread };
    let width = width + 2.0 * spread;
    let height = height + 2.0 * spread;
    if inset && (width <= 0.0 || height <= 0.0) {
        if color[3] > 0.0 {
            paint_contour(body, &geometry.path, color);
        }
        return Ok(());
    }
    let x = x - spread + dx;
    let y = y - spread + dy;
    if [x, y, width, height].iter().any(|v| !v.is_finite()) {
        return Err(ctx.error(node, "box-shadow geometry exceeds preview precision"));
    }
    if width <= 0.0 || height <= 0.0 || color[3] == 0.0 {
        return Ok(());
    }

    let radii = radii.map(|r| if r > 0.0 { (r + spread).max(0.0) } else { 0.0 });
    let caster = RoundedRect::new(x, y, width, height, radii)
        .map_or(Boundary::Rect(x, y, width, height), Boundary::RoundedRect);
    if inset {
        return draw_inset(ctx, node, geometry, caster, sigma, color, defs, body);
    }
    if sigma == 0.0 && original.contains(caster) {
        return Ok(());
    }

    let bounds = blur_bounds(Rect::new(x, y, x + width, y + height), sigma);
    let (ol, ot, or, ob) = original.bbox();
    if !bounds.is_finite()
        || !bounds.width().is_finite()
        || !bounds.height().is_finite()
        || [ol, ot, or, ob].iter().any(|v| !v.is_finite())
    {
        return Err(ctx.error(node, "box-shadow bounds exceed preview precision"));
    }
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return Ok(());
    }

    let filter = if sigma > 0.0 {
        let id = ctx.id();
        let area = region_attributes(bounds);
        // The caster has one constant RGB value, so only alpha varies under blur.
        let blur = gaussian("SourceGraphic", "shadow", sigma, &area);
        write!(
            defs,
            r#"<filter id="{id}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" {area} color-interpolation-filters="sRGB">{blur}</filter>"#
        )
        .unwrap();
        format!(r#" filter="url(#{id})""#)
    } else {
        String::new()
    };

    // Apply subtraction on a parent so the blur is clipped after filtering.
    let id = ctx.id();
    let (l, t, r, b) = (
        bounds.x0.min(ol) - 1.0,
        bounds.y0.min(ot) - 1.0,
        bounds.x1.max(or) + 1.0,
        bounds.y1.max(ob) + 1.0,
    );
    write!(
        defs,
        r#"<clipPath id="{id}" clipPathUnits="userSpaceOnUse"><path clip-rule="evenodd" d="M{l} {t}H{r}V{b}H{l}Z {}"/></clipPath>"#,
        geometry.path
    )
    .unwrap();
    write!(body, r#"<g clip-path="url(#{id})">"#).unwrap();
    write!(
        body,
        r#"<path d="{}" fill="{}" fill-opacity="{}"{filter}/>"#,
        Contour::simple(caster).path,
        color_css(color),
        color[3]
    )
    .unwrap();
    body.push_str("</g>");
    Ok(())
}

fn paint_contour(body: &mut String, path: &str, color: [f64; 4]) {
    write!(
        body,
        r#"<path d="{path}" fill="{}" fill-opacity="{}"/>"#,
        color_css(color),
        color[3]
    )
    .unwrap();
}

fn draw_inset(
    ctx: &mut Context,
    node: Node,
    geometry: &Contour,
    opening: Boundary,
    sigma: f64,
    color: [f64; 4],
    defs: &mut String,
    body: &mut String,
) -> Result<()> {
    let original = geometry.boundary.unwrap();
    let (l, t, r, b) = original.bbox();
    let bounds = blur_bounds(Rect::new(l, t, r, b).inflate(1.0, 1.0), sigma);
    let (l, t, r, b) = opening.bbox();
    let opening_bounds = Rect::new(l, t, r, b);
    if !bounds.is_finite()
        || !bounds.width().is_finite()
        || !bounds.height().is_finite()
        || !opening_bounds.is_finite()
    {
        return Err(ctx.error(node, "box-shadow bounds exceed preview precision"));
    }
    if sigma == 0.0 && opening.contains(original) {
        return Ok(());
    }
    if opening_bounds.intersect(bounds).is_zero_area() {
        paint_contour(body, &geometry.path, color);
        return Ok(());
    }

    // Blur only the transparent opening's coverage. Subtracting it from
    // constant color gives the blur of its infinite opaque complement.
    let filter = ctx.id();
    let clip = ctx.id();
    let area = region_attributes(bounds);
    write!(
        defs,
        r#"<filter id="{filter}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" {area} color-interpolation-filters="sRGB">"#
    )
    .unwrap();
    let alpha = if sigma > 0.0 {
        defs.push_str(&gaussian("SourceAlpha", "opening", sigma, &area));
        "opening"
    } else {
        "SourceAlpha"
    };
    write!(
        defs,
        r#"<feFlood flood-color="{}" flood-opacity="{}" result="tint" {area}/><feComposite in="tint" in2="{alpha}" operator="out" {area}/></filter><clipPath id="{clip}" clipPathUnits="userSpaceOnUse"><path d="{}"/></clipPath>"#,
        color_css(color),
        color[3],
        geometry.path
    )
    .unwrap();
    write!(
        body,
        r#"<g clip-path="url(#{clip})"><path d="{}" filter="url(#{filter})"/></g>"#,
        Contour::simple(opening).path
    )
    .unwrap();
    Ok(())
}
