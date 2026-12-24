//! Blurs and shadows that a scene asks for.
use super::{Element, child, elements, geometry, moment::Moment, outline::Region};
use anyhow::{Context, Result, bail};
use nothing_format::ncf;
use nothing_picture::{Behind, BoxShadow, Effect, Shadow};

/// The steps of a source filter that change anything.
pub(super) fn effects(ctx: &Moment<'_>, filter: Element<'_, '_>) -> Result<Vec<Effect>> {
    let mut effects = Vec::new();
    for node in elements(filter) {
        let sigma = ctx.scalar(node, "sigma", 0.)?;
        let step = || -> Result<_> {
            Ok(match node.tag_name().name() {
                "blur" => (sigma != 0.).then_some(Effect::Blur { sigma }),
                "drop-shadow" => shadow(ctx, node, sigma)?.map(Effect::DropShadow),
                "inner-shadow" => shadow(ctx, node, sigma)?.map(Effect::InnerShadow),
                name => bail!("unsupported source filter {name}"),
            })
        };
        effects.extend(step().with_context(|| ncf::location(ctx.file.doc.path(), node))?);
    }
    Ok(effects)
}

/// What the camera in use makes of the finished image of its scene.
pub(super) fn of_camera(ctx: &Moment<'_>, scene: Element<'_, '_>) -> Result<Vec<Effect>> {
    let camera = ctx.sample.selected_camera(scene)?;
    match camera.and_then(|camera| child(camera, "filter")) {
        Some(filter) => effects(ctx, filter),
        None => Ok(Vec::new()),
    }
}

/// A sampled shadow, unless its color can't be seen.
fn shadow(ctx: &Moment<'_>, node: Element<'_, '_>, sigma: f32) -> Result<Option<Shadow>> {
    let shadow = Shadow {
        sigma,
        offset: [ctx.scalar(node, "dx", 0.)?, ctx.scalar(node, "dy", 0.)?],
        color: ctx.color(node, "color")?,
    };
    Ok((shadow.color.alpha != 0.).then_some(shadow))
}

/// How an owner softens what is below it, if it does now. Only a shape has a
/// region of its own to stay within.
pub(super) fn behind(
    ctx: &Moment<'_>,
    adjustment: Element<'_, '_>,
    within: Option<&Region>,
) -> Result<Option<Behind>> {
    let sigma = backdrop_sigma(ctx, adjustment)?;
    if sigma == 0. || within.is_some_and(|region| region.path.is_empty()) {
        return Ok(None);
    }
    Ok(Some(Behind {
        sigma,
        within: within.map(Region::outline),
    }))
}

pub(super) fn backdrop_sigma(ctx: &Moment<'_>, adjustment: Element<'_, '_>) -> Result<f32> {
    let blur = child(adjustment, "blur").context("backdrop-filter needs a blur")?;
    ctx.scalar(blur, "sigma", 0.)
}

/// The outer or the inset shadows of a box, in file order.
pub(super) fn box_shadows(
    ctx: &Moment<'_>,
    owner: Element<'_, '_>,
    rect: Element<'_, '_>,
    geometry: &geometry::Geometry<'_, '_>,
    inset: bool,
) -> Result<Vec<BoxShadow>> {
    let mut shadows = Vec::new();
    for node in elements(owner).filter(|node| node.has_tag_name("box-shadow")) {
        let inside = ctx
            .sample
            .discrete(node, "inset", "false", |raw| Ok(raw.parse::<bool>()?))?;
        if inside != inset || geometry.region.path.is_empty() {
            continue;
        }
        let (bounds, corners) = geometry::rectangle(ctx, rect)?;
        let sigma = ctx.scalar(node, "sigma", 0.)?;
        let Some(shadow) = shadow(ctx, node, sigma)? else {
            continue;
        };
        let spread = ctx.scalar(node, "spread", 0.)? * if inset { -1. } else { 1. };
        let caster = bounds.with_outset((spread, spread));
        let radii = corners.map(|r| if r == 0. { 0. } else { (r + spread).max(0.) });
        shadows.push(BoxShadow {
            edge: geometry.region.outline(),
            caster: (!caster.is_empty())
                .then(|| geometry::rounded_box(caster, geometry::fit_radii(caster, radii))),
            shadow,
            inset,
        });
    }
    Ok(shadows)
}

#[cfg(test)]
mod tests {
    use super::super::{Scene, testing::*};
    use super::*;
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;
    use nothing_format::ncf::NcfDocument;
    use std::{path::PathBuf, sync::Arc};

