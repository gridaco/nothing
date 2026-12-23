//! Small scenes for the tests of this module.
pub(super) use super::Kept;
use super::{ArtworkPatch, Scene};
use crate::{
    graphics::{Raster, SampleTime},
    project::FrameRate,
    render::skia,
    render_snapshot::RenderViewport,
};
use anyhow::Result;
use nothing_format::{fonts::FontBindings, ncf::NcfDocument};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

impl Scene {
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
        let picture = self.describe(
            viewport.into(),
            scale_to_output,
            (time, fps),
            kept,
            0..usize::MAX,
            pose,
        )?;
        skia::raster(&picture, &skia::Kept::default())
    }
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
    let ([width, _], bytes) = scene.paint_rig_cpu(frame, FrameRate(24, 1))?;
    let index = (4 * (4 * width + 4)) as usize;
    Ok(bytes[index..index + 4].try_into().unwrap())
}
