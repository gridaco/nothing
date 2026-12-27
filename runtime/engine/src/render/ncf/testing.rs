//! Small scenes for tests, and how to see them painted. No other test here
//! names the painter.
pub(super) use super::Kept;
use super::{ArtworkPatch, Scene, Shown};
use crate::{
    graphics::SampleTime, project::FrameRate, render::gpu::Gpu, render_policy,
    render_snapshot::RenderViewport,
};
use anyhow::{Context, Result};
use nothing_format::{fonts::FontBindings, ncf::NcfDocument};
use nothing_picture::{Content, Drawing, Item, Kind, Outline, Picture, Shape, Shared};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, PoisonError},
};

/// A finished picture. Its colors are multiplied by their alpha.
pub(super) struct Raster {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

/// A moment of a scene whose shaders may run.
pub(super) fn shown(
    viewport: impl Into<RenderViewport>,
    standalone: bool,
    (time, fps): (SampleTime, FrameRate),
) -> Shown {
    Shown {
        viewport: viewport.into(),
        standalone,
        time,
        fps,
        shaders: true,
    }
}

impl Scene {
    /// Describe a frame at 24 frames per second.
    pub(super) fn describe_frame(
        &self,
        viewport: impl Into<RenderViewport>,
        frame: u32,
    ) -> Result<Picture> {
        let moment = (SampleTime::at(frame, None, 0), FrameRate(24, 1));
        self.describe(shown(viewport, true, moment), &Kept::default(), None)
    }

    /// Describe a frame and paint it.
    pub(super) fn paint_frame(
        &self,
        viewport: impl Into<RenderViewport>,
        time: SampleTime,
        fps: FrameRate,
        standalone: bool,
        kept: &Kept,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Raster> {
        let picture = self.describe(shown(viewport, standalone, (time, fps)), kept, pose)?;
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

/// Opening a device takes longer than painting one of these pictures, so all
/// tests here take turns on one.
static GPU: LazyLock<Mutex<Gpu>> =
    LazyLock::new(|| Mutex::new(Gpu::new().expect("open a graphics device")));

/// Paint a picture as a film shows it.
pub(super) fn paint(picture: &Picture) -> Result<Raster> {
    let gpu = GPU.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(Raster {
        size: picture.size,
        rgba: gpu.paint_picture(picture)?,
    })
}

/// How far apart the bytes of two pictures are at most. What Windows' driver in
/// software may be off doesn't count.
pub(super) fn apart(one: &Raster, other: &Raster) -> u8 {
    assert_eq!(one.size, other.size);
    let far = one.rgba.iter().zip(&other.rgba);
    let far = far.map(|(one, other)| one.abs_diff(*other)).max();
    let gpu = GPU.lock().unwrap_or_else(PoisonError::into_inner);
    far.map_or(0, |far| far.saturating_sub(gpu.coarse()))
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

/// A font with the same box for every plain letter, and nothing for others.
pub(super) const BOXES: &[u8] =
    include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf");

/// A scene of 200 by 120 whose texts name this font "Boxes".
pub(super) fn text_scene(font: &[u8], content: &str) -> Result<Scene> {
    text_scene_in(&[("Boxes", font)], content)
}

/// The same with several fonts. What one lacks comes from the first that has it.
pub(super) fn text_scene_in(fonts: &[(&str, &[u8])], content: &str) -> Result<Scene> {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let mut bindings = Vec::new();
    for (family, font) in fonts {
        let file = format!("{family}.ttf");
        std::fs::write(folder.join(&file), font)?;
        bindings.push(serde_json::json!({ "family": family, "weight": 400, "path": file }));
    }
    let bindings = serde_json::to_vec(&bindings)?;
    std::fs::write(folder.join("ncf-fonts.json"), bindings)?;
    let open = r#"<scene width="200" height="120" frame-rate="24">"#;
    let source = format!("{open}{content}</scene>");
    Scene::prepare(
        Arc::new(NcfDocument::parse(folder.join("texts.nothing"), source)?),
        Arc::new(FontBindings::load(folder, &mut |_| {})?),
        &mut |_| unreachable!(),
        &mut |_| {},
    )
}

/// This keeps a shape from being described only once.
pub(super) const MOVES: &str = r#"<animate attributeName="translate-x">
  <key frame="0" value="0" ease="linear"/><key frame="24" value="24"/></animate>"#;

/// Where in memory the outline of each shape of a flat scene is.
pub(super) fn addresses(picture: &Picture) -> Vec<*const Outline> {
    let Content::Flat { items, .. } = &picture.scene.content else {
        unreachable!("the scene is flat");
    };
    let edge = |item: &Item| match &item.kind {
        Kind::Drawing(Drawing {
            shape: Shape::Outline(edge),
            ..
        }) => Some(Arc::as_ptr(Shared::arc(edge))),
        _ => None,
    };
    items.iter().deep().filter_map(edge).collect()
}

/// Describe the next picture with what is kept, and get its warnings. Without
/// anything kept it has to come out the same.
pub(super) fn describe_again(scene: &Scene, kept: &Kept) -> Result<Vec<String>, String> {
    let describe = |kept: &Kept| {
        let moment = (SampleTime::at(0, None, 0), FrameRate(24, 1));
        let (picture, said) =
            render_policy::capture(|| scene.describe(shown([200, 120], true, moment), kept, None));
        let said: Vec<_> = said.into_iter().map(|said| said.message).collect();
        match picture {
            Ok(picture) => Ok((picture, said)),
            Err(error) => Err(format!("{error:#}")),
        }
    };
    kept.begin_frame([]);
    let again = describe(kept);
    assert!(again == describe(&Kept::default()));
    again.map(|(_, said)| said)
}

pub(super) fn pixel(raster: &Raster, x: usize, y: usize) -> [u8; 4] {
    let at = (y * raster.size[0] as usize + x) * 4;
    raster.rgba[at..at + 4].try_into().unwrap()
}

pub(crate) fn source(xml: &str) -> Result<Scene> {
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
