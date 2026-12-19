use super::{Element, PictureContext, geometry};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use skia_safe::{
    ContourMeasure, ContourMeasureIter, Matrix, Path, PathBuilder, PathVerb, Point, Rect,
};

pub(super) struct Host {
    bounds: Option<Rect>,
    path: Option<Path>,
    vertices: bool,
}

impl Host {
    pub(super) fn plane() -> Self {
        Self {
            bounds: None,
            path: None,
            vertices: false,
        }
    }

    pub(super) fn scene(bounds: Rect) -> Self {
        Self {
            bounds: Some(bounds),
            path: Some(Path::rect(bounds, None)),
            vertices: false,
        }
    }

    pub(super) fn shape(geometry: &geometry::Geometry<'_, '_>) -> Self {
        let path =
            (!matches!(geometry.kind, "boolean" | "text") && !geometry.is_compound).then(|| {
                match geometry.host_bounds {
                    Some(bounds) if geometry.path.is_empty() => {
                        collapsed_box_contour(geometry.kind, bounds)
                    }
                    _ => geometry.path.clone(),
                }
            });
        Self {
            bounds: geometry.host_bounds,
            path,
            vertices: matches!(geometry.kind, "line" | "polyline" | "polygon" | "path"),
        }
    }
}

fn collapsed_box_contour(kind: &str, bounds: Rect) -> Path {
    // A collapsed box paints nothing, but its attachment contour still
    // follows the directed perimeter and skips zero-length stretches.
    let Rect {
        left,
        top,
        right,
        bottom,
    } = bounds;
    let points = match kind {
        "rect" => [(left, top), (right, top), (right, bottom), (left, bottom)],
        "circle" | "ellipse" => {
            let x = left.midpoint(right);
            let y = top.midpoint(bottom);
            [(right, y), (x, bottom), (left, y), (x, top)]
        }
        _ => return Path::new(),
    };
    Path::polygon(&points.map(Point::from), true, None, None)
}

pub(super) fn transform(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    local: Matrix,
) -> Result<Matrix> {
    let has = |name: &str| {
        node.unqualified_attribute(name).is_some()
            || super::elements(node).any(|n| {
                n.has_tag_name("animate") && n.unqualified_attribute("attributeName") == Some(name)
            })
    };
    let [u, v, along, vertex] = ["u", "v", "along", "vertex"].map(has);
    let kinds = u8::from(u || v) + u8::from(along) + u8::from(vertex);
    ensure!(
        kinds < 2,
        "{}",
        ctx.error(node, "a drawable accepts one kind of locator")
    );
    let orient = ctx.string(node, "orient", "none")?;
    ensure!(
        matches!(orient.as_str(), "none" | "auto"),
        "{}",
        ctx.error(node, "unknown locator orientation")
    );
    let facing = orient == "auto";
    ensure!(
        !facing || along || vertex,
        "{}",
        ctx.error(node, "orient=auto requires along or vertex")
    );
    if kinds == 0 {
        return Ok(local);
    }
    let locator = |name: &str| {
        ensure!(
            node.unqualified_attribute(name).is_some(),
            "{}",
            ctx.error(node, format!("animated {name} needs an authored base"))
        );
        let value = ctx.number(node, name, None)?;
        // Wrap or check the blended locator before narrowing to Skia's
        // precision. A large weight can otherwise lose a fractional lap.
        if matches!(name, "along" | "vertex")
            && ctx.rig.is_some()
            && let Some(path) = &ctx.host.path
            && let Some(target) = nothing_format::ncf::motion::first_target(node, name)
        {
            let (limit, tolerance) = if name == "vertex" {
                // The verbs after Move count the stretches. A closing
                // stretch makes this the period instead of the last index.
                (path.verbs().len().saturating_sub(1) as f64, 1e-6)
            } else {
                (1., 0.)
            };
            if path.is_last_contour_closed() && limit > 0. {
                return Ok(value.rem_euclid(limit));
            }
            // Match vertex_pose's snap to a whole vertex within 1e-6.
            if value < -tolerance || value > limit + tolerance {
                return Err(ctx.error(
                    target,
                    format!(
                        "{name} reaches {value} at {}; {name} is outside the open contour",
                        ctx.motion_instant()
                    ),
                ));
            }
        }
        Ok(value)
    };
    let scalar_locator = |name| {
        super::finite_scalar(locator(name)?)
            .with_context(|| ctx.error(node, format!("{name} exceeds native coordinates")))
    };
    let (point, angle) = if u || v {
        match ctx.host.bounds {
            Some(bounds) => (
                Point::new(
                    if u {
                        bounds.left + bounds.width() * scalar_locator("u")?
                    } else {
                        0.
                    },
                    if v {
                        bounds.top + bounds.height() * scalar_locator("v")?
                    } else {
                        0.
                    },
                ),
                0.,
            ),
            None => (Point::default(), 0.),
        }
    } else if ctx.host.bounds.is_none() {
        (Point::default(), 0.)
    } else {
        let path = ctx
            .host
            .path
            .as_ref()
            .ok_or_else(|| ctx.error(node, "host has no single contour"))?;
        if vertex {
            ensure!(
                ctx.host.vertices,
                "{}",
                ctx.error(node, "host does not supply vertices")
            );
            vertex_pose(path, scalar_locator("vertex")?).map_err(|error| ctx.error(node, error))?
        } else {
            along_pose(path, ctx.host.bounds, locator("along")?)
                .map_err(|error| ctx.error(node, error))?
        }
    };
    let origin = Matrix::translate(point);
    let facing = Matrix::rotate_deg(if facing { angle } else { 0. });
    let matrix = Matrix::concat(&Matrix::concat(&origin, &facing), &local);
    ensure!(
        matrix.is_finite(),
        "{}",
        ctx.error(node, "locator exceeds native coordinates")
    );
    Ok(matrix)
}

