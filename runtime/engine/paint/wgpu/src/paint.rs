//! Runs a plan on the device.
mod jobs;
mod painting;
mod prepared;

use crate::{
    average::{Averager, PICTURE, Quality, TurnData},
    bindings::Bindings,
    cut::Cuts,
    fill::{Call, pipelines::Pipelines},
    look::Answer,
    mark::Press,
    plan::{
        Room,
        layout::{Layout, Stage},
        study::Subject,
    },
    pool::Pool,
    portions::Portions,
    recorder::{self, Recorder},
    sheet::ROOM,
    split::Splitter,
    textures::Textures,
    works::{Tool, Workshop},
};
use anyhow::{Context, Result, ensure};
use jobs::{Job, Unpainted, Window};
use nothing_picture::{Picture, Shader, Shared};
use painting::Painting;
use prepared::Prepared;
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Paints pictures, and keeps what the next one can use again.
pub struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    tools: Tools,
    cuts: Cuts,
    textures: Textures,
    pool: Pool,
    /// What the device says about authors' shaders in the pictures since
    /// somebody asked, with the name of each picture.
    answers: Vec<(String, Answer)>,
}

/// What the device can be told to do. Pipelines that only some pictures need are
/// made when one of them does.
struct Tools {
    bindings: Bindings,
    pipelines: Pipelines,
    press: Press,
    workshop: Workshop,
    splitter: Splitter,
    averager: Averager,
}

impl Tools {
    fn new(device: &wgpu::Device) -> Self {
        let bindings = Bindings::new(device);
        Self {
            pipelines: Pipelines::new(device, &bindings),
            press: Press::new(device, &bindings),
            workshop: Workshop::new(device, &bindings),
            splitter: Splitter::new(device),
            averager: Averager::new(device, &bindings),
            bindings,
        }
    }

    /// Make ready what a window needs.
    fn want(&mut self, layout: &Layout, draws: &[Call]) {
        for draw in draws {
            self.pipelines.want(draw.pipeline);
        }
        for call in layout.tones.calls.iter().flatten() {
            self.press.want(call.lay);
        }
        for work in &layout.works.list {
            self.workshop.want(work.tool);
        }
        if (layout.stages.iter()).any(|stage| matches!(stage, Stage::Album(_))) {
            self.workshop.want(Tool::Halve);
        }
    }
}

