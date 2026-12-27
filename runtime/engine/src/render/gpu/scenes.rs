//! Scenes as textures. A scene is painted when something in it changed, and
//! its texture is shown again while nothing does.
use crate::{
    GpuArtworkFault, RenderDiagnostic,
    graphics::{PaintStats, SampleTime},
    project::FrameRate,
    render::ncf::{self, ArtworkPatch, Scene, Shown},
    render_policy,
    render_snapshot::RenderViewport,
};
use anyhow::Result;
use nothing_paint_wgpu::{Mistake, Painter, Quality};
use nothing_picture::{Picture, Pixels, Shader, Shared};
use std::{
    array,
    cell::RefCell,
    collections::VecDeque,
    sync::{Arc, Weak},
};

/// This many textures are kept, at most.
const TEXTURES: usize = 64;
/// And this much memory for all of them.
const BYTES: usize = 64 << 20;

/// How much of a scene is painted.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Extent {
    /// All of it. A camera can move over it, or it stands in space.
    Whole,
    /// Only what the film has room for. The scene begins in its upper left
    /// corner, and can be larger.
    Frame,
}

/// What scenes are painted with, and what is kept of them.
pub(super) struct Scenes {
    described: ncf::Kept,
    painter: RefCell<Painter>,
    textures: RefCell<Textures>,
}

impl Scenes {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            described: Default::default(),
            painter: RefCell::new(Painter::new(device, queue)),
            textures: Default::default(),
        }
    }

    /// Get ready for a frame that shows these scenes, and let go of the ones
    /// that are gone.
    pub(super) fn begin_frame<'a>(&self, scenes: impl Iterator<Item = &'a Arc<Scene>>) {
        let mut movies = Vec::new();
        for scene in scenes {
            scene.media_profiles(&mut movies);
        }
        self.described.begin_frame(movies);
        let mut textures = self.textures.borrow_mut();
        // The frame before broke off, and nobody asked whether it is whole.
        if self.painter.borrow_mut().forget_unfinished() {
            textures.0.clear();
        }
        textures.sweep();
    }

    /// Whether every shader that an author wrote came to an end in what was
    /// painted for this frame. The device has to be through with it.
    pub(super) fn finished(&self) -> Result<()> {
        let finished = self.painter.borrow_mut().finished();
        #[cfg(test)]
        let finished = finished.and_then(|()| match crate::RENDER_TEST_ENDLESS_SHADER.take() {
            Some((scene, mistake)) => Err(anyhow::Error::from(mistake).context(scene)),
            None => Ok(()),
        });
        finished.map_err(|error| {
            // Any of them may have holes.
            self.textures.borrow_mut().0.clear();
            at_fault(error)
        })
    }

    /// The shaders of authors that the graphics card may have given up on in
    /// this frame. See [`Painter::suspects`].
    pub(super) fn suspects(&self, passes: Option<&[String]>) -> Vec<Shared<Shader>> {
        self.painter.borrow().suspects(passes)
    }

    /// Let go of everything that is kept.
    pub(super) fn clear(&mut self) {
        self.described = Default::default();
        self.textures = Default::default();
        self.painter.get_mut().clear();
    }

    /// See [`Painter::develop`].
    pub(super) fn develop(&self, frame: &Pixels) -> wgpu::Texture {
        self.painter.borrow_mut().develop(frame)
    }

    /// A scene as it is shown at one moment. Past its extent the texture is empty.
    /// `edit` is what is being edited right now, in this scene or in another one.
    pub(super) fn texture(
        &self,
        scene: &Arc<Scene>,
        (shown, extent): (Shown, Extent),
        edit: Option<&ArtworkPatch>,
        stats: &mut PaintStats,
    ) -> Result<wgpu::Texture> {
        let Shown {
            viewport,
            standalone,
            time,
            fps,
            shaders,
        } = shown;
        let pose = edit.filter(|edit| scene.affected_by(edit));
        let when = if pose.is_some() {
            None
        } else if scene.is_still() {
            Some(When::Always)
        } else {
            edit.map(|_| When::At(time, fps))
        };
        let key = when.map(|when| Key {
            scene: Arc::downgrade(scene),
            viewport,
            standalone,
            extent,
            shaders,
            when,
        });
        if let Some(key) = &key
            && let Some(entry) = self.textures.borrow_mut().get(key)
        {
            stats.ncf_hits += 1;
            stats.ncf_drafts += u32::from(entry.key.viewport.raster.draft);
            return Ok(entry.texture.clone());
        }
        let draft = viewport.raster.draft;
        // A draft is described like any other picture, and only painted in fewer passes.
        let viewport = RenderViewport {
            raster: viewport.raster.with_draft(false),
            ..viewport
        };
        let shown = Shown { viewport, ..shown };
        let (texture, diagnostics) = render_policy::capture(|| {
            let picture = scene.describe(shown, &self.described, pose);
            stats.ncf_part_hits += self.described.take_part_hits();
            let picture = picture?;
            let corner = match extent {
                Extent::Whole => picture.size,
                Extent::Frame => {
                    let texels = scene.artwork_scale(viewport, standalone, picture.size);
                    in_frame(viewport.authored, texels)
                }
            };
            let quality = if draft {
                Quality::Draft
            } else {
                Quality::Finished
            };
            let name = scene.document().path().display().to_string();
            self.paint((&picture, corner), quality, &name)
        });
        let texture = texture?;
        stats.ncf_paints += 1;
        stats.ncf_drafts += u32::from(draft);
        if let Some(key) = key {
            let entry = Entry {
                key,
                texture: texture.clone(),
                diagnostics,
            };
            self.textures.borrow_mut().keep(entry);
        }
        Ok(texture)
    }

    /// Paint so many columns and rows of a picture. The graphics card knows it by
    /// this name, and a failure starts with it.
    pub(super) fn paint(
        &self,
        (picture, corner): (&Picture, [u32; 2]),
        quality: Quality,
        name: &str,
    ) -> Result<wgpu::Texture> {
        let mut painter = self.painter.borrow_mut();
        let painted = painter.paint_corner(picture, corner, quality, name);
        painted.map_err(|error| at_fault(error.context(name.to_owned())))
    }
}

