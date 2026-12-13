//! Draft: clips by other drawables.
//!
//! A `clip` shows its drawable only where one of the meshes it names has paint. Each source
//! counts where it is at this sample, after its own morphs, skin and warps, wherever it sits in
//! the tree. Its texture's alpha is its coverage; its opacity, blend, order and own clip are not.
//! The preview rasterizes the sources in output pixels, joins their alpha, and writes the result
//! as an alpha mask placed back into the clipped drawable's content space by the inverse of
//! that space's map to pixels.
use super::mesh::{self, MARGIN, Raster};
use crate::Context;
use crate::xml::UnqualifiedAttributes;
use kurbo::Point;
pub(crate) use ncf_motion::painted::clip::check;
use ncf_motion::painted::clip::{names, source};
use roxmltree::Node;

type Result<T> = std::result::Result<T, String>;

/// Check the full clip image, including the margin, before converting to PNG dimensions.
fn padded_extent(size: f64) -> Result<u32> {
    let pixels = size.ceil();
    if !(1.0..=f64::from(u32::MAX) - (2 * MARGIN) as f64).contains(&pixels) {
        return Err("clip viewport exceeds preview precision".into());
    }
    Ok(pixels as u32 + (2 * MARGIN) as u32)
}

/// A source mesh's paint in output pixels, at this sample.
fn raster(ctx: &mut Context, mesh: Node) -> Result<Option<Raster>> {
    let rest: Vec<Point> = mesh::rest_points(mesh.unqualified_attribute("points").unwrap_or(""))
        .map_err(|e| ctx.error(mesh, &e))?
        .into_iter()
        .map(|(x, y)| Point::new(x, y))
        .collect();
    let tris = mesh::triangles(
        mesh.unqualified_attribute("triangles").unwrap_or(""),
        rest.len(),
    )
    .map_err(|e| ctx.error(mesh, &e))?;
    let texture = mesh::texture(ctx, mesh)?;
    let flat = mesh::flat_points(ctx, mesh)?;
    let device = mesh::device(ctx, mesh)?;
    let points: Vec<Point> = flat.iter().map(|p| device * *p).collect();
    mesh::rasterize(&texture, &rest, &points, &tris, ctx.viewport_size(), false)
        .map_err(|e| ctx.error(mesh, &e))
}

/// Join coverages as paint over paint: a + b - ab.
fn join(into: &mut [f32], width: usize, height: usize, raster: &Raster) {
    for row in 0..raster.height as usize {
        let y = raster.origin.1 + row as i64 + MARGIN;
        if !(0..height as i64).contains(&y) {
            continue;
        }
        for col in 0..raster.width as usize {
            let x = raster.origin.0 + col as i64 + MARGIN;
            if !(0..width as i64).contains(&x) {
                continue;
            }
            let a = f32::from(raster.rgba[(row * raster.width as usize + col) * 4 + 3]) / 255.0;
            let slot = &mut into[y as usize * width + x as usize];
            *slot += a - *slot * a;
        }
    }
}

/// Wrap a drawable's content in its clip, if it has one.
pub(crate) fn apply(ctx: &mut Context, node: Node, content: String) -> Result<String> {
    let Some(clip) = node.children().find(|n| n.has_tag_name("clip")) else {
        return Ok(content);
    };
    let to_pixels = mesh::device(ctx, node)?;
    if to_pixels.determinant() == 0.0 || !to_pixels.determinant().is_finite() {
        return Ok(String::new());
    }
    let (w, h) = ctx.viewport_size();
    let width = padded_extent(w).map_err(|e| ctx.error(clip, &e))?;
    let height = padded_extent(h).map_err(|e| ctx.error(clip, &e))?;
    let too_large = || ctx.error(clip, "clip viewport exceeds preview precision");
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(too_large)?;
    let bytes = pixels.checked_mul(4).ok_or_else(too_large)?;
    let mut alpha = mesh::buffer(pixels).map_err(|e| ctx.error(clip, &e))?;
    alpha.resize(pixels, 0f32);
    for id in names(clip) {
        let mesh = source(clip, id).map_err(|e| ctx.error(clip, &e))?;
        if let Some(raster) = raster(ctx, mesh)? {
            join(&mut alpha, width as usize, height as usize, &raster);
        }
    }
    let invert = clip.unqualified_attribute("invert") == Some("true");
    let mut rgba = mesh::buffer(bytes).map_err(|e| ctx.error(clip, &e))?;
    for a in alpha {
        let a = if invert { 1.0 - a } else { a };
        rgba.extend([255, 255, 255, (a.clamp(0.0, 1.0) * 255.0).round() as u8]);
    }
    let image = mesh::encode(&Raster {
        origin: (-MARGIN, -MARGIN),
        width,
        height,
        rgba,
    })
    .map_err(|e| ctx.error(clip, &e))?;
    let back = to_pixels.inverse();
    let (right, bottom) = (i64::from(width) - MARGIN, i64::from(height) - MARGIN);
    let corners = [
        (-MARGIN, -MARGIN),
        (right, -MARGIN),
        (-MARGIN, bottom),
        (right, bottom),
    ]
    .map(|(x, y)| back * Point::new(x as f64, y as f64));
    let x0 = corners.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    let y0 = corners.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let x1 = corners.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    let y1 = corners.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    let [a, b, c, d, e, f] = back.as_coeffs();
    let id = ctx.id();
    Ok(format!(
        r#"<defs><mask id="{id}" maskUnits="userSpaceOnUse" maskContentUnits="userSpaceOnUse" x="{x0}" y="{y0}" width="{}" height="{}" mask-type="alpha"><image x="{}" y="{}" width="{width}" height="{height}" transform="matrix({a} {b} {c} {d} {e} {f})" href="data:image/png;base64,{image}"/></mask></defs><g mask="url(#{id})">{content}</g>"#,
        x1 - x0,
        y1 - y0,
        -MARGIN,
        -MARGIN,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_margin_must_fit_the_png_extent() {
        assert!(padded_extent(f64::MAX).is_err());
        assert!(padded_extent(f64::from(u32::MAX) - (2 * MARGIN) as f64 + 0.5).is_err());
    }

    #[test]
    fn coverages_join_as_paint_over_paint() {
        let mut into = vec![0.0f32; 4];
        let half = Raster {
            origin: (-MARGIN, -MARGIN),
            width: 2,
            height: 1,
            rgba: vec![0, 0, 0, 255, 0, 0, 0, 128],
        };
        join(&mut into, 2, 2, &half);
        join(&mut into, 2, 2, &half);
        assert_eq!(into[0], 1.0);
        let once = 128.0 / 255.0;
        assert!((into[1] - (2.0 * once - once * once)).abs() < 1e-6);
        assert_eq!(&into[2..], [0.0, 0.0]);
    }
}