fn along_pose(path: &Path, bounds: Option<Rect>, fraction: f64) -> Result<(Point, f32)> {
    let mut contours = ContourMeasureIter::new(path, false, Some(4.));
    let Some(contour) = contours.next() else {
        let fallback = || bounds.map_or_else(Point::default, |r| Point::new(r.left, r.top));
        return Ok((path.points().first().copied().unwrap_or_else(fallback), 0.));
    };
    let fraction = if contour.is_closed() {
        fraction.rem_euclid(1.)
    } else {
        ensure!(
            (0. ..=1.).contains(&fraction),
            "along must be in [0, 1] on an open contour"
        );
        fraction
    };
    // Match stroke trim. Rounding the share first can put the distance
    // one step before a corner and give the incoming tangent instead.
    let distance = super::finite_scalar(fraction * f64::from(contour.length()))?;
    let (point, direction) = contour.pos_tan(distance).unwrap_or_default();
    // At a corner read the outgoing tangent. Only the direction address is
    // advanced, so the origin remains on the authored distance.
    let direction = contour
        .pos_tan(distance.next_up())
        .map_or(direction, |(_, tangent)| tangent);
    Ok((point, degrees(direction)))
}

fn degrees(direction: Point) -> f32 {
    direction.y.atan2(direction.x).to_degrees()
}

fn vertex_pose(path: &Path, value: f32) -> Result<(Point, f32)> {
    let mut points = Vec::new();
    let mut stretches = Vec::new();
    let mut coordinates = path.points().iter().copied();
    for verb in path.verbs() {
        let mut point = || coordinates.next().expect("valid Skia path points");
        let mut segment = PathBuilder::new();
        let from = points.last().copied().unwrap_or_default();
        segment.move_to(from);
        let end = match verb {
            PathVerb::Move => {
                points.push(point());
                continue;
            }
            PathVerb::Line => {
                let end = point();
                segment.line_to(end);
                end
            }
            PathVerb::Quad => {
                let control = point();
                let end = point();
                segment.quad_to(control, end);
                end
            }
            PathVerb::Cubic => {
                let (first, last) = (point(), point());
                let end = point();
                segment.cubic_to(first, last, end);
                end
            }
            PathVerb::Conic => {
                anyhow::bail!("vertices on elliptical-arc paths are outside the native NCF profile")
            }
            PathVerb::Close => {
                if let Some(first) = points.first() {
                    segment.line_to(*first);
                    stretches.push(measure(segment));
                }
                continue;
            }
        };
        points.push(end);
        stretches.push(measure(segment));
    }
    if points.is_empty() {
        return Ok((Point::default(), 0.));
    }
    let nearest = value.round();
    let value = if (value - nearest).abs() <= 0.000001 {
        nearest
    } else {
        value
    };
    let closed = path.is_last_contour_closed();
    let count = points.len();
    let value = if closed {
        value.rem_euclid(count as f32)
    } else {
        ensure!(
            (0. ..=(count - 1) as f32).contains(&value),
            "vertex is outside the open contour"
        );
        value
    };
    let index = value.floor() as usize;
    let fraction = value.fract();
    if fraction > 0.
        && let Some(Some(segment)) = stretches.get(index)
        && let Some((point, direction)) = segment.pos_tan(fraction * segment.length())
    {
        return Ok((point, degrees(direction)));
    }

    let heading = |outgoing: bool| {
        let count = stretches.len();
        (0..count).find_map(|offset| {
            let segment = if outgoing {
                index as isize + offset as isize
            } else {
                index as isize - 1 - offset as isize
            };
            let segment = if closed {
                segment.rem_euclid(count as isize)
            } else {
                segment
            };
            let stretch = stretches.get(usize::try_from(segment).ok()?)?.as_ref()?;
            stretch
                .pos_tan(if outgoing { 0. } else { stretch.length() })
                .map(|(_, d)| degrees(d))
        })
    };
    let angle = match (heading(false), heading(true)) {
        (Some(arrive), Some(leave)) if fraction == 0. => {
            let turn = (leave - arrive + 180.).rem_euclid(360.) - 180.;
            if (turn.abs() - 180.).abs() <= 0.00001 {
                leave
            } else {
                arrive + turn / 2.
            }
        }
        (_, Some(leave)) => leave,
        (Some(arrive), _) => arrive,
        _ => 0.,
    };
    Ok((points[index], angle))
}

fn measure(mut segment: PathBuilder) -> Option<ContourMeasure> {
    let path = segment.detach();
    ContourMeasureIter::new(&path, false, Some(4.)).next()
}
