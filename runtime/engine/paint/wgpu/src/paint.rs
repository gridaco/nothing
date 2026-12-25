//! Runs a plan on the device.
mod jobs;
mod painting;

use crate::{
    average::{Averager, PICTURE, Quality, TurnData, shifts},
    bindings::Bindings,
    cut::Cuts,
    fill::{Call, Fill, pipelines::Pipelines},
    look::Answer,
    mark::Press,
    plan::{
        Plan, Room,
        batch::Batch,
        layout::{Layout, Stage},
        memory::Memory,
        nodes::Nodes,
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
use jobs::{DENSE, Full, Job, TooMuch, Unpainted, Window};
use nothing_picture::{Picture, Shader, Shared};
use painting::{Painting, Turn};
use std::{ops::Range, sync::Arc};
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
        Window { block, before }: Window,
        (quality, studies): (Quality, u64),
        to: &Destination<'_>,
    ) -> Result<(), Unpainted<'p>> {
        // First everything that needs no device.
        let room = job.room.beside(studies);
        let nodes = Nodes::new(job.subject.clone(), block, &mut self.cuts);
        let plan = Plan::new(&nodes, block, (quality, room), &job.studies);
        let plan = plan.map_err(Unpainted::Without)?;
        let saves = plan.saves;
        let full = |much| Unpainted::Full(Full { much, saves });
        let pixels = TooMuch::Pixels(plan.pixels());
        if !plan.fits(room) {
            return Err(full(pixels));
        }
        let kept = (&mut self.textures, &mut self.tools.workshop.looks);
        let layout = Layout::new(&plan, quality, room, kept)?;
        let mut layout = layout.ok_or(full(pixels))?;
        let most = room.corners;
        let limit = if block.count() > DENSE {
            most
        } else {
            usize::MAX
        };
        let (images, stills) = (&layout.images, &layout.stills);
        let mut fill = Fill::new(&plan, images, stills, &mut self.textures, limit);
        let runs = layout.stages.iter_mut().map(|stage| {
            let Stage::Images(batch) = stage else {
                return Default::default();
            };
            let first = fill.lines.len() as u32;
            let calls: Vec<_> = batch.runs.iter().map(|run| fill.run(run)).collect();
            let lines = first..fill.lines.len() as u32;
            if lines.is_empty() {
                batch.paint_once();
            }
            let corners = calls.iter().map(|calls| fill.corners_of(calls)).max();
            batch.ease(corners.unwrap_or(0));
            (calls, lines)
        });
        let (calls, splits): (Vec<_>, Vec<_>) = runs.unzip();
        if fill.is_crowded() {
            return Err(full(TooMuch::Things));
        }
        let Fill {
            corners,
            coats,
            stops,
            lines,
            calls: draws,
            ..
        } = fill;

        let drawn = calls.iter().map(|calls: &Vec<Range<usize>>| {
            let draws = calls.iter().flat_map(|calls| &draws[calls.clone()]);
            draws.flat_map(Call::reads).collect()
        });
        let drawn: Vec<_> = drawn.collect();
        let memory = Memory::new(&layout, &drawn, room.bytes);
        let much = TooMuch::Bytes(memory.bytes);
        if memory.bytes > room.bytes && (saves.any() || !much.stays(before)) {
            return Err(full(much));
        }

        let mut data = Turns::new(&self.device);
        let turns = layout.stages.iter().map(|stage| match stage {
            Stage::Images(batch) => data.turns(batch),
            _ => Vec::new(),
        });
        let turns = turns.collect();
        // Every draw can read all of these, so none can be divided.
        let (works, numbers) = (layout.data(), &layout.works.numbers);
        let lists: [&[u8]; 5] = [
            bytemuck::cast_slice(&works),
            bytemuck::cast_slice(numbers),
            bytemuck::cast_slice(&coats),
            bytemuck::cast_slice(&stops),
            &data.bytes,
        ];
        let limits = self.device.limits();
        let largest = (limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        if lists.iter().any(|list| list.len() as u64 > largest) {
            return Err(full(TooMuch::Things));
        }

        // Then all that the device needs before it starts. If this isn't all of
        // the picture, whatever was painted before goes first.
        if studies > 0 || block != job.subject.block() {
            self.pool.wait(&[]);
        }
        self.tools.want(&layout, &draws);
        self.textures.finish(&self.tools.bindings);
        let (onto, corner) = match &job.subject {
            Subject::Picture(_) => (None, [0; 2]),
            Subject::Study(study) => {
                let (kind, size) = study.texture();
                let (bindings, textures) = (&self.tools.bindings, &self.textures);
                let still = || self.pool.still(bindings, textures, kind, size);
                let texture = Arc::clone(job.texture.get_or_insert_with(still));
                (Some(texture), study.whole().min.map(|at| -at))
            }
        };
        let [works, numbers, coats, stops, data] = lists;
        let storage = wgpu::BufferUsages::STORAGE;
        let works = self.buffer("works", works, storage);
        let numbers = self.buffer("numbers", numbers, storage);
        let watched = self.tools.workshop.looks.watch(&layout.works.list);
        let device = &self.device;
        let painting = Painting {
            layout: &layout,
            draws: &draws,
            corners: Portions::new(device, "corners", &corners, most),
            lines: Portions::new(device, "lines", &lines, most),
            artwork: Portions::new(device, "artwork", &layout.tones.corners, most),
            turn: self.turn(
                &self.buffer("turns", data, wgpu::BufferUsages::UNIFORM),
                &self.buffer("coats", coats, storage),
                &self.buffer("stops", stops, storage),
            ),
            works: self.tools.workshop.shared(&works, &numbers),
            watched: watched.as_ref(),
            calls,
            memory,
            splits,
            turns,
            tools: &self.tools,
            textures: &self.textures,
            studies: &job.inputs,
            pool: &mut self.pool,
        };

        let mut recorder = Recorder::new(&self.device, &self.queue, to.name);
        let painted = painting.record(&mut recorder);
        let part = job.subject.part(block).moved(corner);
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

/// What the shaders have to know about each turn, one after another.
struct Turns {
    bytes: Vec<u8>,
    step: usize,
}

impl Turns {
    fn new(device: &wgpu::Device) -> Self {
        let step = device.limits().min_uniform_buffer_offset_alignment as usize;
        Self {
            bytes: Vec::new(),
            step: size_of::<TurnData>().next_multiple_of(step),
        }
    }

    fn push(&mut self, turn: &TurnData) -> u32 {
        let at = self.bytes.len();
        self.bytes.extend(bytemuck::bytes_of(turn));
        self.bytes.resize(at + self.step, 0);
        at as u32
    }

    /// The turns that finish a batch.
    fn turns(&mut self, batch: &Batch) -> Vec<Turn> {
        let shifts = shifts(batch.passes);
        let count = batch.sheets[0].count as usize;
        let turns = (0..batch.passes).step_by(count).map(|first| {
            let these = first..batch.passes.min(first + count);
            let passes = these.len() as u32;
            let sheets = 0..batch.sheets.len();
            let data = sheets.map(|sheet| {
                self.push(&TurnData::new(&batch.sheets, sheet, &shifts, these.clone()))
            });
            let data = data.collect();
            Turn { passes, data }
        });
        turns.collect()
    }
}

#[cfg(test)]
mod tests;
