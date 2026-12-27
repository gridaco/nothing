//! Planes that stand in space. Works out which of them the camera can see and
//! how finely what stands on them is seen.
use super::{
    Element, attach, describe, elements, fit,
    moment::Moment,
    pixel_grid::{PixelGrid, PlaneInView},
    view_box,
};
use anyhow::{Context, Result, anyhow, ensure};
use nothing_format::ncf::perspective::{Camera, rotation_axes};
use nothing_picture::{Color, Items, Lens, Plane, Pose, Space, View};

/// The background and the planes of a spatial scene. `pixels` is where the
/// scene itself lands.
pub(super) fn describe(
    ctx: &Moment<'_>,
    root: Element<'_, '_>,
    pixels: &PixelGrid,
) -> Result<(Option<Color>, Space)> {
    let camera = ctx
        .sample
        .perspective_camera(root, ctx.viewport)
        .with_context(|| ctx.error(root, "sample perspective camera"))?
        .ok_or_else(|| ctx.error(root, "native spatial scenes require a perspective camera"))?;
    let units = pixels.units(&view_box(ctx.viewport)?);
    ensure!(
        fit(units),
        "{}",
        ctx.error(root, "nonfinite spatial output scale")
    );
    let lens = lens(&camera, ctx.viewport);
    let view =
        view(&lens, ctx.viewport).with_context(|| ctx.error(root, "bound perspective rays"))?;
    let scale = units[0].max(units[1]);
    let mut seen = Vec::new();
    for node in elements(root).filter(|node| node.has_tag_name("plane")) {
        if let Some(plane) = plane_in_view(ctx, node, (lens, scale), view)? {
            seen.push((node, plane));
        }
    }
    let background = describe::background(ctx, root)?;
    let host = attach::Host::plane();
    let mut planes = Vec::new();
    for (node, plane) in seen {
        let pose = plane.pose;
        // What stands beside the picture can still have mistakes in it.
        let on = PixelGrid::on_plane(plane);
        let items = describe::children(&ctx.with_host(&host), Items::default(), node, on)
            .with_context(|| ctx.error(node, "paint plane"))?;
        if !items.is_empty() {
            planes.push(Plane { pose, items });
        }
    }
    if !lens.projection.is_finite() || lens.projection <= 0. {
        return Err(anyhow!("unrepresentable perspective projection"))
            .with_context(|| ctx.error(root, "render perspective scene"));
    }
    Ok((background, Space { lens, planes }))
}

/// The lens of a camera. A film camera is told how long its lens is and how
/// far it opens, and what matters is how it draws.
fn lens(camera: &Camera, extent: [f64; 2]) -> Lens {
    Lens {
        pose: pose(camera.position, camera.rotation),
        projection: extent[0] * camera.focal_length_mm / camera.sensor_width_mm,
        radius: camera.aperture_radius(),
        focus: camera.focus_distance,
        near: camera.clip_near,
        far: camera.clip_far,
    }
}

fn pose(position: [f64; 3], rotation: [f64; 3]) -> Pose {
    Pose {
        position,
        axes: rotation_axes(rotation),
    }
}

/// Everything that a scene can show of its planes.
fn view(lens: &Lens, extent: [f64; 2]) -> Result<View> {
    let half = extent.map(|side| side / 2.);
    lens.view(half.map(|side| -side), half)
        .context("view volume exceeds native coordinates")
}

