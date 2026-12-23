//! Small scenes for the tests of this module, and how to see them painted. No
//! other test here names the painter.
pub(super) use super::Kept;
use super::{ArtworkPatch, Scene};
/// How many masks and layers Skia's painter made for brush marks.
pub(super) use crate::render::skia::mark::{LAYERS as MARK_LAYERS, STRETCH_MASKS};
use crate::{
    graphics::{Raster, SampleTime},
    project::FrameRate,
    render::{gpu::Gpu, skia},
    render_snapshot::RenderViewport,
};
use anyhow::{Context, Result};
use nothing_format::{fonts::FontBindings, ncf::NcfDocument};
use nothing_picture::Picture;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

impl Scene {
    /// Describe a frame at 24 frames per second.
    pub(super) fn describe_frame(
        &self,
        viewport: impl Into<RenderViewport>,
        frame: u32,
    ) -> Result<Picture> {
        let moment = (SampleTime::at(frame, None, 0), FrameRate(24, 1));
        self.describe(viewport.into(), true, moment, &Kept::default(), None)
    }

    /// Describe a frame and paint it on the processor.
    pub(super) fn paint_frame(
        &self,
        viewport: impl Into<RenderViewport>,
        time: SampleTime,
        fps: FrameRate,
        scale_to_output: bool,
        kept: &Kept,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Raster> {
        let picture = self.describe(viewport.into(), scale_to_output, (time, fps), kept, pose)?;
        paint(&picture)
    }

    /// Paint a frame at the scene's own size and 24 frames per second.
    pub(super) fn paint_own_size(&self, frame: u32) -> Result<Raster> {
        let size = self.file.viewport.context("the scene has no size")?;
        let time = SampleTime::at(frame, None, 0);
        let size = size.map(|side| side.ceil() as u32);
        self.paint_frame(size, time, FrameRate(24, 1), false, &Kept::default(), None)
    }
}

/// Paint a picture on the processor.
pub(super) fn paint(picture: &Picture) -> Result<Raster> {
    skia::raster(picture, &skia::Kept::default())
}

/// Paint a picture on the graphics card, with nothing below it.
pub(super) fn paint_on_device(gpu: &mut Gpu, picture: &Picture) -> Result<Raster> {
    let (texture, origin) = gpu.skia_for_test().paint_picture(picture, None)?;
    Ok(Raster {
        size: picture.size,
        origin,
        rgba: gpu.read_texture(&texture)?,
    })
}

pub(super) fn fixture(name: &str, fonts: &[(&str, u16, &Path)]) -> Result<Scene> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf");
    let doc = Arc::new(NcfDocument::open(&root.join(name))?);
    let dir = tempfile::tempdir()?;
    let mut bindings = Vec::new();
    for (index, (family, weight, path)) in fonts.iter().enumerate() {
        let file = format!("face-{index}.ttf");
        std::fs::copy(path, dir.path().join(&file))?;
        bindings.push(serde_json::json!({ "family": family, "weight": weight, "path": file }));
    }
    std::fs::write(
        dir.path().join("ncf-fonts.json"),
        serde_json::to_vec(&bindings)?,
    )?;
    let fonts = FontBindings::load(dir.path(), &mut |_| {})?;
    Scene::prepare(
        doc,
        Arc::new(fonts),
        &mut |path| NcfDocument::open(path).map(Arc::new),
        &mut |_| {},
    )
}

/// Files that lie beside each other. The first one is opened.
pub(super) fn files(files: &[(&str, &str)]) -> Result<Scene> {
    let folder = tempfile::tempdir()?;
    for (name, content) in files {
        std::fs::write(folder.path().join(name), content)?;
    }
    Scene::prepare(
        Arc::new(NcfDocument::open(&folder.path().join(files[0].0))?),
        Arc::default(),
        &mut |path| NcfDocument::open(path).map(Arc::new),
        &mut |_| {},
    )
}

pub(super) fn pixel(raster: &Raster, x: usize, y: usize) -> [u8; 4] {
    let at = (y * raster.size[0] as usize + x) * 4;
    raster.rgba[at..at + 4].try_into().unwrap()
}

pub(super) fn source(xml: &str) -> Result<Scene> {
    let document = Arc::new(NcfDocument::parse(
        PathBuf::from("test.nothing"),
        xml.to_owned(),
    )?);
    Scene::prepare(
        document,
        Arc::default(),
        &mut |_| unreachable!(),
        &mut |_| {},
    )
}

pub(super) const LAYERS: &str = r##"<scene width="8" height="8" frame-rate="24" xmlns:h="urn:host">
    <group>
      <shape order="1">
        <rect width="8" height="8" anchor-u="0" anchor-v="0"/>
        <fill><paint><solid color="#FF0000FF"/></paint></fill>
      </shape>
      <shape>
        <rect width="8" height="8" anchor-u="0" anchor-v="0"/>
        <fill><paint><solid color="#0000FFFF"/></paint></fill>
      </shape>
    </group>
</scene>"##;

pub(super) const RED: [u8; 4] = [255, 0, 0, 255];

pub(super) const BLUE: [u8; 4] = [0, 0, 255, 255];

pub(super) fn center_pixel(scene: &Scene, frame: u32) -> Result<[u8; 4]> {
    Ok(pixel(&scene.paint_own_size(frame)?, 4, 4))
}
