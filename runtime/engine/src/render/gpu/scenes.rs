//! Scenes as textures. A scene is painted when something in it changed, and
//! its texture is shown again while nothing does.
use crate::{
    GpuArtworkFault, RenderDiagnostic,
    graphics::{PaintStats, SampleTime},
    project::FrameRate,
    render::ncf::{self, ArtworkPatch, Scene},
    render_policy,
    render_snapshot::RenderViewport,
};
use anyhow::Result;
use nothing_paint_wgpu::{Painter, Quality};
use nothing_picture::Picture;
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::{Arc, Weak},
};

/// This many textures are kept, at most.
const TEXTURES: usize = 64;
/// And this much memory for all of them.
const BYTES: usize = 64 << 20;

/// What scenes are painted with, and what is kept of them.
pub(super) struct Scenes {
    described: ncf::Kept,
    painter: RefCell<Painter>,
    finished: RefCell<Finished>,
}

/// How a scene is shown.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    pub(super) viewport: RenderViewport,
    pub(super) standalone: bool,
    pub(super) time: SampleTime,
    pub(super) fps: FrameRate,
}

impl Scenes {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            described: Default::default(),
            painter: RefCell::new(Painter::new(device, queue)),
            finished: Default::default(),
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
        self.finished.borrow_mut().sweep();
    }

    /// Let go of everything that is kept.
    pub(super) fn clear(&mut self) {
        self.described = Default::default();
        self.finished = Default::default();
        self.painter.get_mut().clear();
    }

    /// A scene as it is shown at one moment. `edit` is what is being edited
    /// right now, in this scene or in another one.
    pub(super) fn texture(
        &self,
        scene: &Arc<Scene>,
        shown: Shown,
        edit: Option<&ArtworkPatch>,
        stats: &mut PaintStats,
    ) -> Result<wgpu::Texture> {
        let Shown {
            viewport,
            standalone,
            time,
            fps,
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
            when,
        });
        if let Some(texture) = (key.as_ref()).and_then(|key| self.finished.borrow_mut().get(key)) {
            stats.raster_hits += 1;
            return Ok(texture);
        }
        let (texture, diagnostics) = render_policy::capture(|| {
            let moment = (time, fps);
            let picture = scene.describe(viewport, standalone, moment, &self.described, pose);
            stats.ncf_part_hits += self.described.take_part_hits();
            self.paint(&picture?)
        });
        let texture = texture?;
        stats.raster_paints += 1;
        stats.graphic_uploads += 1;
        stats.ncf_gpu_paints += 1;
        if let Some(key) = key {
            let entry = Entry {
                key,
                texture: texture.clone(),
                diagnostics,
            };
            self.finished.borrow_mut().keep(entry);
        }
        Ok(texture)
    }

    pub(super) fn paint(&self, picture: &Picture) -> Result<wgpu::Texture> {
        let painted = self.painter.borrow_mut().paint(picture, Quality::Finished);
        painted.map_err(|error| GpuArtworkFault(error).into())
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
    when: When,
}

impl Key {
    fn is(&self, other: &Self) -> bool {
        self.scene.ptr_eq(&other.scene)
            && self.viewport == other.viewport
            && self.standalone == other.standalone
            && self.when == other.when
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

/// Finished textures. The one that was used last is at the end.
#[derive(Default)]
struct Finished(VecDeque<Entry>);

impl Finished {
    fn get(&mut self, key: &Key) -> Option<wgpu::Texture> {
        let index = self.0.iter().position(|entry| entry.key.is(key))?;
        let entry = self.0.remove(index)?;
        for diagnostic in &entry.diagnostics {
            render_policy::record(diagnostic.clone());
        }
        let texture = entry.texture.clone();
        self.0.push_back(entry);
        Some(texture)
    }

    /// Keep a texture, unless it takes all the memory alone.
    fn keep(&mut self, entry: Entry) {
        if entry.bytes() > BYTES {
            return;
        }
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
