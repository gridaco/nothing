//! Runs a plan on the device.
mod painting;

use crate::{
    average::{Averager, PICTURE, Quality, TurnData, shifts},
    cut::Cuts,
    fill::{Call, Fill, brush::Brushes},
    mark::Press,
    pixels::Block,
    plan::{
        Plan, Room,
        batch::Batch,
        layout::{Layout, Stage},
        nodes::Nodes,
    },
    pool::Pool,
    recorder::Recorder,
    sheet::{LONGEST, ROOM},
    split::Splitter,
    textures::Textures,
    works::{Tool, Workshop},
};
use anyhow::{Result, ensure};
use nothing_picture::Picture;
use painting::{Painting, Turn};
use wgpu::util::DeviceExt;

/// Paints pictures, and keeps what the next one can use again.
pub struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    tools: Tools,
    cuts: Cuts,
    textures: Textures,
    pool: Pool,
}

/// What the device is told to do. Each part of it is made when a picture needs
/// it for the first time.
struct Tools {
    brushes: Brushes,
    press: Press,
    workshop: Workshop,
    splitter: Splitter,
    averager: Averager,
}

impl Tools {
    fn new(device: &wgpu::Device) -> Self {
        let brushes = Brushes::new(device);
        Self {
            press: Press::new(device, &brushes.layouts),
            workshop: Workshop::new(device, &brushes.layouts),
            splitter: Splitter::new(device),
            averager: Averager::new(device, &brushes.layouts),
            brushes,
        }
    }

    /// Make ready what a window needs.
    fn want(&mut self, layout: &Layout, draws: &[Call]) {
        for draw in draws {
            self.brushes.want(draw.brush);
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
    pub fn paint(
        &mut self,
        picture: &Picture,
        quality: Quality,
        name: &str,
    ) -> Result<wgpu::Texture> {
        self.paint_within(picture, quality, name, ROOM)
    }

    /// `room` is how many pixels an image can have.
    fn paint_within(
        &mut self,
        picture: &Picture,
        quality: Quality,
        name: &str,
        room: u64,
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
        });
        let view = texture.create_view(&Default::default());
        let to = Destination { name, view };
        let fits = Room::savings(room).any(|room| self.windows(picture, quality, room, &to));
        self.cuts.sweep();
        self.textures.sweep();
        ensure!(
            fits,
            "a picture of {width} x {height} pixels with too much on it"
        );
        Ok(texture)
    }

    /// Paint a picture on a texture. Where that takes more room at once than
    /// there is, it is divided into windows that are painted one by one, unless
    /// that doesn't help.
    fn windows(
        &mut self,
        picture: &Picture,
        quality: Quality,
        room: Room,
        to: &Destination<'_>,
    ) -> bool {
        let mut first = true;
        let mut waiting = vec![Block {
            min: [0; 2],
            size: picture.size,
        }];
        while let Some(window) = waiting.pop() {
            // Brushes look at two points in a row for each pixel.
            if window.size.iter().all(|&side| side * 2 <= LONGEST) {
                if self.window(picture, window, quality, room, (to, first)) {
                    first = false;
                    continue;
                }
                if room.is_plenty(&window) {
                    return false;
                }
            }
            let [one, other] = window.halves();
            waiting.extend([other, one]);
        }
        true
    }

    /// Paint the part of a picture that lies in a window, unless an image that
    /// this takes has no room.
    fn window(
        &mut self,
        picture: &Picture,
        window: Block,
        quality: Quality,
        room: Room,
        (to, first): (&Destination<'_>, bool),
    ) -> bool {
        // First everything that needs no device.
        let nodes = Nodes::new(picture, &window, &mut self.cuts);
        let plan = Plan::new(&nodes, window, room);
        if !plan.fits(room) {
            return false;
        }
        let Some(mut layout) = Layout::new(&plan, quality, &mut self.textures) else {
            return false;
        };
        let mut fill = Fill::new(&plan, &layout.images, &layout.stills, &mut self.textures);
        let runs = layout.stages.iter_mut().map(|stage| {
            let Stage::Images(batch) = stage else {
                return Default::default();
            };
            let first = fill.lines.len() as u32;
            let calls = batch.runs.iter().map(|run| fill.run(run)).collect();
            let lines = first..fill.lines.len() as u32;
            if lines.is_empty() {
                batch.paint_once();
            }
            (calls, lines)
        });
        let (calls, splits) = runs.unzip();
        let Fill {
            corners,
            coats,
            stops,
            lines,
            calls: draws,
            ..
        } = fill;

        // Then all that the device needs before it starts.
        self.tools.want(&layout, &draws);
        self.textures.finish(&self.tools.brushes.layouts);
        let mut data = Turns::new(&self.device);
        let turns = layout.stages.iter().map(|stage| match stage {
            Stage::Images(batch) => data.turns(batch),
            _ => Vec::new(),
        });
        let turns = turns.collect();
        let storage = wgpu::BufferUsages::STORAGE;
        let works = self.buffer("works", &layout.data(), storage);
        let numbers = self.buffer("numbers", &layout.works.numbers, storage);
        let painting = Painting {
            layout: &layout,
            draws: &draws,
            corners: self.buffer("corners", &corners, wgpu::BufferUsages::VERTEX),
            lines: self.buffer("lines", &lines, wgpu::BufferUsages::VERTEX),
            artwork: self.buffer("artwork", &layout.tones.corners, wgpu::BufferUsages::VERTEX),
            turn: self.turn(
                &self.buffer("turns", &data.bytes, wgpu::BufferUsages::UNIFORM),
                &self.buffer("coats", &coats, storage),
                &self.buffer("stops", &stops, storage),
            ),
            works: self.tools.workshop.shared(&works, &numbers),
            calls,
            splits,
            turns,
            tools: &self.tools,
            textures: &self.textures,
            pool: &mut self.pool,
        };

        let mut recorder = Recorder::new(&self.device, &self.queue, to.name);
        let painted = painting.record(&mut recorder);
        let averager = &self.tools.averager;
        averager.settle(&mut recorder, &painted, &to.view, &window, first);
        recorder.hand_in();
        self.pool.rest();
        true
    }

    fn buffer<T: bytemuck::Pod>(
        &self,
        label: &str,
        contents: &[T],
        usage: wgpu::BufferUsages,
    ) -> wgpu::Buffer {
        // A device refuses to bind nothing at all, or less than one thing.
        let contents = match bytemuck::cast_slice(contents) {
            [] => &[0; 256],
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
            layout: &self.tools.brushes.layouts.turn,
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