/// How many columns and rows of a scene lie in a film of this size, if a unit
/// has so many of them. A picture can read between the last one and the next.
fn in_frame(film: [u32; 2], texels: [f32; 2]) -> [u32; 2] {
    array::from_fn(|axis| (film[axis] as f32 * texels[axis]).ceil() as u32 + 1)
}

/// Say that the graphics card is to blame, unless it is a shader's author.
fn at_fault(error: anyhow::Error) -> anyhow::Error {
    if error.is::<Mistake>() {
        error
    } else {
        GpuArtworkFault(error).into()
    }
}

/// When a scene looks like its texture.
#[derive(PartialEq, Eq)]
enum When {
    /// Nothing in it ever changes.
    Always,
    /// While something else is edited, at the moment that the edit holds.
    At(SampleTime, FrameRate),
}

/// What a texture shows. It keeps no scene alive.
struct Key {
    scene: Weak<Scene>,
    viewport: RenderViewport,
    standalone: bool,
    extent: Extent,
    shaders: bool,
    when: When,
}

impl Key {
    /// Whether what this names can be shown where `wanted` is asked for.
    fn serves(&self, wanted: &Self) -> bool {
        self.scene.ptr_eq(&wanted.scene)
            && self.viewport.authored == wanted.viewport.authored
            && self.viewport.raster.serves(wanted.viewport.raster)
            && self.standalone == wanted.standalone
            && (self.extent == Extent::Whole || self.extent == wanted.extent)
            && self.shaders == wanted.shaders
            && self.when == wanted.when
    }
}

struct Entry {
    key: Key,
    texture: wgpu::Texture,
    /// The warnings that belong to it.
    diagnostics: Vec<RenderDiagnostic>,
}

impl Entry {
    fn bytes(&self) -> usize {
        self.texture.width() as usize * self.texture.height() as usize * 4
    }
}

/// Painted textures. The one that was used last is at the end.
#[derive(Default)]
struct Textures(VecDeque<Entry>);

