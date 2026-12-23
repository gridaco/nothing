//! Describes one scene at one moment as a picture. Every mistake that shows in
//! a frame is reported from here.
mod first;
mod walk;

pub(in crate::render) use first::FirstPart;
pub(super) use first::FirstParts;
pub(super) use walk::children;
#[cfg(feature = "host-audio")]
pub(super) use walk::{mask_region, masked};

use super::{
    Element, Kept, Scene, attach, elements, file::SceneFile, fonts, is_drawable, moment::Moment,
    patch::ArtworkPatch, pixel_grid::PixelGrid, place::as_data, space, view_rect,
};
use crate::{
    MAX_SURFACE_DIMENSION, graphics::SampleTime, project::FrameRate,
    render_snapshot::RenderViewport,
};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::{self, ExactTime, Sample};
use nothing_picture::{Color, Content, Items, Kind, Picture, Shared};

impl Scene {
    /// Everything a frame shows.
    pub(in crate::render) fn describe(
        &self,
        viewport: RenderViewport,
        scale_to_output: bool,
        (time, fps): (SampleTime, FrameRate),
        kept: &Kept,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Picture> {
        let first = first::Key::new(self, viewport, scale_to_output, (time, fps), pose);
        let time = time.exact_seconds(fps);
        let inherited = viewport.authored.map(f64::from);
        let authored = self.file.viewport.unwrap_or(inherited);
        let size = self.raster_size(viewport, scale_to_output, authored)?;
        let scale = if viewport.raster.fit
            || (scale_to_output && size != authored.map(|n| n.ceil() as u32))
        {
            let scale = std::array::from_fn::<_, 2, _>(|axis| {
                (f64::from(size[axis]) / authored[axis]) as f32
            });
            ensure!(
                scale.into_iter().all(f32::is_finite),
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
        scale_to_output: bool,
        authored: [f64; 2],
    ) -> Result<[u32; 2]> {
        if scale_to_output {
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
    file: &'a SceneFile,
    fonts: &'a fonts::FontEnvironment,
    time: &'a ExactTime,
    viewport: [f64; 2],
    inputs: &'a [String],
    saved: Option<&'a str>,
    pose: Option<&'a ArtworkPatch>,
    kept: &'a Kept,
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
        let edges = view_rect(self.viewport)?;
        let host = attach::Host::scene(edges);
        let ctx = Moment {
            file,
            fonts: self.fonts,
            sample: Sample {
                time: Some(self.time),
                rate: file.rate.as_ref(),
            },
            viewport: self.viewport,
            host: &host,
            rig: frame.as_ref(),
            inputs: self.inputs,
            pose: self.pose,
            kept: Some(self.kept),
        };
        pixels.clip(edges);
        let (background, content) = if file.spatial {
            let (background, space) = space::describe(&ctx, root, &pixels)?;
            (background, Content::Space(space))
        } else {
            let background = background(&ctx, root)?;
            let view = ctx.camera_view(root)?;
            pixels.stand(&view);
            let items = match self.first {
                Some(first) => with_first(&ctx, root, self.kept, first, pixels)?,
                None => children(&ctx, root, pixels)?,
            };
            let view = as_data(&view);
            (background, Content::Flat { view, items })
        };
        Ok(nothing_picture::Scene {
            extent: self.viewport,
            background,
            softens: file.reads_backdrop,
            content,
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
    let first = kept.first_parts.get(key, || {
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
    walk::siblings(ctx, first, drawables().skip(count), pixels)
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
        first: None,
    };
    // Planes ask for the pixels of their lens themselves.
    let pixels = if file.reads_backdrop && !file.spatial {
        pixels.alone(viewport)?
    } else {
        pixels.clone()
    };
    let scene = scene.describe(pixels)?;
    Ok(Some(Kind::Scene(Shared::new(scene))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ncf::testing::*;
    use nothing_picture::Item;

    /// All that stands in a flat scene, with what stands in its groups.
    fn everything(scene: &nothing_picture::Scene) -> impl Iterator<Item = &Item> {
        let Content::Flat { items, .. } = &scene.content else {
            unreachable!("the scene is flat");
        };
        items.iter().deep()
    }

    #[test]
    fn a_placed_scene_says_that_it_softens_before_it_does() -> Result<()> {
        let scene = files(&[
            (
                "main.nothing",
                r#"<scene width="8" height="8" frame-rate="24">
                  <sequence href="./glass.nothing" begin="0s" dur="1s" source-start="0s"/>
                </scene>"#,
            ),
            (
                "glass.nothing",
                r#"<scene width="8" height="8" frame-rate="24"><shape><rect width="8" height="8"/>
                  <backdrop-filter><blur sigma="0"><animate attributeName="sigma" fill="freeze">
                    <key frame="0" value="0" ease="hold"/><key frame="12" value="2"/>
                  </animate></blur></backdrop-filter></shape></scene>"#,
            ),
        ])?;
        for (frame, softening) in [(0, false), (12, true)] {
            let picture = scene.describe_frame([8, 8], frame)?;
            let placed = everything(&picture.scene).find_map(|item| match &item.kind {
                Kind::Scene(placed) => Some(placed),
                _ => None,
            });
            let placed = placed.context("no scene is placed")?;
            assert!(placed.softens && !picture.scene.softens);
            let softens =
                |item: &Item| matches!(&item.kind, Kind::Group(it) if it.behind.is_some());
            assert_eq!(everything(placed).any(softens), softening, "frame {frame}");
        }
        Ok(())
    }
}
