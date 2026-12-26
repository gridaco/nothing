//! Where a drawable stands that is attached to a shape: beside its box, along
//! its contour, or on a vertex.
use super::{Element, geometry, moment::Moment, outline::rect, place_fits};
use anyhow::{Result, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{Bounds, Place, Point};
use skia_safe::{ContourMeasure, ContourMeasureIter, Path, PathBuilder, PathVerb};

pub(super) struct Host {
    bounds: Option<Bounds>,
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

    pub(super) fn scene(bounds: Bounds) -> Self {
        Self {
            bounds: Some(bounds),
            path: Some(Path::rect(rect(&bounds), None)),
            vertices: false,
        }
    }

    pub(super) fn shape(geometry: &geometry::Geometry<'_, '_>) -> Self {
        let path =
            (!matches!(geometry.kind, "boolean" | "text") && !geometry.is_compound).then(|| {
                match geometry.host_bounds {
                    Some(bounds) if geometry.region.path.is_empty() => {
                        collapsed_box_contour(geometry.kind, bounds)
                    }
                    _ => geometry.region.path.clone(),
                }
            });
        Self {
            bounds: geometry.host_bounds,
            path,
            vertices: matches!(geometry.kind, "line" | "polyline" | "polygon" | "path"),
        }
    }
}

fn collapsed_box_contour(kind: &str, bounds: Bounds) -> Path {
    // A collapsed box paints nothing, but its attachment contour still
    // follows the directed perimeter and skips zero-length stretches.
    let points = match kind {
        "rect" => bounds.corners(),
        "circle" | "ellipse" => {
            let ([left, top], [right, bottom]) = (bounds.min, bounds.max);
            let [x, y] = [left.midpoint(right), top.midpoint(bottom)];
            [[right, y], [x, bottom], [left, y], [x, top]]
        }
        _ => return Path::new(),
    };
    let points = points.map(|[x, y]| skia_safe::Point::new(x as f32, y as f32));
    Path::polygon(&points, true, None, None)
}

/// Where something that stands at `local` stands in its host.
pub(super) fn transform(ctx: &Moment<'_>, node: Element<'_, '_>, local: Place) -> Result<Place> {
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
    let short_locator = |name| {
        let value = locator(name)?;
        ensure!(
            super::fit([value]),
            "{}",
            ctx.error(node, format!("{name} exceeds native coordinates"))
        );
        Ok(value)
    };
    let (at, way) = if u || v {
        let mut at = [0.; 2];
        if let Some(bounds) = ctx.host.bounds {
            let sides = bounds.sides();
            for (axis, name) in ["u", "v"].into_iter().enumerate() {
                if [u, v][axis] {
                    at[axis] = bounds.min[axis] + sides[axis] * short_locator(name)?;
                }
            }
        }
        (at, LEVEL)
    } else if ctx.host.bounds.is_none() {
        ([0.; 2], LEVEL)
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
            vertex_pose(path, short_locator("vertex")?).map_err(|error| ctx.error(node, error))?
        } else {
            along_pose(path, ctx.host.bounds, locator("along")?)
                .map_err(|error| ctx.error(node, error))?
        }
    };
    let [x, y] = if facing { way } else { LEVEL };
    let there = Place {
        across: [x, -y, at[0]],
        down: [y, x, at[1]],
    };
    let place = there.after(&local);
    ensure!(
        place_fits(&place),
        "{}",
        ctx.error(node, "locator exceeds native coordinates")
    );
    Ok(place)
}

/// The way of something that isn't turned.
const LEVEL: Point = [1., 0.];

fn data(point: skia_safe::Point) -> Point {
    [point.x, point.y].map(f64::from)
}

/// The point at a share of the length, and the way that goes on from there.
fn along_pose(path: &Path, bounds: Option<Bounds>, fraction: f64) -> Result<(Point, Point)> {
    let mut contours = ContourMeasureIter::new(path, false, Some(4.));
    let Some(contour) = contours.next() else {
        let fallback = || bounds.map_or([0.; 2], |bounds| bounds.min);
        let first = path.points().first().map(|&point| data(point));
        return Ok((first.unwrap_or_else(fallback), LEVEL));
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
    Ok((data(point), data(direction)))
}

/// The point on a vertex or between two, and the way there. On a vertex it is
/// halfway between how the contour arrives and how it leaves.
fn vertex_pose(path: &Path, value: f64) -> Result<(Point, Point)> {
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
        return Ok(([0.; 2], LEVEL));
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
        value.rem_euclid(count as f64)
    } else {
        ensure!(
            (0. ..=(count - 1) as f64).contains(&value),
            "vertex is outside the open contour"
        );
        value
    };
    let index = value.floor() as usize;
    let fraction = value.fract();
    if fraction > 0.
        && let Some(Some(segment)) = stretches.get(index)
        && let Some((point, direction)) = segment.pos_tan(fraction as f32 * segment.length())
    {
        return Ok((data(point), data(direction)));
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
                .map(|(_, way)| data(way))
        })
    };
    let way = match (heading(false), heading(true)) {
        (Some(arrive), Some(leave)) if fraction == 0. => {
            let both = [arrive[0] + leave[0], arrive[1] + leave[1]];
            let length = both[0].hypot(both[1]);
            // Where it turns back, no way is halfway.
            if length > 1e-7 {
                both.map(|part| part / length)
            } else {
                leave
            }
        }
        (_, Some(leave)) => leave,
        (Some(arrive), _) => arrive,
        _ => LEVEL,
    };
    Ok((data(points[index]), way))
}