impl Painter {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            tools: Tools::new(device),
            cuts: Cuts::default(),
            textures: Textures::new(device, queue),
            pool: Pool::new(device),
            answers: Vec::new(),
            device: device.clone(),
            queue: queue.clone(),
        }
    }

    /// Let go of everything that is kept.
    pub fn clear(&mut self) {
        self.cuts = Cuts::default();
        self.textures = Textures::new(&self.device, &self.queue);
        self.pool = Pool::new(&self.device);
    }

    /// Paint a picture on a texture of its size. The colors are stored sRGB,
    /// multiplied by their alpha. The device knows the work by `name`, and may
    /// tell it if something goes wrong.
    ///
    /// Before anybody sees it, wait for the device and ask [`Self::finished`].
    pub fn paint(
        &mut self,
        picture: &Picture,
        quality: Quality,
        name: &str,
    ) -> Result<wgpu::Texture> {
        self.paint_within(picture, quality, name, Room::of(ROOM))
    }

    /// Whether every author's shader came to an end in the pictures since this
    /// was asked the last time. If one didn't, this fails with the name of its
    /// picture, and all of them may have holes. The device has to be through with
    /// them.
    pub fn finished(&mut self) -> Result<()> {
        for (picture, answer) in std::mem::take(&mut self.answers) {
            answer.hear().context(picture)?;
        }
        Ok(())
    }

    /// The authors' shaders that the device may have given up on, in the
    /// pictures since [`Self::finished`] was asked the last time. `passes` are
    /// the names of what it gave up on. If nobody knows them, it can be each.
    pub fn suspects(&self, passes: Option<&[String]>) -> Vec<Shared<Shader>> {
        let mut suspects = Vec::new();
        let answers = self.answers.iter();
        for shader in answers.flat_map(|(_, answer)| answer.shaders()) {
            let label = shader.file.display().to_string();
            let is_one = passes.is_none_or(|passes| {
                let mut passes = passes.iter();
                passes.any(|pass| recorder::is_labeled(pass, &label))
            });
            if is_one && !suspects.contains(shader) {
                suspects.push(shader.clone());
            }
        }
        suspects
    }

    /// Don't ask that about the pictures so far. Whether there was a shader to
    /// ask about, so that nobody can tell if they are whole.
    pub fn forget_unfinished(&mut self) -> bool {
        !std::mem::take(&mut self.answers).is_empty()
    }

    fn paint_within(
        &mut self,
        picture: &Picture,
        quality: Quality,
        name: &str,
        room: Room,
    ) -> Result<wgpu::Texture> {
        let [width, height] = picture.size;
        ensure!(width > 0 && height > 0, "a picture without pixels");
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICTURE,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let painted = self.on(&Destination { name, view }, picture, quality, room);
        // A picture that isn't painted must leave nothing behind either.
        self.cuts.sweep();
        self.textures.sweep();
        self.tools.workshop.looks.sweep();
        painted.map(|()| texture)
    }

    /// Paint a window, unless that takes too much at once. All studies take so
    /// many bytes meanwhile.
    fn window<'p>(
        &mut self,
        job: &mut Job<'p>,
        window: Window,
        (quality, studies): (Quality, u64),
        to: &Destination<'_>,
    ) -> Result<(), Unpainted<'p>> {
        let prepared = self.prepare(job, &window, (quality, studies))?;
        let Prepared { layout, draws, .. } = &prepared;
        // If this isn't all of the picture, whatever was painted before goes
        // first.
        if studies > 0 || window.block != job.subject.block() {
            self.pool.wait(&[]);
        }
        self.tools.want(layout, draws);
        self.textures.finish(&self.tools.bindings);
        let (onto, corner) = match &job.subject {
            Subject::Picture(_) => (None, [0; 2]),
            Subject::Study(study) => {
                let (kind, size) = study.texture();
                let (bindings, textures) = (&self.tools.bindings, &self.textures);
                let still = || self.pool.still(bindings, textures, kind, size);
                let texture = Arc::clone(job.texture.get_or_insert_with(still));
                (Some(texture), study.block.min.map(|at| -at))
            }
        };
        let [works, numbers, coats, stops, turns] = prepared.lists();
        let storage = wgpu::BufferUsages::STORAGE;
        let works = self.buffer("works", works, storage);
        let numbers = self.buffer("numbers", numbers, storage);
        let watched = self.tools.workshop.looks.watch(&layout.works.list);
        let (device, most) = (&self.device, job.room.corners);
        let painting = Painting {
            prepared: &prepared,
            corners: Portions::new(device, "corners", &prepared.corners, most),
            lines: Portions::new(device, "lines", &prepared.lines, most),
            artwork: Portions::new(device, "artwork", &layout.tones.corners, most),
            turn: self.turn(
                &self.buffer("turns", turns, wgpu::BufferUsages::UNIFORM),
                &self.buffer("coats", coats, storage),
                &self.buffer("stops", stops, storage),
            ),
            works: self.tools.workshop.shared(&works, &numbers),
            watched: watched.as_ref(),
            tools: &self.tools,
            textures: &self.textures,
            studies: &job.inputs,
            pool: &mut self.pool,
        };

        let mut recorder = Recorder::new(&self.device, &self.queue, to.name);
        let painted = painting.record(&mut recorder);
        let part = window.block.moved(corner);
        let onto = onto.as_ref().map_or(&to.view, |texture| &texture.view);
        let averager = &self.tools.averager;
        averager.settle(&mut recorder, &painted, onto, &part, job.is_new);
        let answer = watched.map(|watched| watched.ask(&mut recorder));
        let answer = answer.map(|answer| (to.name.to_owned(), answer));
        self.answers.extend(answer);
        recorder.hand_in();
        self.pool.rest();
        Ok(())
    }

    fn buffer(&self, label: &str, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        // A device refuses to bind nothing at all, or less than one thing. None
        // of them is larger than a turn.
        let contents = match contents {
            [] => &[0; size_of::<TurnData>()],
            bytes => bytes,
        };
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
    }

    /// What all draws share.
    fn turn(
        &self,
        turns: &wgpu::Buffer,
        coats: &wgpu::Buffer,
        stops: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        let turns = wgpu::BufferBinding {
            buffer: turns,
            offset: 0,
            size: wgpu::BufferSize::new(size_of::<TurnData>() as u64),
        };
        let resources = [
            wgpu::BindingResource::Buffer(turns),
            coats.as_entire_binding(),
            stops.as_entire_binding(),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a turn"),
            layout: &self.tools.bindings.turn,
            entries: &entries,
        })
    }
}

/// Where a picture goes, and what it is called.
struct Destination<'p> {
    name: &'p str,
    view: wgpu::TextureView,
}

#[cfg(test)]
mod tests;