impl Textures {
    fn get(&mut self, wanted: &Key) -> Option<&Entry> {
        let index = self.0.iter().position(|entry| entry.key.serves(wanted))?;
        let entry = self.0.remove(index)?;
        for diagnostic in &entry.diagnostics {
            render_policy::record(diagnostic.clone());
        }
        self.0.push_back(entry);
        self.0.back()
    }

    /// Keep a texture, unless it takes all the memory alone. The draft of what
    /// is finished now can go.
    fn keep(&mut self, entry: Entry) {
        if entry.bytes() > BYTES {
            return;
        }
        self.0.retain(|draft| !entry.key.serves(&draft.key));
        self.0.push_back(entry);
        let mut bytes: usize = self.0.iter().map(Entry::bytes).sum();
        while bytes > BYTES || self.0.len() > TEXTURES {
            let oldest = self.0.pop_front().expect("more than nothing is kept");
            bytes -= oldest.bytes();
        }
    }

    /// Let go of the scenes that are gone.
    fn sweep(&mut self) {
        self.0.retain(|entry| entry.key.scene.strong_count() > 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        render::{gpu::Gpu, ncf::testing},
        render_snapshot::RasterTarget,
    };

    /// A scene can be far larger than the film, and painting takes time.
    #[test]
    fn only_what_the_film_shows_is_painted() -> Result<()> {
        let gpu = Gpu::new()?;
        let scene = r##"<scene width="40" height="20" background="#00FF00FF"/>"##;
        let scene = Arc::new(testing::source(scene)?);
        let film = [10, 5];
        let painted = |extent, size| -> Result<usize> {
            let shown = Shown {
                viewport: RenderViewport {
                    authored: film,
                    raster: RasterTarget::for_extent(film, size),
                },
                standalone: false,
                time: SampleTime::at(0, None, 0),
                fps: FrameRate(24, 1),
                shaders: false,
            };
            let mut stats = PaintStats::default();
            let shown = (shown, extent);
            let texture = gpu.scenes.texture(&scene, shown, None, &mut stats)?;
            let pixels = gpu.read_texture(&texture)?;
            let pixels = pixels.as_chunks::<4>().0.iter();
            Ok(pixels.filter(|pixel| **pixel == [0, 255, 0, 255]).count())
        };
        for scale in [1, 2] {
            let size = film.map(|side| side * scale);
            let [width, height] = size.map(|side| side as usize + 1);
            assert_eq!(painted(Extent::Frame, size)?, width * height);
            // That isn't enough for a camera. But what it needs is enough here.
            for extent in [Extent::Whole, Extent::Frame] {
                assert_eq!(
                    painted(extent, size)?,
                    16 * size[0] as usize * size[1] as usize
                );
            }
        }
        Ok(())
    }

    #[test]
    fn the_textures_that_were_used_last_are_kept() -> Result<()> {
        let gpu = Gpu::new()?;
        let scene = Arc::new(testing::source(r#"<scene width="8" height="8"/>"#)?);
        let entry = |frame, side| Entry {
            key: Key {
                scene: Arc::downgrade(&scene),
                viewport: [side; 2].into(),
                standalone: false,
                extent: Extent::Whole,
                shaders: false,
                when: When::At(SampleTime::at(frame, None, 0), FrameRate(24, 1)),
            },
            texture: gpu.render_texture("kept", [side; 2]),
            diagnostics: vec![],
        };
        let mut textures = Textures::default();
        // One too many, and the first one is in use all the time.
        for frame in 0..=TEXTURES as u32 {
            textures.keep(entry(frame, 8));
            assert!(textures.get(&entry(0, 8).key).is_some());
        }
        assert_eq!(textures.0.len(), TEXTURES);
        assert!(textures.get(&entry(1, 8).key).is_none());
        assert!(textures.get(&entry(2, 8).key).is_some());

        // Four of these take all the memory.
        for frame in 0..5 {
            textures.keep(entry(frame, 2048));
        }
        assert_eq!(textures.0.len(), 4);
        assert!(textures.get(&entry(0, 2048).key).is_none());
        // One that takes more than that alone sends none of them away.
        textures.keep(entry(0, 4097));
        assert_eq!(textures.0.len(), 4);

        drop(scene);
        textures.sweep();
        assert!(textures.0.is_empty());
        Ok(())
    }
}
