//! Describes one scene at one moment as a picture. Every mistake that shows in
//! a frame is reported from here.
mod walk;

pub(super) use walk::children;
#[cfg(feature = "host-audio")]
pub(super) use walk::{mask_region, masked};

use super::{
    Element, Kept, Scene, attach, file::SceneFile, fonts, moment::Moment, patch::ArtworkPatch,
    pixel_grid::PixelGrid, place::as_data, space, view_rect,
};
use crate::{
    MAX_SURFACE_DIMENSION, graphics::SampleTime, project::FrameRate,
    render_snapshot::RenderViewport,
};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::{self, ExactTime, Sample};
use nothing_picture::{Color, Content, Kind, Picture, Shared};
use std::ops::Range;

impl Scene {
    /// Everything a frame shows. `drawables` picks from what stands in the
    /// scene itself, in file order. The background belongs to the first part.
    pub(in crate::render) fn describe(
        &self,
        viewport: RenderViewport,
        scale_to_output: bool,
        (time, fps): (SampleTime, FrameRate),
        kept: &Kept,
        drawables: Range<usize>,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Picture> {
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
        }
        .describe(drawables, PixelGrid::new(size, scale));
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
}

impl Placed<'_> {
    fn describe(
        &self,
        drawables: Range<usize>,
        mut pixels: PixelGrid,
    ) -> Result<nothing_picture::Scene> {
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
        let whole = drawables == (0..usize::MAX);
        let (background, content) = if file.spatial {
            ensure!(whole, "a spatial scene needs all of its planes");
            let (background, space) = space::describe(&ctx, root, &pixels)?;
            (background, Content::Space(space))
        } else {
            let background = if drawables.start == 0 {
                background(&ctx, root)?
            } else {
                None
            };
            let view = ctx.camera_view(root)?;
            pixels.stand(&view);
            ensure!(
                whole || ctx.rig.is_none(),
                "rig order requires a complete paint scope"
            );
            let content = Content::Flat {
                view: as_data(&view),
                items: children(&ctx, root, drawables, pixels)?,
            };
            (background, content)
        };
        Ok(nothing_picture::Scene {
            extent: self.viewport,
            background,
            content,
        })
    }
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
    };
    let everything = 0..usize::MAX;
    // Planes are always painted by themselves.
    if file.spatial || !file.reads_backdrop {
        let scene = scene.describe(everything, pixels.clone())?;
        return Ok(Some(Kind::Scene(Shared::new(scene))));
    }
    // What softens the picture below it reads only the scene it is in.
    let edges = view_rect(viewport)?;
    let units = pixels.units();
    let size = std::array::from_fn(|axis| {
        (viewport[axis] * f64::from(units[axis]))
            .ceil()
            .clamp(1., f64::from(MAX_SURFACE_DIMENSION)) as u32
    });
    let scale = [
        size[0] as f32 / edges.width(),
        size[1] as f32 / edges.height(),
    ];
    let scene = scene.describe(everything, PixelGrid::new(size, scale))?;
    Ok(Some(Kind::Picture(Shared::new(Picture {
        size,
        scale,
        scene,
    }))))
}