    #[test]
    fn pass_through_source_filter_isolates_before_its_blur_animates() -> Result<()> {
        let scene = fixture("conformance/blending/source-filter.nothing", &[])?;
        for frame in [0, 1, 4, 0] {
            let raster = scene.paint_frame(
                [64, 32],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )?;
            if frame == 0 {
                assert_eq!(pixel(&raster, 16, 4), [0, 0, 0, 255]);
                assert_eq!(pixel(&raster, 48, 4), [255, 255, 0, 255]);
            }
            assert_eq!(pixel(&raster, 31, 0), [0, 0, 255, 255]);
            assert_eq!(pixel(&raster, 32, 0), [255; 4]);
            let [r, g, b, a] = pixel(&raster, 16, 20);
            assert!(
                r > 200 && r == g && b < 55 && a == 255,
                "{frame}: {r}, {g}, {b}, {a}"
            );
            let edge = pixel(&raster, 16, 13);
            if frame == 0 {
                assert_eq!(edge, [0, 0, 255, 255]);
            } else {
                assert!(edge[0] > 0 && edge[2] < 255, "{frame}: {edge:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_step_that_is_not_supported_is_never_left_out() -> Result<()> {
        let shader = r#"<shader href="look.wgsl"/>"#;
        let look = "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }";
        for (at, camera, group) in [("2:45 <shader>", shader, ""), ("4:29 <shader>", "", shader)] {
            let scene = format!(
                r##"<scene width="8" height="8" frame-rate="24" camera="view">
                  <camera id="view"><filter>{camera}</filter></camera>
                  <group><shape><rect width="8" height="8"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
                    <filter>{group}<blur/></filter></group>
                </scene>"##
            );
            let scene = files(&[("main.nothing", &scene), ("look.wgsl", look)])?;
            let error = format!("{:#}", scene.paint_own_size(0).err().unwrap());
            assert!(error.contains(at) && error.contains("supported"), "{error}");
        }
        Ok(())
    }

    const DOT: &str = r##"<shape translate-x="32" translate-y="24"><rect width="8" height="6"/>
      <fill><paint><solid color="#E08030FF"/></paint></fill></shape>"##;

    /// Its lengths are units of the frame, however close the camera is. So it
    /// looks like the same steps on a group around everything.
    #[test]
    fn a_camera_changes_the_finished_picture() -> Result<()> {
        let steps = r##"<filter><drop-shadow dx="-7" dy="5" sigma="0.8" color="#2030A0FF"/>
          <blur sigma="0"><animate attributeName="sigma" fill="freeze">
            <key frame="0" value="0" ease="linear"/><key frame="4" value="3"/></animate></blur></filter>"##;
        let scene = |camera: &str, inside: &str| {
            source(&format!(
                r#"<scene width="64" height="48" frame-rate="24" {camera}>{inside}</scene>"#
            ))
        };
        let close = scene(
            r#"camera="close""#,
            &format!(
                r#"<animate attributeName="camera" fill="freeze">
                  <key frame="0" value="close" ease="hold"/><key frame="6" value="wide"/></animate>
                <camera id="close" zoom="2">{steps}</camera><camera id="wide"/>{DOT}"#
            ),
        )?;
        let twice = format!(
            r#"<group>{steps}<group scale-x="2" scale-y="2" pivot-x="32" pivot-y="24">{DOT}</group></group>"#
        );
        let around = scene("", &twice)?;
        for frame in [0, 2, 5] {
            let [close, around] = [&close, &around].map(|scene| scene.paint_own_size(frame));
            assert!(close?.rgba == around?.rgba, "{frame}");
        }
        // The other camera has no steps.
        let plain = scene("", DOT)?.paint_own_size(6)?;
        assert!(close.paint_own_size(6)?.rgba == plain.rgba);
        Ok(())
    }

    /// Also when it looks at planes. It has its own clock, and its colors go on
    /// past its edges.
    #[test]
    fn the_camera_of_a_placed_scene_changes_only_that() -> Result<()> {
        let child = r##"<scene width="64" height="48" frame-rate="24" camera="shot" background="#408040FF">
          <camera id="shot" projection="perspective" position-x="0" position-y="0" position-z="0"
              focal-length-mm="36" sensor-width-mm="36">
            <filter><blur sigma="0"><animate attributeName="sigma" fill="freeze">
              <key frame="0" value="0" ease="hold"/><key frame="12" value="3"/></animate></blur></filter>
          </camera>
          <plane translate-z="-64"><shape><rect width="8" height="6"/>
            <fill><paint><solid color="#E08030FF"/></paint></fill></shape></plane>
        </scene>"##;
        let flat = format!(
            r##"<scene width="64" height="48"><group>
              <shape><rect width="400" height="400"/>
                <fill><paint><solid color="#408040FF"/></paint></fill></shape>{DOT}
              <filter><blur sigma="3"/></filter></group></scene>"##
        );
        let place = |child: &str| {
            let parent = r##"<scene width="96" height="80" frame-rate="24" background="#FFFFFFFF">
              <sequence href="./child.nothing" begin="0f" dur="2f" source-start="0.5s"
                  translate-x="16" translate-y="16" rotate="30"/></scene>"##;
            files(&[("main.nothing", parent), ("child.nothing", child)])?.paint_own_size(0)
        };
        let [seen, flat] = [place(child)?, place(&flat)?];
        let far = seen.rgba.iter().zip(&flat.rgba);
        let far = far.map(|(one, other)| one.abs_diff(*other)).max();
        assert!(far <= Some(2), "{far:?}");
        Ok(())
    }

    #[test]
    fn source_filters_feed_forward_before_mask_and_opacity() -> Result<()> {
        let scene = source(
            r##"<scene width="96" height="44">
          <shape opacity="0.5">
            <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
            <fill><paint><solid color="#55E0B8FF"/></paint></fill>
            <filter>
              <drop-shadow dx="18" color="#FF0000FF"/>
              <drop-shadow dx="24" color="#0000FFFF"/>
            </filter>
            <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="44" offset-y="16" width="12" height="12"/></shape></mask>
          </shape>
        </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [96, 44],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        for (x, color) in [(46, [1, 0, 0]), (54, [0, 0, 1])] {
            let [r, g, b, a] = pixel(&raster, x, 20);
            assert!(a.abs_diff(128) <= 1, "{x}: {a}");
            assert_eq!([r, g, b], color.map(|v| v * a));
        }
        for x in [25, 40, 66] {
            assert_eq!(pixel(&raster, x, 20), [0; 4]);
        }
        Ok(())
    }

    #[test]
    fn inner_shadow_preserves_translucent_alpha_and_tints_in_linear_srgb() -> Result<()> {
        let scene = source(
            r##"<scene width="40" height="24"><shape>
          <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="32" height="16"/>
          <fill><paint><solid color="#FFFFFF80"/></paint></fill>
          <filter><inner-shadow dx="6" color="#000000FF"/></filter>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [40, 24],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 6, 12), [0, 0, 0, 128]);
        let [r, g, b, a] = pixel(&raster, 20, 12);
        assert_eq!([g, b, a], [r, r, 128]);
        assert!(r.abs_diff(94) <= 2, "linear sRGB result was {r}");
        assert_eq!(pixel(&raster, 37, 12), [0; 4]);
        Ok(())
    }

    #[test]
    fn rectangle_shadows_have_independent_casters_and_inset_coverage() -> Result<()> {
        let scene = source(
            r##"<scene width="96" height="44"><shape>
          <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
          <box-shadow dx="18" color="#FF0000FF"/>
          <box-shadow dx="24" color="#0000FFFF"/>
          <box-shadow inset="true" spread="2" color="#00FF00FF"/>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [96, 44],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        for (x, expected) in [
            (21, [0, 255, 0, 255]),
            (25, [0; 4]),
            (40, [255, 0, 0, 255]),
            (46, [0, 0, 255, 255]),
            (66, [0; 4]),
        ] {
            assert_eq!(pixel(&raster, x, 20), expected, "{x}");
        }
        Ok(())
    }

    #[test]
    fn clipped_backdrop_reads_beyond_the_mesh_and_gates_blur_and_fill_once() -> Result<()> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/clips/window.nothing");
        let render = |owner: &str, frame| -> Result<Vec<u8>> {
            let xml = format!(
                r##"<scene width="40" height="24" frame-rate="24" background="#000000FF">
                    <shape>
                      <animate attributeName="translate-x" fill="freeze">
                        <key frame="0" value="30" ease="hold"/><key frame="1" value="18"/>
                      </animate>
                      <rect width="2" height="24" anchor-u="0" anchor-v="0"/>
                      <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                    </shape>
                    <mesh id="pane" opacity="0" href="half.png" x="10" y="2"
                      points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/>
                    {owner}
                </scene>"##
            );
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(&path, xml)?),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            Ok(scene.paint_own_size(frame)?.rgba)
        };
        let lens = r##"<rect width="40" height="24" anchor-u="0" anchor-v="0"/>
            <backdrop-filter><blur sigma="2"/></backdrop-filter>
            <fill><paint><solid color="#FF000080"/></paint></fill>"##;
        let clip = "<clip by='pane'/>";
        let mask = r##"<mask type="alpha"><shape>
            <rect width="40" height="24" anchor-u="0" anchor-v="0"/>
            <fill><paint><solid color="#FFFFFF80"/></paint></fill>
        </shape></mask>"##;
        let direct = format!("<shape>{clip}{lens}</shape>");
        let through = format!("<group>{clip}<shape>{lens}</shape></group>");
        let masked = format!("<shape opacity='0.5'>{clip}{mask}{lens}</shape>");
        for frame in [0, 1] {
            let plain = render("", frame)?;
            let all = render(&format!("<shape>{lens}</shape>"), frame)?;
            let pane = render(&direct, frame)?;
            let faded = render(&masked, frame)?;
            assert!(pane == render(&through, frame)?);
            // At frame 0 the white stripe lies entirely outside the pane.
            // The green at x=29 can only come from the blur sampling across it.
            let offset = |x: usize| 4 * (12 * 40 + x);
            if frame == 0 {
                assert!(pane[offset(29) + 1] > 0);
            }
            for (x, alpha) in [
                (8, 0.),
                (15, 1.),
                (18, 1.),
                (25, 128. / 255.),
                (29, 128. / 255.),
                (31, 0.),
            ] {
                for (actual, weight) in [(&pane, alpha), (&faded, alpha * 0.5 * 128. / 255.)] {
                    for i in offset(x)..offset(x) + 4 {
                        let expected =
                            f64::from(plain[i]) * (1. - weight) + f64::from(all[i]) * weight;
                        assert!(
                            (f64::from(actual[i]) - expected).abs() <= 2.,
                            "frame {frame}, x={x}, weight={weight}, expected {expected}, got {}",
                            actual[i]
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn backdrop_clamps_at_a_rotated_references_own_viewport() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let child = folder.path().join("window.nothing");
        std::fs::write(
            &child,
            r##"<scene width="24" height="20" background="#FFFFFF80">
              <shape><rect anchor-u="0" anchor-v="0" width="24" height="20"/>
                <backdrop-filter><blur sigma="4"/></backdrop-filter>
              </shape>
            </scene>"##,
        )?;
        let document = Arc::new(NcfDocument::parse(
            folder.path().join("master.nothing"),
            r#"<scene width="64" height="64" frame-rate="24">
              <sequence href="window.nothing" begin="0f" dur="1f" source-start="0s"
                        rotate="45" translate-x="30" translate-y="10"/>
            </scene>"#
                .to_owned(),
        )?);
        let scene = Scene::prepare(
            document,
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let raster = scene.paint_frame(
            [64, 64],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        // A constant translucent plate stays constant, including pixels one
        // unit in from its scene edge after the placement rotates it.
        assert_eq!(pixel(&raster, 29, 13), [128; 4]);
        assert_eq!(pixel(&raster, 16, 10), [0; 4]);
        Ok(())
    }

    #[test]
    fn backdrop_kernel_follows_rotation_and_shear() -> Result<()> {
        let render = |transform| {
            source(&format!(
                r##"<scene width="64" height="64" background="#000000FF">
                  <shape><rect anchor-u="0" anchor-v="0" offset-x="30" offset-y="30" width="4" height="4"/>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                  </shape>
                  <shape pivot-x="32" pivot-y="32" {transform}>
                    <rect anchor-u="0" anchor-v="0" width="64" height="64"/>
                    <backdrop-filter><blur sigma="3"/></backdrop-filter>
                  </shape>
                </scene>"##,
            ))?
            .paint_frame(
                [64, 64],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )
        };
        let rotated = render(r#"scale-x="3" rotate="90""#)?;
        assert!(pixel(&rotated, 31, 39)[0] > 2 * pixel(&rotated, 39, 31)[0]);

        let sheared = render(r#"skew-x="45""#)?;
        assert!(pixel(&sheared, 36, 36)[0] > 2 * pixel(&sheared, 27, 36)[0]);
        Ok(())
    }
}
