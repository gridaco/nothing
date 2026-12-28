//! Runs a plan on the device.
mod artwork;
mod filter;
mod jobs;
mod painting;
mod prepared;
mod sheets;
mod strip;

use crate::{
    average::{Averager, PICTURE, Quality, TurnData},
    bindings::Bindings,
    carrier::{Carrier, Part},
    cut::Cuts,
    fill::{Call, Lists, pipelines::Pipelines},
    look::Answer,
    mark::Press,
    plan::{
        Room,
        layout::{Layout, Stage},
        study::Subject,
    },
    pool::Pool,
    portions::{Portions, Triangles},
    recorder::{self, Recorder},
    sheet::ROOM,
    split::Splitter,
    textures::Textures,
    works::{Tool, Workshop},
};
use anyhow::{Context, Result, ensure};
use jobs::{Job, Unpainted, Window};
use nothing_picture::{Picture, Pixels, Shader, Shared};
use painting::Painting;
use prepared::Prepared;
use sheets::Geometry;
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
    carrier: Carrier,
    lists: Lists,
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
    fn want(&mut self, layout: &Layout, draws: &[Call], single: bool) {
        self.pipelines
            .want(draws.iter().map(|call| call.pipeline), single);
        for call in layout.tones.calls.iter().flatten() {
            self.press.want(call.lay);
        }
        let album = (layout.stages.iter()).any(|stage| matches!(stage, Stage::Album(_)));
        let tools = layout.works.list.iter().map(|work| work.tool);
        self.workshop
            .want(tools.chain(album.then_some(Tool::Halve)));
    }

    /// What all draws of a turn share: the turn, the coats, and their stops.
    fn turn(&self, device: &wgpu::Device, [turns, coats, stops]: [Part; 3]) -> wgpu::BindGroup {
        let one = size_of::<TurnData>() as u64;
        let resources = [
            turns.binding(Some(one)),
            coats.binding(None),
            stops.binding(None),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a turn"),
            layout: &self.bindings.turn,
            entries: &entries,
        })
    }
}