/// A plane that the camera can see. `scale` is how many pixels a unit of the
/// scene takes.
fn plane_in_view(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    lens: (Lens, f64),
    view: View,
) -> Result<Option<PlaneInView>> {
    let held = ctx
        .sample
        .plane_pose(node)
        .with_context(|| ctx.error(node, "sample plane pose"))?;
    let pose = pose(held.translation, held.rotation);
    view.of(&pose)
        .map_err(|_| anyhow!("plane exceeds native coordinates"))
        .with_context(|| ctx.error(node, "bound plane artwork"))?
        .map(|seen| {
            PlaneInView::new(lens, view, pose, &seen)
                .with_context(|| ctx.error(node, "prepare plane artwork"))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use crate::render::ncf::testing::*;
    use crate::render::ncf::{ArtworkPatch, Kept, Scene};
    use crate::{graphics::SampleTime, project::FrameRate};
    use anyhow::Result;
    use nothing_format::{fonts::FontBindings, ncf::NcfDocument};
    use std::sync::Arc;

    #[test]
    fn small_marks_stay_sharp_on_a_plane_that_goes_to_the_horizon() -> Result<()> {
        let folder = tempfile::tempdir()?;
        std::fs::write(
            folder.path().join("arithmetic.ttf"),
            include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            folder.path().join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let document = NcfDocument::parse(
            folder.path().join("bounds.nothing"),
            r##"<scene width="256" height="144" frame-rate="24" camera="view" background="#202830FF">
                <camera id="view" projection="perspective" position-x="0" position-y="0"
                        position-z="0" focal-length-mm="36" sensor-width-mm="36" clip-near="4">
                    <animate attributeName="position-x" fill="freeze">
                        <key frame="0" value="0" ease="linear"/>
                        <key frame="1" value="512"/>
                    </animate>
                </camera>
                <plane translate-z="-256" rotate-y="80">
                    <shape translate-y="-15">
                        <rect width="32" height="12"/>
                        <fill><paint><solid color="#FF0000FF"/></paint></fill>
                    </shape>
                    <shape>
                        <text x="0" y="24" font-size="20" line-height="2"
                              font-family="NCF Arithmetic">A</text>
                        <fill><paint><solid color="#00FF00FF"/></paint></fill>
                    </shape>
                </plane>
                <plane translate-z="-128">
                    <shape>
                        <rect width="6" height="6"/>
                        <fill><paint><solid color="#0000FFFF"/></paint></fill>
                    </shape>
                    <shape>
                        <text x="20" y="4" font-size="8" line-height="1"
                              font-family="NCF Arithmetic">A</text>
                        <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                    </shape>
                </plane>
            </scene>"##
                .into(),
        )?;
        let scene = super::super::Scene::prepare(
            Arc::new(document),
            Arc::new(FontBindings::load(folder.path(), &mut |_| {})?),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;

        let render = |frame| {
            scene.paint_frame(
                [256, 144],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )
        };
        let opening = render(0)?;
        let pixel = |x: usize, y: usize| {
            let start = 4 * (y * 256 + x);
            &opening.rgba[start..start + 4]
        };
        // At 80 degrees both marks still cover whole pixels in their own color.
        assert_eq!(pixel(128, 57), [255, 0, 0, 255]);
        assert_eq!(pixel(129, 90), [0, 255, 0, 255]);
        assert_eq!(pixel(128, 72), [0, 0, 255, 255]);
        // The glyph is 12 units wide, and its far end is farther away.
        let turned = 80_f64.to_radians();
        let wide = 256. * 12. * turned.cos() / (256. + 12. * turned.sin());
        let green = (120..140).map(|x| f64::from(pixel(x, 90)[1]) - 40.);
        let shown = green.sum::<f64>() / (255. - 40.);
        assert!((shown - wide).abs() < 0.01, "{shown} of {wide} pixels");
        assert!(
            render(1)?
                .rgba
                .chunks_exact(4)
                .all(|pixel| pixel == [32, 40, 48, 255])
        );
        Ok(())
    }

    #[test]
    fn cancelling_group_translations_preserve_small_plane_marks() -> Result<()> {
        let render = |content: &str| {
            let document = NcfDocument::parse(
                "plane-bounds.nothing",
                format!(
                    r#"<scene width="88" height="88" camera="view">
                        <camera id="view" projection="perspective" position-x="0" position-y="0"
                                position-z="0" focal-length-mm="36" sensor-width-mm="36"/>
                        <plane translate-z="-88">{content}</plane>
                    </scene>"#
                ),
            )?;
            super::super::Scene::prepare(
                Arc::new(document),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?
            .paint_frame(
                [88, 88],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )
        };
        for (name, rect) in [
            ("collapsed", r#"<rect width="2" height="20"/>"#),
            (
                "rounded inward",
                r#"<rect width="8.125" height="20" anchor-u="0" offset-x="2.125"/>"#,
            ),
        ] {
            let mark = format!(
                r##"<shape>{rect}<fill><paint><solid color="#FF0000FF"/></paint></fill></shape>"##
            );
            // The opposing translations preserve the flat control's position,
            // but mapping an intermediate f32 rectangle rounds its edges.
            let nested = format!(
                r#"<group translate-x="67108864">
                    <group translate-x="-67108864">{mark}</group>
                </group>"#
            );
            let control = render(&mark)?;
            let nested = render(&nested)?;
            assert!(
                control
                    .rgba
                    .chunks_exact(4)
                    .any(|p| p[0] >= 128 && p[1] == 0 && p[2] == 0 && p[3] >= 128),
                "{name} control mark should be visible"
            );
            let differences = control
                .rgba
                .chunks_exact(4)
                .zip(nested.rgba.chunks_exact(4))
                .filter(|(expected, actual)| expected != actual)
                .count();
            assert_eq!(differences, 0, "{name} bounds changed mark pixels");
        }
        Ok(())
    }

    #[test]
    fn perspective_focus_tracks_preserve_framing_and_swap_sharp_stripes() -> Result<()> {
        let scene = source(
            r##"<scene width="120" height="60" frame-rate="24" camera="shot"
                       meters-per-unit="0.001" background="#000000FF">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36" f-stop="1" focus-distance="100">
                <animate attributeName="focus-distance" fill="freeze">
                  <key frame="0" value="100" ease="linear"/>
                  <key frame="24" value="200"/>
                </animate>
              </camera>
              <plane translate-x="-20" translate-z="-100">
                <shape>
                  <rect width="3" height="30"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-x="40" translate-z="-200">
                <shape>
                  <rect width="6" height="60"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let kept = Kept::default();
        let draw = |frame| {
            scene.paint_frame(
                [120, 60],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &kept,
                None,
            )
        };
        let far = draw(24)?;
        let near = draw(0)?;
        let midpoint = draw(12)?;
        assert!(pixel(&near, 36, 30)[0] > 245);
        assert!(pixel(&far, 84, 30)[0] > 245);
        assert!(pixel(&near, 84, 30)[0] < 225);
        assert!(pixel(&far, 36, 30)[0] < 225);
        assert_eq!(pixel(&near, 39, 30), [0, 0, 0, 255]);
        assert_eq!(pixel(&far, 87, 30), [0, 0, 0, 255]);
        assert!(pixel(&midpoint, 39, 30)[0] > 0);
        assert!(pixel(&midpoint, 82, 30)[0] > 0);
        assert_eq!(scene.static_prefix(), 0);
        assert_eq!(scene.held_prefix(&ArtworkPatch::default()), 0);
        assert_eq!(draw(24)?.rgba, far.rgba);
        Ok(())
    }

    #[test]
    fn perspective_planes_clip_and_exchange_visibility_across_the_picture() -> Result<()> {
        let scene = source(
            r##"<scene width="80" height="40" camera="shot" background="#000000FF">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"
                      clip-near="10" clip-far="24"/>
              <plane translate-z="-20">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#0000FFFF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-z="-20" rotate-y="45">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-z="-7">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#00FF00FF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [80, 40],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 12, 20), [255, 0, 0, 255]);
        assert_eq!(pixel(&raster, 62, 20), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn perspective_finite_artwork_stays_sharp_on_a_plane_extending_to_the_horizon() -> Result<()> {
        let scene = source(
            r##"<scene width="600" height="600" camera="shot">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"
                      focus-distance="1000" f-stop="4"/>
              <plane translate-z="-1000" rotate-y="80">
                <shape>
                  <rect width="240" height="2"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [600, 600],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert!(pixel(&raster, 300, 299)[3] > 100);
        assert_eq!(pixel(&raster, 300, 297)[3], 0);
        Ok(())
    }

    #[test]
    fn perspective_backdrop_preserves_paint_outside_the_camera_viewport() -> Result<()> {
        let render = |camera_x| {
            source(&format!(
                r##"<scene width="64" height="32" camera="shot">
                  <camera id="shot" projection="perspective"
                          position-x="{camera_x}" position-y="0" position-z="0"
                          focal-length-mm="36" sensor-width-mm="36"/>
                  <plane translate-z="-64">
                    <shape>
                      <rect anchor-u="0" anchor-v="0" offset-x="-16" offset-y="-20" width="14" height="40"/>
                      <fill><paint><solid color="#FF0000FF"/></paint></fill>
                    </shape>
                    <group scale-x="2">
                      <shape><rect anchor-u="0" anchor-v="0" offset-y="-15" width="16" height="30"/>
                        <backdrop-filter><blur sigma="2"/></backdrop-filter>
                      </shape>
                    </group>
                  </plane>
                </scene>"##,
            ))?
            .paint_frame(
                [64, 32],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )
        };
        let centered = pixel(&render(0)?, 32, 16);
        let edge = pixel(&render(32)?, 0, 16);
        assert!(centered[3] > 16);
        assert_eq!(edge, centered);
        Ok(())
    }

    #[test]
    fn referenced_perspective_scene_resolves_the_cut_at_its_in_point() -> Result<()> {
        let folder = tempfile::tempdir()?;
        std::fs::write(
            folder.path().join("child.nothing"),
            r##"<scene width="16" height="8" frame-rate="24" camera="first" background="#00FF00FF">
              <animate attributeName="camera" fill="freeze">
                <key frame="0" value="first" ease="hold"/>
                <key frame="12" value="second"/>
              </animate>
              <camera id="first" projection="perspective" position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"/>
              <camera id="second" projection="perspective" position-x="4" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"/>
              <plane translate-z="-16">
                <shape>
                  <rect width="4" height="4"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let parent = NcfDocument::parse(
            folder.path().join("parent.nothing"),
            r##"<scene width="24" height="16" frame-rate="24" background="#0000FFFF">
              <sequence href="child.nothing" begin="0f" dur="1f" source-start="0.5s"
                        translate-x="4" translate-y="4"/>
            </scene>"##
                .to_owned(),
        )?;
        let scene = Scene::prepare(
            Arc::new(parent),
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let picture = scene.paint_frame(
            [24, 16],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert!(pixel(&picture, 8, 8)[0] > 225);
        assert_eq!(pixel(&picture, 12, 8), [0, 255, 0, 255]);
        assert_eq!(pixel(&picture, 3, 4), [0, 0, 255, 255]);
        assert_eq!(pixel(&picture, 20, 4), [0, 0, 255, 255]);
        Ok(())
    }
}
