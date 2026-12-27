//! Describes one scene at one moment as a picture. Every mistake that shows in
//! a frame is reported from here.
mod first;
mod still;
mod walk;

pub(super) use first::FirstParts;
pub(super) use still::{Restless, StillShapes};
pub(super) use walk::children;
#[cfg(feature = "host-audio")]
pub(super) use walk::{mask_region, masked};

use super::{
    Element, Kept, Scene, attach, elements,
    file::SceneFile,
    filter, fit, fonts, is_drawable,
    moment::{Moment, Shaders},
    patch::ArtworkPatch,
    pixel_grid::PixelGrid,
    space, view_box,
};
use crate::{
    MAX_SURFACE_DIMENSION, graphics::SampleTime, project::FrameRate,
    render_snapshot::RenderViewport,
};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::{self, ExactTime};
use nothing_picture::{Color, Content, Items, Kind, Picture, Shared};
use std::sync::Arc;

/// How a scene is shown.
#[derive(Clone, Copy)]
pub(in crate::render) struct Shown {
    pub(in crate::render) viewport: RenderViewport,
    /// It is all that the output shows, and fills it.
    pub(in crate::render) standalone: bool,
    pub(in crate::render) time: SampleTime,
    pub(in crate::render) fps: FrameRate,
    /// Whether the shaders that it links may run.
    pub(in crate::render) shaders: bool,
}

impl Scene {
    /// Everything a frame shows.
    pub(in crate::render) fn describe(
        &self,
        shown: Shown,
        kept: &Kept,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Picture> {
        let first = first::Key::new(self, &shown, pose);
        let Shown {
            viewport,
            standalone,
            time,
            fps,
            shaders,
        } = shown;
        let time = time.exact_seconds(fps);
        let inherited = viewport.authored.map(f64::from);
        let authored = self.file.viewport.unwrap_or(inherited);
        let size = self.raster_size(viewport, standalone, authored)?;
        let scale =
            if viewport.raster.fit || (standalone && size != authored.map(|n| n.ceil() as u32)) {
                let scale = [0, 1].map(|axis| f64::from(size[axis]) / authored[axis]);
                ensure!(
                    fit(scale),
                    "viewport scale exceeds the native transform range"
                );
                scale
            } else {
                [1.; 2]
            };
        let scene = Placed {
            file: &self.file,
            fonts: &self.fonts,
            time: &time,
            viewport: authored,
            inputs: &self.inputs,
            saved: None,
            pose,
            kept,
            shaders: if shaders {
                Shaders::Run
            } else {
                Shaders::Refused
            },
            first,
        }
        .describe(PixelGrid::new(size, scale));
        let fallbacks = self.fonts.check_frozen_fallbacks();
        let scene = scene?;
        fallbacks?;
        Ok(Picture { size, scale, scene })
    }

    fn raster_size(
        &self,
        viewport: RenderViewport,
        standalone: bool,
        authored: [f64; 2],
    ) -> Result<[u32; 2]> {
        if standalone {
            return Ok(viewport.raster.size);
        }
        let scale = viewport.raster.scale(viewport.authored);
        let extent = if viewport.raster.fit {
            let scaled: [f64; 2] = std::array::from_fn(|axis| authored[axis] * scale[axis]);
            // A placed scene may extend past its enclosing output. Keep
            // its complete independent raster within the device limit.
            let reduction = (scaled[0].max(scaled[1]) / f64::from(MAX_SURFACE_DIMENSION)).max(1.);
            scaled.map(|side| (side / reduction).round().max(1.))
        } else {
            authored.map(f64::ceil)
        };
        ensure!(
            extent
                .iter()
                .all(|&n| n <= f64::from(MAX_SURFACE_DIMENSION)),
            "{}: NCF canvas exceeds native surface limits",
            self.file.doc.path().display(),
        );
        Ok(extent.map(|n| n as u32))
    }
}

/// A scene file with everything that is the same for all that stands in it.
struct Placed<'a> {
    file: &'a Arc<SceneFile>,
    fonts: &'a Arc<fonts::FontEnvironment>,
    time: &'a ExactTime,
    viewport: [f64; 2],
    inputs: &'a [String],
    saved: Option<&'a str>,
    pose: Option<&'a ArtworkPatch>,
    kept: &'a Kept,
    shaders: Shaders,
    /// What the next frames show again, if they do.
    first: Option<first::Key>,
}