impl Painter {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            tools: Tools::new(device),
            cuts: Cuts::default(),
            textures: Textures::new(device, queue),
            pool: Pool::new(device),
            carrier: Carrier::new(device),
            lists: Lists::default(),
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
        self.carrier = Carrier::new(&self.device);
        self.lists = Lists::default();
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
        self.paint_corner(picture, picture.size, quality, name)
    }

    /// The same, but only so many of its columns and rows, from the upper left
    /// corner on. Past them the texture stays empty. This saves the time for what
    /// nobody gets to see.
    pub fn paint_corner(
        &mut self,
        picture: &Picture,
        corner: [u32; 2],
        quality: Quality,
        name: &str,
    ) -> Result<wgpu::Texture> {
        self.paint_within((picture, corner), quality, name, Room::of(ROOM))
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

    /// A texture with the colors of a movie's frame, for the pictures and for
    /// all work that the device gets from now on. They are stored sRGB. The frame
    /// has to be a [`Format::Video`](nothing_picture::Format::Video).
    pub fn develop(&mut self, frame: &Pixels) -> wgpu::Texture {
        let mut recorder = Recorder::new(&self.device, &self.queue, "a movie");
        let carrier = &mut self.carrier;
        let texture = self.textures.develop(&mut recorder, carrier, frame);
        recorder.hand_in();
        self.carrier.rest();
        texture
    }

    fn paint_within(
        &mut self,
        (picture, corner): (&Picture, [u32; 2]),
        quality: Quality,
        name: &str,
        room: Room,
    ) -> Result<wgpu::Texture> {
        self.textures.passes = quality.passes();
        let painted = self.render(picture, corner, quality, name, room);
        // A picture that isn't painted must leave nothing behind either.
        self.cuts.sweep();
        self.textures.sweep();
        self.tools.workshop.looks.sweep();
        painted
    }

    fn render(
        &mut self,
        picture: &Picture,
        corner: [u32; 2],
        quality: Quality,
        name: &str,
        room: Room,
    ) -> Result<wgpu::Texture> {
        let texture = self.target(picture.size)?;
        let view = texture.create_view(&Default::default());
        let to = Destination { name, view };
        self.on(&to, (picture, corner), quality, room)?;
        Ok(texture)
    }

    fn target(&self, [width, height]: [u32; 2]) -> Result<wgpu::Texture> {
        ensure!(width > 0 && height > 0, "a picture without pixels");
        ensure!(
            width.max(height) <= self.device.limits().max_texture_dimension_2d,
            "a picture of {width} x {height} pixels exceeds the device's texture limit"
        );
        #[cfg(test)]
        crate::testing::cost::target(u64::from(width) * u64::from(height) * 4);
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
        Ok(texture)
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
        if !self.textures.grids.is_empty() {
            self.supply(quality, to.name, job.room.beside(studies))?;
        }
        self.record(job, window, studies, to, prepared);
        Ok(())
    }

    fn record(
        &mut self,
        job: &mut Job<'_>,
        window: Window,
        studies: u64,
        to: &Destination<'_>,
        prepared: Prepared,
    ) {
        let Prepared { layout, draws, .. } = &prepared;
        // If this isn't all that is painted of the picture, whatever was painted
        // before goes first.
        if studies > 0 || window.block != job.all {
            self.pool.wait(&[]);
        } else if prepared.direct {
            // The sources may just have left their working surfaces here.
            // On a smaller budget let them go before evicting a needed grid.
            let kept = self.pool.bytes();
            if kept + self.textures.reserved_grids() > job.room.bytes {
                self.pool.wait(&[]);
            }
            self.textures
                .fit_grids(job.room.bytes.saturating_sub(self.pool.bytes()));
        }
        let mut recorder = Recorder::new(&self.device, &self.queue, to.name);
        (self.textures).finish(&self.tools.bindings, &mut recorder, &mut self.carrier);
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
        let part = window.block.moved(corner);
        let onto = onto.as_ref().map_or(&to.view, |texture| &texture.view);
        self.tools.want(layout, draws, prepared.direct);
        let [works, numbers, ..] = prepared.data();
        let does_works =
            (layout.stages.iter()).any(|stage| matches!(stage, Stage::Works(_) | Stage::Album(_)));
        let works = does_works.then(|| {
            let [works, numbers] = [("works", works), ("numbers", numbers)].map(|(name, data)| {
                self.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some(name),
                        contents: something(data),
                        usage: wgpu::BufferUsages::STORAGE,
                    })
            });
            self.tools.workshop.shared(&works, &numbers)
        });
        let watched = self.tools.workshop.looks.watch(&layout.works.list);
        let mut load = self.carrier.load(prepared.bytes());
        let most = job.room.corners;
        let geometry = Geometry::new(&prepared, &self.tools, &self.device, &mut load, most);
        let marks = &prepared.lists.marks;
        let strips = Triangles::new(&mut load, &marks.corners, &marks.triangles, most);
        let copies = Portions::new(&mut load, &marks.copies, most);
        load.send(&mut recorder);
        let painting = Painting {
            prepared: &prepared,
            geometry,
            strips,
            copies,
            works,
            watched: watched.as_ref(),
            tools: &self.tools,
            textures: &self.textures,
            studies: &job.inputs,
            pool: &mut self.pool,
        };

        if let Some(painted) = painting.record(&mut recorder, prepared.whole.then_some(onto)) {
            let averager = &self.tools.averager;
            averager.settle(&mut recorder, &painted, onto, &part, job.is_new);
        }
        let answer = watched.map(|watched| watched.ask(&mut recorder));
        let answer = answer.map(|answer| (to.name.to_owned(), answer));
        self.answers.extend(answer);
        recorder.hand_in();
        self.pool.rest();
        self.carrier.rest();
        self.lists = prepared.lists.again();
    }
}

/// A device refuses to bind nothing at all, or less than one thing. None of them
/// is larger than a turn.
fn something(data: &[u8]) -> &[u8] {
    match data {
        [] => &[0; size_of::<TurnData>()],
        bytes => bytes,
    }
}

/// Where a picture goes, and what it is called.
struct Destination<'p> {
    name: &'p str,
    view: wgpu::TextureView,
}

#[cfg(test)]
mod tests;
