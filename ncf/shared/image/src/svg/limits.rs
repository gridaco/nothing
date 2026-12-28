//! Bound work before entering the path expander and the CPU scan converter.
//! Both operate before a painted surface can limit the cost of the geometry.
use anyhow::{Context, Result, ensure};
use kurbo::{Arc, PathEl, Point, SvgArc, Vec2};
use svgtypes::{PathParser, PathSegment::*};

/// svgtypes 0.16 buffers a whole arc and removes one cubic from the front
/// at a time. A single short relative command can expand to millions of
/// cubics. Follow only the endpoints and count the same kurbo iterator
/// before usvg enters that buffer. Leave path syntax recovery to usvg.
pub(super) fn arcs(data: &str, remaining: &mut usize) -> Result<()> {
    if !data.contains(['A', 'a']) {
        return Ok(());
    }
    let mut from = Point::ORIGIN;
    let mut start = from;
    for command in PathParser::from(data) {
        let Ok(segment) = command else { break };
        let base = if segment.is_abs() {
            Point::ORIGIN
        } else {
            from
        };
        from = match segment {
            MoveTo { x, y, .. } => {
                start = base + Vec2::new(x, y);
                start
            }
            ClosePath { .. } => start,
            HorizontalLineTo { x, .. } => Point::new(base.x + x, from.y),
            VerticalLineTo { y, .. } => Point::new(from.x, base.y + y),
            LineTo { x, y, .. }
            | CurveTo { x, y, .. }
            | SmoothCurveTo { x, y, .. }
            | Quadratic { x, y, .. }
            | SmoothQuadratic { x, y, .. } => base + Vec2::new(x, y),
            EllipticalArc {
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
                ..
            } => {
                let to = base + Vec2::new(x, y);
                let arc = SvgArc {
                    from,
                    to,
                    radii: Vec2::new(rx, ry),
                    x_rotation: x_axis_rotation.to_radians(),
                    large_arc,
                    sweep,
                };
                if let Some(arc) = Arc::from_svg_arc(&arc) {
                    let mut end = from;
                    for (i, part) in arc.append_iter(0.1).enumerate() {
                        ensure!(i < 4096, "SVG arc exceeds the path expansion limit");
                        *remaining = remaining
                            .checked_sub(1)
                            .context("SVG arcs exceed the drawing budget")?;
                        if let PathEl::CurveTo(_, _, p) = part {
                            end = p;
                        }
                    }
                    end
                } else {
                    to
                }
            }
        };
    }
    Ok(())
}