fn measure(mut segment: PathBuilder) -> Option<ContourMeasure> {
    let path = segment.detach();
    ContourMeasureIter::new(&path, false, Some(4.)).next()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;

    #[test]
    fn boxed_ellipse_tracks_preserve_unlocated_and_degenerate_attachments() -> Result<()> {
        let scene = fixture("conformance/boxed-geometry/rotated-ellipse.nothing", &[])?;
        let kept = Kept::default();
        for (frame, blue_y, orange) in [
            (0, 36, None),
            (4, 52, Some(44)),
            (8, 52, Some(36)),
            (0, 36, None),
        ] {
            let raster = scene.paint_frame(
                [80, 80],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &kept,
                None,
            )?;
            assert_eq!(pixel(&raster, 64, 24), [255; 4]);
            assert_eq!(pixel(&raster, 60, blue_y), [0, 128, 255, 255]);
            if let Some(y) = orange {
                assert_eq!(pixel(&raster, 60, y), [255, 128, 64, 255]);
            } else {
                assert_eq!(pixel(&raster, 60, 40), [0; 4]);
            }
        }
        Ok(())
    }

    #[test]
    fn collapsed_boxed_geometry_keeps_its_directed_attachment_contour() -> Result<()> {
        let scene = source(
            r##"<scene width="80" height="64" frame-rate="24">
              <shape>
                <rect width="0" height="40" anchor-v="0.5" offset-x="12" offset-y="32"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                <shape along="0.25" orient="auto">
                  <rect anchor-u="0" anchor-v="0" width="8" height="4" offset-y="-2"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </shape>
              <shape>
                <ellipse rx="0" ry="20" offset-x="64" offset-y="32"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                <shape along="1.125">
                  <circle r="3"/>
                  <fill><paint><solid color="#0080FFFF"/></paint></fill>
                </shape>
              </shape>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [80, 64],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 12, 38), [255, 0, 0, 255]);
        assert_eq!(pixel(&raster, 17, 32), [0; 4]);
        assert_eq!(pixel(&raster, 12, 12), [0; 4]);
        assert_eq!(pixel(&raster, 64, 42), [0, 128, 255, 255]);
        assert_eq!(pixel(&raster, 64, 12), [0; 4]);
        Ok(())
    }

    #[test]
    fn attachment_follows_the_same_contour_as_its_stroke_trim() -> Result<()> {
        let scene = fixture("conformance/attached-drawables/01-road-arrow.nothing", &[])?;
        let yellow = [255, 194, 61, 255];
        for (frame, x, y) in [(0, 16, 16), (12, 66, 16), (18, 76, 31), (24, 76, 56)] {
            let raster = scene.paint_frame(
                [128, 96],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )?;
            assert_eq!(pixel(&raster, x, y), yellow, "frame {frame}");
        }
        Ok(())
    }

    #[test]
    fn attachment_turns_at_the_exact_trim_corner() -> Result<()> {
        let scene = source(
            r##"<scene width="80" height="64" frame-rate="24">
              <shape>
                <polyline points="10,10 63,10 63,57"/>
                <stroke stroke-width="2">
                  <trim start="0" end="0">
                    <animate attributeName="end" fill="freeze">
                      <key frame="0" value="0" ease="linear"/>
                      <key frame="100" value="1"/>
                    </animate>
                  </trim>
                  <paint><solid color="#0000FFFF"/></paint>
                </stroke>
                <group along="0" orient="auto">
                  <animate attributeName="along" fill="freeze">
                    <key frame="0" value="0" ease="linear"/>
                    <key frame="100" value="1"/>
                  </animate>
                  <shape>
                    <rect width="14" height="6" offset-x="7"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                  </shape>
                </group>
              </shape>
            </scene>"##,
        )?;
        // One unit per frame. The preceding f32 distance is 53 - 2^-18.
        let before = SampleTime::at(52, None, 0).with_fraction(Some((262_143, 262_144)));
        let corner = SampleTime::at(53, None, 0);
        for (time, right, down) in [(before, RED, [0; 4]), (corner, [0; 4], RED)] {
            let raster = scene.paint_frame(
                [80, 64],
                time,
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )?;
            assert_eq!(pixel(&raster, 56, 10), BLUE);
            assert_eq!(pixel(&raster, 70, 10), right, "frame {}", time.frame);
            assert_eq!(pixel(&raster, 63, 17), down, "frame {}", time.frame);
        }
        Ok(())
    }

    #[test]
    fn attachment_keeps_its_origin_before_a_closed_contour_seam() -> Result<()> {
        // The final 1/32 lap is eight units on this square. Narrowing the
        // unwrapped locator first would round it up to the seam at (10, 10).
        let scene = source(
            r##"<scene width="84" height="84" frame-rate="24">
              <shape>
                <polygon points="10,10 74,10 74,74 10,74"/>
                <shape along="1048576.96875">
                  <rect width="4" height="4"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </shape>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [84, 84],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 10, 18), RED);
        assert_eq!(pixel(&raster, 10, 10), [0; 4]);
        Ok(())
    }

    #[test]
    fn attachment_vertices_follow_authored_curve_stretches() -> Result<()> {
        let scene = fixture("conformance/attached-drawables/12-vertices.nothing", &[])?;
        let raster = scene.paint_frame(
            [640, 360],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 140, 40), [255, 194, 61, 255]);
        assert_eq!(pixel(&raster, 140, 65), [90, 209, 166, 255]);
        assert_eq!(pixel(&raster, 490, 125), [90, 209, 166, 255]);
        assert_eq!(pixel(&raster, 300, 160), [255, 194, 61, 255]);
        Ok(())
    }
}