impl Placed<'_> {
    fn describe(self, mut pixels: PixelGrid) -> Result<nothing_picture::Scene> {
        let file = self.file;
        let xml = file.xml();
        let frame = file
            .rig
            .as_ref()
            .map(|rig| rig.frame(xml, self.inputs, self.saved))
            .transpose()?;
        let root = xml.root_element();
        let edges = view_box(self.viewport)?;
        let host = attach::Host::scene(edges);
        let ctx = Moment {
            rig: frame.as_ref(),
            inputs: self.inputs,
            pose: self.pose,
            kept: Some(self.kept),
            shaders: self.shaders,
            ..Moment::asked(file, self.fonts, Some(self.time), self.viewport, &host)
        };
        pixels.clip(&edges);
        let effects = filter::of_camera(&ctx, root)?;
        pixels.reach(&effects, Some(&edges));
        let (background, content) = if file.spatial {
            let (background, space) = space::describe(&ctx, root, &pixels)?;
            (background, Content::Space(space))
        } else {
            let background = background(&ctx, root)?;
            let view = ctx.camera_view(root)?;
            pixels.stand(&view);
            let items = match self.first {
                Some(first) => with_first(&ctx, root, self.kept, first, pixels)?,
                None => {
                    let mut items = Items::default();
                    items.reserve(file.names.drawables);
                    children(&ctx, items, root, pixels)?
                }
            };
            (background, Content::Flat { view, items })
        };
        Ok(nothing_picture::Scene {
            extent: self.viewport,
            background,
            content,
            effects,
        })
    }
}

/// Everything that stands in a scene whose first part is kept. An edit in
/// progress changes only what comes after that part.
fn with_first(
    ctx: &Moment<'_>,
    root: Element<'_, '_>,
    kept: &Kept,
    key: first::Key,
    pixels: PixelGrid,
) -> Result<Items> {
    let drawables = || elements(root).filter(|&node| is_drawable(node));
    let count = key.part.elements;
    let (time, fps) = key.part.moment();
    let mut items = kept.first_parts.get(key, || {
        let time = time.exact_seconds(fps);
        let ctx = Moment {
            pose: None,
            ..ctx.mapped(&time)
        };
        let nodes = drawables().take(count);
        let items = walk::siblings(&ctx, Items::default(), nodes, pixels.clone())?;
        // A missing glyph is noted only while it is described.
        ctx.fonts.check_frozen_fallbacks()?;
        Ok(items)
    })?;
    items.reserve(ctx.file.names.drawables);
    walk::siblings(ctx, items, drawables().skip(count), pixels)
}

pub(super) fn background(ctx: &Moment<'_>, scene: Element<'_, '_>) -> Result<Option<Color>> {
    let color = ctx.color(scene, "background")?;
    Ok((color.alpha > 0.).then_some(color))
}

