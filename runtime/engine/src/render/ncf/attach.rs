//! Where a drawable stands that is attached to a shape: beside its box, along
//! its contour, or on a vertex.
use super::{Element, geometry, moment::Moment, place_fits};
use anyhow::{Result, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{
    Bounds, Contour, Curve, Heading, Outline, Place, Point, Route, Shared, Verb,
};
use std::cell::OnceCell;

pub(super) struct Host {
    bounds: Option<Bounds>,
    /// It has one contour at most. Shapes with several offer none.
    outline: Option<Shared<Outline>>,
    vertices: bool,
    /// Hundreds of words can follow one line, so the first of them measures it
    /// for all.
    line: OnceCell<Option<Line>>,
}

/// A contour that things stand along.
struct Line {
    start: Point,
    /// `None` if it goes nowhere.
    route: Option<Route>,
}

impl Host {
    pub(super) fn plane() -> Self {
        Self {
            bounds: None,
            outline: None,
            vertices: false,
            line: OnceCell::new(),
        }
    }

    pub(super) fn scene(bounds: Bounds) -> Self {
        Self {
            bounds: Some(bounds),
            outline: Some(Shared::new(bounds.into())),
            vertices: false,
            line: OnceCell::new(),
        }
    }

    pub(super) fn shape(geometry: &geometry::Geometry<'_, '_>) -> Self {
        let is_single = !matches!(geometry.kind, "boolean" | "text") && !geometry.is_compound;
        // A collapsed box paints nothing, but its attachment contour still
        // follows the directed perimeter and skips zero-length stretches.
        let outline = match (geometry.kind, geometry.host_bounds) {
            ("rect", Some(bounds)) if bounds.is_empty() => Shared::new(bounds.into()),
            ("circle" | "ellipse", Some(bounds)) if bounds.is_empty() => {
                Shared::new(Outline::Ellipse(bounds))
            }
            _ => geometry.region.clone(),
        };
        Self {
            bounds: geometry.host_bounds,
            outline: is_single.then_some(outline),
            vertices: matches!(geometry.kind, "line" | "polyline" | "polygon" | "path"),
            line: OnceCell::new(),
        }
    }

    fn line(&self) -> Option<&Line> {
        let measure = || {
            let contours = self.outline.as_ref()?.contours();
            let contour = contours.first()?;
            Some(Line {
                start: contour.start,
                route: Route::along(contour),
            })
        };
        self.line.get_or_init(measure).as_ref()
    }
}

/// Where something that stands at `local` stands in its host.
pub(super) fn transform(ctx: &Moment<'_>, node: Element<'_, '_>, local: Place) -> Result<Place> {
    let has = |name: &str| {
        ctx.file.names.can_have(node, name)
            && (node.unqualified_attribute(name).is_some() || ctx.file.tracks.animates(node, name))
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
        matches!(&*orient, "none" | "auto"),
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
            && let Some(outline) = &ctx.host.outline
            && let Some(target) = nothing_format::ncf::motion::first_target(node, name)
        {
            let (limit, tolerance) = if name == "vertex" {
                // A closing stretch makes this the period instead of the
                // last index.
                (stretches(outline).len() as f64, 1e-6)
            } else {
                (1., 0.)
            };
            if is_closed(outline) && limit > 0. {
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
    let Heading { at, way } = if u || v {
        let mut at = [0.; 2];
        if let Some(bounds) = ctx.host.bounds {
            let sides = bounds.sides();
            for (axis, name) in ["u", "v"].into_iter().enumerate() {
                if [u, v][axis] {
                    at[axis] = bounds.min[axis] + sides[axis] * short_locator(name)?;
                }
            }
        }
        Heading { at, way: LEVEL }
    } else if ctx.host.bounds.is_none() {
        ORIGIN
    } else {
        let outline = (ctx.host.outline.as_ref())
            .ok_or_else(|| ctx.error(node, "host has no single contour"))?;
        if vertex {
            ensure!(
                ctx.host.vertices,
                "{}",
                ctx.error(node, "host does not supply vertices")
            );
            vertex_pose(outline, short_locator("vertex")?)
                .map_err(|error| ctx.error(node, error))?
        } else {
            let share = locator("along")?;
            along_pose(ctx.host.line(), share).map_err(|error| ctx.error(node, error))?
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

const ORIGIN: Heading = Heading {
    at: [0.; 2],
    way: LEVEL,
};

/// The curves between the vertices, in order. A closed contour has the one that
/// leads back to its start as well, also where that has no length.
fn stretches(outline: &Outline) -> Vec<(Verb, Curve)> {
    match outline {
        Outline::Trace(trace) => trace.drawn().skip(1).collect(),
        Outline::Ellipse(_) | Outline::Box { .. } => Vec::new(),
    }
}

fn is_closed(outline: &Outline) -> bool {
    match outline {
        Outline::Trace(trace) => trace.verbs().last() == Some(&Verb::Close),
        Outline::Ellipse(_) | Outline::Box { .. } => true,
    }
}

/// The point at a share of the length, and the way that goes on from there.
fn along_pose(line: Option<&Line>, share: f64) -> Result<Heading> {
    let Some(line) = line else {
        return Ok(ORIGIN);
    };
    let Some(route) = &line.route else {
        let at = line.start;
        return Ok(Heading { at, way: LEVEL });
    };
    let share = if route.is_closed() {
        share.rem_euclid(1.)
    } else {
        ensure!(
            (0. ..=1.).contains(&share),
            "along must be in [0, 1] on an open contour"
        );
        share
    };
    Ok(route.at(share * route.length()))
}

/// The point on a vertex or between two, and the way there. On a vertex it is
/// halfway between how the contour arrives and how it leaves.
fn vertex_pose(outline: &Outline, value: f64) -> Result<Heading> {
    let Some(start) = outline.contours().first().map(|contour| contour.start) else {
        return Ok(ORIGIN);
    };
    let stretches = stretches(outline);
    ensure!(
        stretches.iter().all(|(verb, _)| *verb != Verb::Conic),
        "vertices on elliptical-arc paths are outside the native NCF profile"
    );
    let nearest = value.round();
    let value = if (value - nearest).abs() <= 0.000001 {
        nearest
    } else {
        value
    };
    let count = stretches.len();
    let closed = is_closed(outline);
    let value = if closed {
        value.rem_euclid(count as f64)
    } else {
        ensure!(
            (0. ..=count as f64).contains(&value),
            "vertex is outside the open contour"
        );
        value
    };
    let index = value.floor() as usize;
    let share = value.fract();
    let at = match stretches.get(index) {
        Some((_, curve)) => curve.start(),
        // The last one of an open contour.
        None => stretches.last().map_or(start, |(_, curve)| curve.end()),
    };
    if share > 0.
        && let Some((_, curve)) = stretches.get(index)
        && let Some(contour) = Contour::new(vec![*curve], false)
        && let Some(route) = Route::along(&contour)
    {
        return Ok(route.at(share * route.length()));
    }

    // Stretches without a length have no way. The next one that has goes on.
    let wrapped = |step: usize| (closed || step < count).then_some(step % count.max(1));
    let leave = (index..index + count)
        .map_while(wrapped)
        .find_map(|step| stretches[step].1.way(0.));
    let arrive = (0..count)
        .map(|back| index + count - 1 - back)
        .filter(|step| closed || *step >= count)
        .find_map(|step| stretches[step % count].1.way(1.));
    let way = match (arrive, leave) {
        (Some(arrive), Some(leave)) if share == 0. => {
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
    Ok(Heading { at, way })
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
    fn a_locator_that_is_only_animated_is_a_mistake() -> Result<()> {
        let shape = |inner| {
            let line =
                r##"<path d="M0 0L40 0"/><fill><paint><solid color="#FF0000FF"/></paint></fill>"##;
            format!("<shape>{line}{inner}</shape>")
        };
        let moves = r#"<animate attributeName="along"><key frame="0" value="0" ease="linear"/>
          <key frame="24" value="1"/></animate>"#;
        let scene = shape(shape(moves.to_owned()));
        let scene = source(&format!(
            r#"<scene width="40" height="20" frame-rate="24">{scene}</scene>"#
        ))?;
        let error = scene.describe_frame([40, 20], 0).unwrap_err();
        let error = format!("{error:#}");
        assert!(
            error.contains("animated along needs an authored base"),
            "{error}"
        );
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
