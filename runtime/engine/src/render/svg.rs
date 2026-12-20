//! Explicit SVG artwork subset used in the creator studies.
use super::path::{StrokeCap, StrokeJoin, parse_geometry, rasterize, set_stroke};
use crate::{MAX_SURFACE_DIMENSION, graphics::Raster};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use roxmltree::Node;
use skia_safe::{Canvas, Color, Color4f, Paint, Shader, TileMode, gradient};
use std::{collections::HashMap, fs, path::Path};

fn color(value: &str) -> Result<Color> {
    let raw = value
        .strip_prefix('#')
        .context("SVG color must use #RRGGBB")?;
    ensure!(raw.len() == 6, "SVG color must use #RRGGBB");
    let rgb = u32::from_str_radix(raw, 16).context("invalid SVG color")?;
    Ok(Color::from_rgb(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}

// The viewport determines the whole raster, even if paint covers only part of it.
fn with_viewport<T>(
    source: &Path,
    read: impl FnOnce(Node<'_, '_>, [u32; 2]) -> Result<T>,
) -> Result<T> {
    let svg =
        fs::read_to_string(source).with_context(|| format!("read SVG {}", source.display()))?;
    let doc = roxmltree::Document::parse(&svg).context("parse SVG XML")?;
    let root = doc.root_element();
    ensure!(root.tag_name().name() == "svg", "expected an SVG document");
    ensure!(
        root.attributes()
            .all(|a| matches!(a.name(), "width" | "height")),
        "unsupported SVG root attribute"
    );
    let dimension = |key| -> Result<u32> {
        let n = root
            .unqualified_attribute(key)
            .context("SVG needs explicit pixel dimensions")?
            .parse()?;
        ensure!(
            (1..=MAX_SURFACE_DIMENSION).contains(&n),
            "invalid SVG dimension"
        );
        Ok(n)
    };
    read(root, [dimension("width")?, dimension("height")?])
}

pub(super) fn raster_size(source: &Path) -> Result<[u32; 2]> {
    with_viewport(source, |_, size| Ok(size))
}

// The original SVG stays external. Reject unsupported presentation explicitly.
pub(crate) fn paint_svg(source: &Path) -> Result<Raster> {
    with_viewport(source, |root, size| {
        let gradients = gradients(root)?;
        rasterize(size, [0, 0], |canvas| {
            draw_children(canvas, root, &gradients)
        })
    })
}

fn attributes(node: Node<'_, '_>, allowed: &[&str]) -> Result<()> {
    for a in node.attributes() {
        ensure!(
            a.namespace().is_none() && allowed.contains(&a.name()),
            "unsupported SVG {} attribute {}",
            node.tag_name().name(),
            a.name()
        );
    }
    Ok(())
}

fn unit(value: &str) -> Result<f32> {
    let n: f32 = if let Some(pct) = value.strip_suffix('%') {
        pct.parse::<f32>()? / 100.
    } else {
        value.parse()?
    };
    ensure!((0. ..=1.).contains(&n), "expected an SVG fraction in [0,1]");
    Ok(n)
}

fn gradients(root: Node<'_, '_>) -> Result<HashMap<String, Shader>> {
    let mut map = HashMap::new();
    for defs in root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "defs")
    {
        attributes(defs, &[])?;
        for node in defs.children().filter(|n| n.is_element()) {
            ensure!(
                node.tag_name().name() == "linearGradient",
                "unsupported SVG definition {}",
                node.tag_name().name()
            );
            attributes(node, &["id", "gradientUnits", "x1", "y1", "x2", "y2"])?;
            ensure!(
                node.unqualified_attribute("gradientUnits") == Some("userSpaceOnUse"),
                "gradient requires explicit userSpaceOnUse coordinates"
            );
            let point = |key| -> Result<f32> {
                let n: f32 = node
                    .unqualified_attribute(key)
                    .context("gradient needs x1, y1, x2, y2")?
                    .parse()?;
                ensure!(n.is_finite(), "gradient coordinate must be finite");
                Ok(n)
            };
            let points = ((point("x1")?, point("y1")?), (point("x2")?, point("y2")?));
            ensure!(points.0 != points.1, "degenerate gradient direction");
            let mut colors = Vec::new();
            let mut offsets = Vec::new();
            for stop in node.children().filter(|n| n.is_element()) {
                ensure!(
                    stop.tag_name().name() == "stop" && !stop.children().any(|n| n.is_element()),
                    "expected SVG gradient stop"
                );
                attributes(stop, &["offset", "stop-color", "stop-opacity"])?;
                let t = unit(
                    stop.unqualified_attribute("offset")
                        .context("gradient needs explicit stop offsets")?,
                )?;
                ensure!(
                    offsets.last().is_none_or(|prev| *prev <= t),
                    "expected ordered gradient stops"
                );
                offsets.push(t);
                let c = color(
                    stop.unqualified_attribute("stop-color")
                        .unwrap_or("#000000"),
                )?;
                let opacity = unit(stop.unqualified_attribute("stop-opacity").unwrap_or("1"))?;
                colors.push(c.with_a((opacity * 255.).round() as u8));
            }
            ensure!(colors.len() >= 2, "gradient needs at least two stops");
            let colors: Vec<_> = colors.into_iter().map(Color4f::from).collect();
            let stops = gradient::Colors::new(&colors, Some(&offsets), TileMode::Clamp, None);
            let shader = gradient::shaders::linear_gradient(
                points,
                &gradient::Gradient::new(stops, gradient::Interpolation::default()),
                None,
            )
            .context("create linear gradient")?;
            let id = node
                .unqualified_attribute("id")
                .context("gradient needs an id")?;
            ensure!(
                !id.is_empty() && map.insert(id.to_owned(), shader).is_none(),
                "invalid or duplicate gradient id"
            );
        }
    }
    Ok(map)
}

fn pigment(brush: &mut Paint, value: &str, gradients: &HashMap<String, Shader>) -> Result<()> {
    if let Some(id) = value
        .strip_prefix("url(#")
        .and_then(|v| v.strip_suffix(')'))
    {
        brush.set_color(Color::WHITE);
        brush.set_shader(
            gradients
                .get(id)
                .with_context(|| format!("unknown SVG gradient {id}"))?
                .clone(),
        );
    } else {
        brush.set_shader(None);
        brush.set_color(color(value)?);
    }
    Ok(())
}

fn draw_children(
    canvas: &Canvas,
    parent: Node<'_, '_>,
    gradients: &HashMap<String, Shader>,
) -> Result<()> {
    let initial = canvas.save_count();
    let result = (|| {
        let mut groups = vec![(parent, parent.children(), false)];
        while let Some((parent, children, has_layer)) = groups.last_mut() {
            let Some(node) = children.find(Node::is_element) else {
                if *has_layer {
                    canvas.restore();
                }
                groups.pop();
                continue;
            };
            match node.tag_name().name() {
                "defs" if parent.tag_name().name() == "svg" => {}
                "path" => draw_path(canvas, node, gradients)?,
                "g" => {
                    attributes(node, &["id", "opacity"])?;
                    let opacity = unit(node.unqualified_attribute("opacity").unwrap_or("1"))?;
                    let has_layer = opacity < 1.;
                    if has_layer {
                        canvas.save_layer_alpha_f(None, opacity);
                    }
                    groups.push((node, node.children(), has_layer));
                }
                other => bail!("unsupported SVG element {other}"),
            }
        }
        Ok(())
    })();
    canvas.restore_to_count(initial);
    result
}

fn draw_path(
    canvas: &Canvas,
    node: Node<'_, '_>,
    gradients: &HashMap<String, Shader>,
) -> Result<()> {
    ensure!(
        !node.children().any(|n| n.is_element()),
        "unsupported child of SVG path"
    );
    attributes(
        node,
        &[
            "id",
            "d",
            "fill",
            "stroke",
            "stroke-width",
            "stroke-linecap",
            "stroke-linejoin",
        ],
    )?;
    let path = parse_geometry(
        node.unqualified_attribute("d")
            .context("SVG path needs d")?,
    )?;
    let mut brush = Paint::default();
    brush.set_anti_alias(true);
    let fill = node.unqualified_attribute("fill").unwrap_or("#000000");
    if fill != "none" {
        pigment(&mut brush, fill, gradients)?;
        canvas.draw_path(&path, &brush);
    }
    if let Some(stroke) = node
        .unqualified_attribute("stroke")
        .filter(|s| *s != "none")
    {
        let sw: f32 = node
            .unqualified_attribute("stroke-width")
            .unwrap_or("1")
            .parse()?;
        ensure!(sw.is_finite() && sw >= 0., "invalid stroke-width");
        if sw == 0. {
            return Ok(());
        }
        let cap = match node
            .unqualified_attribute("stroke-linecap")
            .unwrap_or("butt")
        {
            "butt" => StrokeCap::Butt,
            "round" => StrokeCap::Round,
            "square" => StrokeCap::Square,
            other => bail!("unsupported stroke-linecap {other}"),
        };
        let join = match node
            .unqualified_attribute("stroke-linejoin")
            .unwrap_or("miter")
        {
            "miter" => StrokeJoin::Miter,
            "round" => StrokeJoin::Round,
            "bevel" => StrokeJoin::Bevel,
            other => bail!("unsupported stroke-linejoin {other}"),
        };
        pigment(&mut brush, stroke, gradients)?;
        set_stroke(&mut brush, sw, cap, join);
        canvas.draw_path(&path, &brush);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paints_deeply_nested_groups() -> Result<()> {
        let src = tempfile::NamedTempFile::new()?;
        let mut svg = String::from(r#"<svg width="1" height="1">"#);
        svg.push_str(&"<g>".repeat(16_384));
        svg.push_str(r##"<path d="M0 0H1V1H0Z" fill="#123456"/>"##);
        svg.push_str(&"</g>".repeat(16_384));
        svg.push_str("</svg>");
        fs::write(src.path(), svg)?;
        assert_eq!(paint_svg(src.path())?.rgba, [0x12, 0x34, 0x56, 0xff]);
        Ok(())
    }

    #[test]
    fn restores_group_opacity_layers_after_error() -> Result<()> {
        let svg = roxmltree::Document::parse(
            r#"<svg><g opacity="0.8"><g opacity="0.5"><unsupported/></g></g></svg>"#,
        )?;
        let mut surface = skia_safe::surfaces::raster_n32_premul((1, 1)).unwrap();
        let canvas = surface.canvas();
        let initial = canvas.save_count();
        let error = draw_children(canvas, svg.root_element(), &HashMap::new()).unwrap_err();
        assert_eq!(error.to_string(), "unsupported SVG element unsupported");
        assert_eq!(canvas.save_count(), initial);
        Ok(())
    }

    #[test]
    fn viewport_uses_unqualified_dimensions() -> Result<()> {
        let src = tempfile::NamedTempFile::new()?;
        fs::write(
            src.path(),
            r#"<svg xmlns:ext="urn:ext" ext:width="99" width="20" height="10"/>"#,
        )?;
        assert_eq!(raster_size(src.path())?, [20, 10]);

        fs::write(
            src.path(),
            r#"<svg xmlns:ext="urn:ext" ext:width="99" height="10"/>"#,
        )?;
        assert_eq!(
            raster_size(src.path()).unwrap_err().to_string(),
            "SVG needs explicit pixel dimensions"
        );
        Ok(())
    }

    #[test]
    fn gradient_stroke_and_group_opacity_survive_import() -> Result<()> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/projects/creator/stereo-field.svg");
        let raster = paint_svg(&src)?;
        let pixel = |x: usize, y: usize| &raster.rgba[(y * 680 + x) * 4..(y * 680 + x) * 4 + 4];
        let foreground = pixel(330, 100);
        // Both filled paths cover this point. Applying opacity to each shape
        // independently would give ~224 alpha, rather than one group at 65%.
        assert!((165..=166).contains(&foreground[3]));
        assert_ne!(pixel(20, 100), pixel(659, 100)); // Different points on one authored gradient.
        assert_eq!(pixel(20, 1), &[0; 4]);
        assert!(raster.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 255)); // Opaque thin stroke.
        Ok(())
    }
}