/// What a placed film or scene shows at a moment of its own.
fn placed(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    href: &str,
    source: &ExactTime,
    pixels: &PixelGrid,
) -> Result<Option<Kind>> {
    let kept = ctx.kept.expect("describing keeps a decoder");
    let Some(file) = ctx.file.references.get(href) else {
        let footage = ctx
            .file
            .media
            .get(href)
            .with_context(|| ctx.error(node, "missing prepared sequence source"))?;
        let frame = footage.sample(&mut kept.footage.borrow_mut(), source)?;
        return Ok(frame.map(Kind::Footage));
    };
    let viewport = file.viewport.unwrap_or(ctx.viewport);
    let scene = Placed {
        file,
        fonts: ctx.fonts,
        time: source,
        viewport,
        inputs: ctx.inputs,
        saved: ncf::motion::Sample::saved_inputs(node),
        pose: ctx.pose,
        kept,
        shaders: ctx.shaders,
        first: None,
    };
    let scene = scene.describe(pixels.clone())?;
    Ok(Some(Kind::Scene(Shared::new(scene))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ncf::testing::*;
    use nothing_picture::{Fill, Item};

    /// All that stands in a flat scene, with what stands in its groups.
    fn everything(scene: &nothing_picture::Scene) -> impl Iterator<Item = &Item> {
        let Content::Flat { items, .. } = &scene.content else {
            unreachable!("the scene is flat");
        };
        items.iter().deep()
    }

    #[test]
    fn a_camera_that_moves_sideways_changes_nothing_but_the_view() -> Result<()> {
        let scene = files(&[
            (
                "main.nothing",
                r##"<scene width="80" height="40" camera="shot" frame-rate="24">
                  <camera id="shot" center-x="40" center-y="20">
                    <animate attributeName="center-x" fill="freeze">
                      <key frame="0" value="40" ease="linear"/><key frame="12" value="47.3"/>
                    </animate>
                  </camera>
                  <group opacity="0.5" rotate="10">
                    <mask type="alpha"><shape><rect width="60" height="30"/>
                      <fill><paint><solid color="#FFFFFF80"/></paint></fill></shape></mask>
                    <shape><path d="M5 30C20 5 40 5 60 30"/><stroke stroke-width="6">
                      <brush type="stretch" href="./bar.svg"/>
                      <paint><solid color="#204060FF"/></paint></stroke></shape>
                  </group>
                  <sequence href="./dot.nothing" begin="0s" dur="1s" source-start="0s"/>
                </scene>"##,
            ),
            (
                "dot.nothing",
                r##"<scene width="20" height="20"><shape><rect width="9" height="9"/>
                  <fill><paint><solid color="#A03010FF"/></paint></fill></shape></scene>"##,
            ),
            (
                "bar.svg",
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
                  <path d="M0 0H100V20H0Z"/></svg>"#,
            ),
        ])?;
        let [first, moved] = [0, 12].map(|frame| scene.describe_frame([80, 40], frame));
        let [first, moved] = [first?, moved?].map(|picture| match picture.scene.content {
            Content::Flat { view, items } => (view, items),
            Content::Space(_) => unreachable!("the scene is flat"),
        });
        assert!(first.0 != moved.0, "the view");
        assert!(first.1 == moved.1, "what stands in the scene");
        Ok(())
    }

    #[test]
    fn planes_stay_as_they_are_while_the_camera_moves() -> Result<()> {
        // Two planes that cross, with things whose detail depends on how near
        // they are.
        let scene = files(&[
            (
                "main.nothing",
                r##"<scene width="160" height="90" camera="shot" frame-rate="24">
                  <camera id="shot" projection="perspective" position-x="0" position-y="0"
                      position-z="0" focal-length-mm="36" sensor-width-mm="36">
                    <animate attributeName="position-x" fill="freeze">
                      <key frame="0" value="-7" ease="linear"/><key frame="12" value="9.3"/>
                    </animate>
                    <animate attributeName="position-z" fill="freeze">
                      <key frame="0" value="20" ease="linear"/><key frame="12" value="40"/>
                    </animate>
                  </camera>
                  <plane translate-z="-100" rotate-y="50">
                    <shape><path d="M-40 0C-20 -25 0 25 40 0"/><stroke stroke-width="14">
                      <brush type="stretch" href="./bar.svg"/>
                      <paint><solid color="#204060FF"/></paint></stroke></shape>
                  </plane>
                  <plane translate-z="-100" rotate-y="-50">
                    <shape><rect width="70" height="30"/>
                      <fill><paint><image href="./bar.svg"/></paint></fill></shape>
                  </plane>
                </scene>"##,
            ),
            (
                "bar.svg",
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
                  <path d="M0 0H100L90 20H0Z"/></svg>"#,
            ),
        ])?;
        let [first, moved] = [0, 12].map(|frame| scene.describe_frame([160, 90], frame));
        let [first, moved] = [first?, moved?].map(|picture| match picture.scene.content {
            Content::Space(space) => space,
            Content::Flat { .. } => unreachable!("the scene stands in space"),
        });
        assert_eq!(first.planes.len(), 2);
        assert!(first.lens != moved.lens, "the lens");
        assert!(first.planes == moved.planes, "what stands on the planes");
        Ok(())
    }

    #[test]
    fn what_is_hidden_leaves_the_picture_but_not_its_mistakes() -> Result<()> {
        // A named group makes it a rig. Other scenes don't look at hidden
        // groups at all.
        let scene = |look: &str, color: &str| {
            source(&format!(
                r##"<scene width="8" height="8">
                  <shape><rect width="3" height="3"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
                  <group id="gate" {look}>
                    <shape><rect width="8" height="8"/>
                      <mask type="alpha"><shape><rect width="6" height="6"/>
                        <fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></mask>
                      <fill><paint><solid color="{color}"/></paint></fill></shape>
                    <group opacity="0"><shape><rect width="1" height="1"/>
                      <fill><paint><solid color="#00FF00FF"/></paint></fill></shape></group>
                  </group>
                </scene>"##
            ))?
            .describe_frame([8, 8], 0)
        };
        for look in ["", r#"blend-mode="normal""#, r#"blend-mode="multiply""#] {
            let count = |opacity: f32| -> Result<_> {
                let picture = scene(&format!(r#"{look} opacity="{opacity}""#), "#0000FFFF")?;
                Ok(everything(&picture.scene).count())
            };
            // The first shape. Then the group, and in it a shape with a mask,
            // which takes a group and two drawings.
            assert_eq!([count(0.)?, count(0.5)?], [1, 5], "{look}");
            let mistake = scene(&format!(r#"{look} opacity="0""#), "blue").unwrap_err();
            assert!(format!("{mistake:#}").contains("blue"), "{mistake:#}");
        }
        Ok(())
    }

    #[test]
    fn colors_arrive_as_they_are_written() -> Result<()> {
        let scene = source(
            r##"<scene width="8" height="8" background="#10203040"><shape><rect width="8" height="8"/>
              <fill><paint><solid color="#33669980"/></paint></fill></shape></scene>"##,
        )?;
        let picture = scene.describe_frame([8, 8], 0)?;
        let color = |written: [u8; 4]| {
            let [red, green, blue, alpha] = written.map(|part| f32::from(part) / 255.);
            Color {
                red,
                green,
                blue,
                alpha,
            }
        };
        let background = color([0x10, 0x20, 0x30, 0x40]);
        assert_eq!(picture.scene.background, Some(background));
        let mut inks = everything(&picture.scene).flat_map(|item| match &item.kind {
            Kind::Drawing(drawing) => drawing.inks.as_slice(),
            _ => &[],
        });
        let fill = Fill::Color(color([0x33, 0x66, 0x99, 0x80]));
        assert_eq!(inks.next().map(|ink| &ink.fill), Some(&fill));
        assert!(inks.next().is_none());
        Ok(())
    }

    #[test]
    fn two_pictures_are_equal_until_a_value_changes() -> Result<()> {
        let main = r##"<scene width="16" height="16" frame-rate="24" background="#FFFFFFFF">
          <group opacity="0.5" blend-mode="multiply">
            <filter><blur sigma="2"/></filter>
            <mask type="geometry"><shape><rect width="9" height="16"/></shape></mask>
            <shape translate-x="1"><rect width="8" height="6"/>
              <fill><paint><gradient type="linear" x1="0" y1="0" x2="8" y2="0">
                <stop offset="0" stop-color="#FF0000FF"/><stop offset="1" stop-color="#0000FFFF"/>
              </gradient></paint></fill>
              <stroke stroke-width="3"><paint><solid color="#00FF00FF"/></paint></stroke>
            </shape>
          </group>
          <sequence href="./inner.nothing" begin="0s" dur="1s" source-start="0s"/>
        </scene>"##;
        let inner = r##"<scene width="4" height="4"><shape><rect width="5" height="4"/>
          <fill><paint><solid color="#000000FF"/></paint></fill></shape></scene>"##;
        let describe = |main: &str, inner: &str| {
            files(&[("main.nothing", main), ("inner.nothing", inner)])?.describe_frame([16; 2], 0)
        };
        let picture = describe(main, inner)?;
        assert!(picture == describe(main, inner)?);
        for (value, other) in [
            ("#FFFFFFFF", "#FFFFFFFE"),
            ("\"0.5\"", "\"0.75\""),
            ("multiply", "screen"),
            ("sigma=\"2\"", "sigma=\"1\""),
            ("width=\"9\"", "width=\"8.5\""),
            ("translate-x=\"1\"", "translate-x=\"0\""),
            ("height=\"6\"", "height=\"7\""),
            ("offset=\"1\"", "offset=\"0.9\""),
            ("#0000FFFF", "#0000FF80"),
            ("stroke-width=\"3\"", "stroke-width=\"2\""),
        ] {
            let changed = main.replace(value, other);
            assert_eq!(main.matches(value).count(), 1, "{value}");
            assert!(picture != describe(&changed, inner)?, "{value}");
        }
        let changed = inner.replace("width=\"5\"", "width=\"3\"");
        assert!(picture != describe(main, &changed)?, "in the placed file");
        Ok(())
    }

    #[test]
    fn mistakes_that_never_show_are_reported_before_anything_is_painted() -> Result<()> {
        // A path that is open here and closed there has no inside to choose.
        let mark = |align: &str| {
            format!(
                r##"<shape><path d="M1 1H7V7H1Z M3 3H5"/>
                  <stroke stroke-width="1" stroke-align="{align}">
                    <paint><solid color="#000000FF"/></paint></stroke></shape>"##
            )
        };
        let masked = |mark: String| {
            format!(
                r#"<scene width="8" height="8"><group><mask type="alpha">{mark}</mask></group></scene>"#
            )
        };
        let aside = |mark: String| {
            format!(
                r#"<scene width="8" height="8" camera="eye"><camera id="eye" projection="perspective"/>
                  <plane translate-x="10000" translate-z="-100">{mark}</plane></scene>"#
            )
        };
        let describe = |xml: String| source(&xml)?.describe_frame([8, 8], 0);
        for xml in [masked(mark("center")), aside(mark("center"))] {
            let shown = paint(&describe(xml)?)?.rgba;
            assert!(shown.iter().all(|&byte| byte == 0), "it shows");
        }
        for xml in [masked(mark("inside")), aside(mark("inside"))] {
            let error = format!("{:#}", describe(xml).unwrap_err());
            assert!(error.contains("mixed open and closed"), "{error}");
        }
        Ok(())
    }
}