/// tiny-skia 0.12 can index outside the destination for a stroke whose
/// scaled thickness overflows its signed scan coordinates. Keep this check
/// at the CPU boundary. A native picture or source export needs no such limit.
#[cfg(feature = "decode")]
pub(super) fn cpu_strokes(root: &usvg::Group, fit: usvg::Transform) -> Result<()> {
    let mut groups = vec![root];
    while let Some(group) = groups.pop() {
        for node in group.children() {
            let t = fit.pre_concat(node.abs_transform());
            // A path's subroots are pattern tiles. Each paints in its own
            // integer grid, unlike masks which inherit the enclosing scale.
            if !matches!(node, usvg::Node::Path(_)) {
                let mut result = Ok(());
                node.subroots(|root| {
                    if result.is_ok() {
                        result = cpu_strokes(root, t);
                    }
                });
                result?;
            }
            match node {
                usvg::Node::Group(child) => groups.push(child),
                usvg::Node::Path(path) if path.is_visible() => {
                    let fill = path.fill().map(usvg::Fill::paint);
                    let stroke = path.stroke().map(usvg::Stroke::paint);
                    for paint in [fill, stroke].into_iter().flatten() {
                        if let usvg::Paint::Pattern(pattern) = paint {
                            cpu_tile(pattern, t)?;
                        }
                    }
                    let Some(stroke) = path.stroke() else {
                        continue;
                    };
                    let bounds = path.data().bounds();
                    if stroke.linecap() == usvg::LineCap::Butt
                        && bounds.width() == 0.
                        && bounds.height() == 0.
                    {
                        // A marker may still paint here. There is no stroke.
                        continue;
                    }
                    let width = f64::from(stroke.width().get());
                    for [a, b] in [[t.sx, t.kx], [t.ky, t.sy]] {
                        let extent = f64::from(a).hypot(f64::from(b)) * width;
                        ensure!(
                            extent <= f64::from(i32::MAX),
                            "SVG stroke exceeds the CPU rasterizer's coordinate range"
                        );
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Match resvg's pattern pixmap, including rounding before rescaling
/// the contents. A zero-sized tile paints nothing.
#[cfg(feature = "decode")]
fn cpu_tile(pattern: &usvg::Pattern, t: usvg::Transform) -> Result<()> {
    let (sx, sy) = t.pre_concat(pattern.transform()).get_scale();
    let rect = pattern.rect();
    let width = (rect.width() * sx).round() as u32;
    let height = (rect.height() * sy).round() as u32;
    if width == 0 || height == 0 {
        return Ok(());
    }
    let tile =
        usvg::Transform::from_scale(width as f32 / rect.width(), height as f32 / rect.height());
    cpu_strokes(pattern.root(), tile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_the_expanded_arc_including_radii_adjusted_to_reach_the_endpoint() {
        let mut budget = 100;
        arcs("M2 4 h6 v4 z m3 0 a4 4 0 0 1 8 0", &mut budget).unwrap();
        assert_eq!(budget, 98);
        assert!(arcs("M0 0 A4 4 0 0 1 8 0", &mut 1).is_err());
        assert!(arcs("M3e38 4 a4 4 0 0 1 3e38 0", &mut 1_000_000).is_err());
        // An enormous coordinate difference with a zero radius is just a line.
        arcs("M0 0 A0 1 0 1 0 1e30 0", &mut 0).unwrap();
    }

    #[cfg(feature = "decode")]
    #[test]
    fn pattern_strokes_are_checked_in_the_rounded_tile() {
        let tile = |side: &str, scale: &str, width: &str| {
            let xml = format!(
                r#"<svg width="4" height="4">
                    <pattern id="p" patternUnits="userSpaceOnUse" width="{side}" height="{side}" patternTransform="scale({scale})">
                        <path d="M0 0H{side}" stroke="red" stroke-width="{width}"/>
                    </pattern>
                    <rect width="4" height="4" fill="url(#p)"/>
                </svg>"#
            );
            super::super::parse(xml.as_bytes()).unwrap()
        };
        let red = tile("10000", ".0001", "3e9").rasterize([4; 2]).unwrap();
        assert_eq!(red.rgba, [255, 0, 0, 255].repeat(16));
        // A nominal 0.6-pixel tile becomes one pixel on each axis.
        let enlarged = tile(".5", "1.2", "1.5e9");
        let tree = enlarged.tree([4.; 2]).unwrap();
        assert!(cpu_strokes(tree.root(), usvg::Transform::identity()).is_err());
        // A tile rounding to zero pixels never enters the scan converter.
        let empty = tile("1", ".4", "3e9").rasterize([4; 2]).unwrap();
        assert_eq!(empty.rgba, vec![0; 64]);
    }

    #[cfg(feature = "decode")]
    #[test]
    fn excessive_device_strokes_fail_only_at_the_cpu_render_boundary() {
        for (scale, width) in [("1", "3e38"), ("1e30", "6")] {
            let xml = format!(
                r#"<svg width="32" height="20"><path transform="scale({scale})" d="M2 8H28" stroke="red" stroke-width="{width}"/></svg>"#
            );
            let svg = super::super::parse(xml.as_bytes()).unwrap();
            assert!(svg.tree([32., 20.]).is_ok());
            let err = svg.rasterize([32, 20]).unwrap_err();
            assert!(err.to_string().contains("CPU rasterizer"));
        }
        let xml = br#"<svg width="4" height="4"><path d="M2 2L2 2" stroke="red" stroke-width="3e38"/></svg>"#;
        let point = super::super::parse(xml).unwrap();
        assert_eq!(point.rasterize([4, 4]).unwrap().rgba, vec![0; 64]);
    }
}
