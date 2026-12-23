//! The outlines of shapes: boxes, paths, lines, text and boolean groups.
use super::{
    Element, elements,
    moment::Moment,
    outline::{self, Region},
    text,
};
use anyhow::{Context, Result, bail, ensure};
use kurbo::BezPath;
use nothing_format::ncf::curve;
use nothing_picture::Outline;
use skia_safe::{ContourMeasureIter, Path, PathDirection, PathOp, Point, RRect, Rect};

pub(super) struct Geometry<'a, 'input> {
    pub(super) source: Element<'a, 'input>,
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
pub(super) fn scatter_path(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<BezPath> {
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

#[cfg(test)]
mod tests {
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;
    use crate::render::ncf::testing::*;
    use anyhow::Result;
    use std::path::Path;

    #[test]
    fn rectangle_registration_defaults_to_center_on_each_omitted_axis() -> Result<()> {
        let scene = fixture("conformance/boxed-geometry/centered-rectangle.nothing", &[])?;
        let kept = Kept::default();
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
                &kept,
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
        let kept = Kept::default();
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
                &kept,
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
    fn canonical_rectangle_and_editable_cutout_match_upstream_probes() -> Result<()> {
        let fps = FrameRate(24, 1);
        let time = SampleTime::at(0, None, 0);
        let rectangle = fixture("conformance/rectangle.nothing", &[])?;
        let raster = rectangle.paint_frame([64, 64], time, fps, true, &Kept::default(), None)?;
        assert_eq!(pixel(&raster, 12, 12), [0xCD, 0x68, 0x43, 0xFF]);
        assert_eq!(pixel(&raster, 4, 4), [0; 4]);
        assert_eq!(pixel(&raster, 50, 20), [0; 4]);

        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Bold.ttf");
        let cutout = fixture("conformance/cutout.nothing", &[("PT Serif", 700, &font)])?;
        let raster = cutout.paint_frame([304, 64], time, fps, true, &Kept::default(), None)?;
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
                &Kept::default(),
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
        let kept = Kept::default();
        for (frame, bottom) in [(0, 12), (4, 20), (8, 28), (4, 20), (0, 12)] {
            let raster = scene.paint_frame(
                [36, 36],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &kept,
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
