//! Runs a plan on the device.
use crate::{
    average::{Averager, PICTURE, Quality, Turn, shifts},
    cut::Cuts,
    fill::{Call, Fill, Share, Source, brush::Brushes},
    lens::Album,
    mark::{Press, TONE},
    pixels::Block,
    plan::{Plan, batch::Batch, layout::Layout, nodes::nodes},
    pool::{Finished, Kind, Pool, STILL, Sheet},
    sheet::{LONGEST, ROOM, Shelf},
    textures::Textures,
    works::{From, Workshop},
};
use anyhow::{Result, ensure};
use nothing_picture::Picture;
use std::{ops::Range, rc::Rc};
use wgpu::util::DeviceExt;

/// Paints pictures, and keeps what the next one can use again.
pub struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    cuts: Cuts,
    textures: Textures,
    brushes: Brushes,
    press: Press,
    workshop: Workshop,
    averager: Averager,
    pool: Pool,
}

impl Painter {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let brushes = Brushes::new(device);
        Self {
            cuts: Cuts::default(),
            textures: Textures::new(device, queue),
            press: Press::new(device, &brushes.layouts),
            workshop: Workshop::new(device, &brushes.layouts),
            averager: Averager::new(device, &brushes.layouts),
            brushes,
            pool: Pool::new(device),
            device: device.clone(),
            queue: queue.clone(),
        }
    }

    /// Paint a picture on a texture of its size. The colors are stored sRGB,
    /// multiplied by their alpha.
    pub fn paint(&mut self, picture: &Picture, quality: Quality) -> Result<wgpu::Texture> {
        self.paint_within(picture, quality, ROOM)
    }

    /// `room` is how many pixels an image can have.
    fn paint_within(
        &mut self,
        picture: &Picture,
        quality: Quality,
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
        self.windows(picture, quality, room, &texture)?;
        self.cuts.sweep();
        self.textures.sweep();
        self.pool.rest();
        Ok(texture)
    }

    /// Paint a picture on a texture. Where that takes more room at once than
    /// there is, it is divided into windows that are painted one by one.
    fn windows(
        &mut self,
        picture: &Picture,
        quality: Quality,
        room: u64,
        texture: &wgpu::Texture,
    ) -> Result<()> {
        let to = texture.create_view(&Default::default());
        let mut first = true;
        let mut waiting = vec![Block {
            min: [0; 2],
            size: picture.size,
        }];
        while let Some(window) = waiting.pop() {
            // Brushes look at two points in a row for each pixel.
            if window.size.iter().all(|&side| side * 2 <= LONGEST) {
                // Where a blur reads far around a small window, it would do so
                // around half of it, too.
                let is_small = window.count() * 4 <= room;
                let allowed = if is_small { room * 2 } else { room };
                if self.window(picture, window, quality, allowed, (&to, first)) {
                    first = false;
                    continue;
                }
                let [width, height] = picture.size;
                ensure!(
                    window.count() * 64 > room,
                    "a picture of {width} x {height} pixels with too much on it"
                );
            }
            let [one, other] = window.halves();
            waiting.extend([other, one]);
        }
        Ok(())
    }

    /// Paint the part of a picture that lies in a window, unless an image that
    /// this takes has no room.
    fn window(
        &mut self,
        picture: &Picture,
        window: Block,
        quality: Quality,
        room: u64,
        (to, first): (&wgpu::TextureView, bool),
    ) -> bool {
        // First everything that needs no device.
        let nodes = nodes(picture, &window, &mut self.cuts);
        let plan = Plan::new(&nodes, window);
        if !plan.fits(room) {
            return false;
        }
        let Some(layout) = Layout::new(&plan, quality, &mut self.textures) else {
            return false;
        };
        let mut fill = Fill::new(&plan, &layout.images, &layout.stills, &mut self.textures);
        let batches = || layout.rounds.iter().flat_map(|round| &round.batches);
        let calls: Vec<Vec<_>> = batches()
            .map(|batch| batch.runs.iter().map(|run| fill.run(run)).collect())
            .collect();
        let Fill {
            corners,
            coats,
            stops,
            calls: draws,
            ..
        } = fill;

        // Then all that the device needs before it starts.
        for draw in &draws {
            self.brushes.want(draw.brush);
        }
        for call in layout.tones.calls.iter().flatten() {
            self.press.want(call.lay);
        }
        for work in &layout.works.list {
            self.workshop.want(work.tool);
        }
        for album in layout.rounds.iter().flat_map(|round| &round.albums) {
            album.halves().for_each(|tool| self.workshop.want(tool));
        }
        self.textures.finish(&self.brushes.layouts);
        let mut turns = Turns::new(&self.device);
        let sheets: Vec<_> = batches()
            .map(|batch| self.sheets(batch, &mut turns))
            .collect();
        let still = |size, copies| {
            let format = STILL;
            (Kind { format, copies }, size)
        };
        let tones = layout.tones.shelves.iter().map(|shelf| {
            let (format, copies) = (TONE, 0);
            (Kind { format, copies }, shelf.size)
        });
        let sizes = tones.chain(layout.rounds.iter().flat_map(|round| {
            let batches = round.batches.iter().map(|batch| batch.sheets[0].size);
            let albums = round.albums.iter();
            let albums = albums.map(|album| still(album.shelf.size, album.copies));
            let shelves = round.shelves.iter().map(|shelf| shelf.size);
            let batches = batches.map(|size| still(size, 0)).chain(albums);
            batches.chain(shelves.map(|size| still(size, 0)))
        }));
        let finished = sizes
            .map(|(kind, size)| {
                let layouts = &self.brushes.layouts;
                self.pool.still(layouts, &self.textures, kind, size)
            })
            .collect();
        let storage = wgpu::BufferUsages::STORAGE;
        let works = self.buffer("works", &layout.data(), storage);
        let numbers = self.buffer("numbers", &layout.works.numbers, storage);
        let painting = Painting {
            painter: self,
            layout: &layout,
            corners: self.buffer("corners", &corners, wgpu::BufferUsages::VERTEX),
            artwork: self.buffer("artwork", &layout.tones.corners, wgpu::BufferUsages::VERTEX),
            draws: &draws,
            turn: self.turn(
                &self.buffer("turns", &turns.bytes, wgpu::BufferUsages::UNIFORM),
                &self.buffer("coats", &coats, storage),
                &self.buffer("stops", &stops, storage),
            ),
            works: self.workshop.shared(&works, &numbers),
            finished,
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("picture"),
            });
        let mut texture_of = 0..;
        for (shelf, to) in layout.tones.shelves.iter().zip(&mut texture_of) {
            painting.tones(&mut encoder, shelf, to);
        }
        let mut each = sheets.iter().zip(&calls);
        for round in &layout.rounds {
            for batch in &round.batches {
                if let (Some((sheets, calls)), Some(to)) = (each.next(), texture_of.next()) {
                    painting.batch(&mut encoder, batch, sheets, calls, to);
                }
            }
            for (album, to) in round.albums.iter().zip(&mut texture_of) {
                painting.shelf(&mut encoder, &album.shelf, to);
                painting.copies(&mut encoder, album, to);
            }
            for (shelf, to) in round.shelves.iter().zip(&mut texture_of) {
                painting.shelf(&mut encoder, shelf, to);
            }
        }
        let painted = &painting.finished[layout.stills[0].texture];
        (self.averager).settle(&mut encoder, painted, to, &window, first);
        self.queue.submit([encoder.finish()]);
        true
    }

    /// Get the sheets for a batch, and what the shaders have to know about each
    /// of its turns.
    fn sheets(&mut self, batch: &Batch, turns: &mut Turns) -> Sheets {
        let layouts = &self.brushes.layouts;
        let sheets: Vec<_> = (batch.sheets.iter())
            .map(|tiles| self.pool.sheet(layouts, tiles.sheet()))
            .collect();
        let shifts = shifts(batch.passes);
        let count = batch.sheets[0].count as usize;
        let turns = (0..batch.passes).step_by(count).map(|first| {
            let these = first..batch.passes.min(first + count);
            let each = sheets.iter().enumerate().map(|(here, sheet)| {
                let these = these.clone();
                turns.push(&Turn::new(&batch.sheets, here, sheet.size, &shifts, these))
            });
            let each = each.collect();
            (these.len() as u32, each)
        });
        Sheets {
            turns: turns.collect(),
            sheets,
        }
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
            size: wgpu::BufferSize::new(size_of::<Turn>() as u64),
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
            layout: &self.brushes.layouts.turn,
            entries: &entries,
        })
    }
}

/// The sheets of a batch.
struct Sheets {
    sheets: Vec<Rc<Sheet>>,
    /// How many passes each turn has, and where the data for each sheet
    /// starts.
    turns: Vec<(u32, Vec<u32>)>,
}

/// The data that shaders share, one after another.
struct Turns {
    bytes: Vec<u8>,
    step: usize,
}

impl Turns {
    fn new(device: &wgpu::Device) -> Self {
        let step = device.limits().min_uniform_buffer_offset_alignment as usize;
        Self {
            bytes: Vec::new(),
            step: size_of::<Turn>().next_multiple_of(step),
        }
    }

    fn push(&mut self, turn: &Turn) -> u32 {
        let at = self.bytes.len();
        self.bytes.extend(bytemuck::bytes_of(turn));
        self.bytes.resize(at + self.step, 0);
        at as u32
    }
}

/// Everything that a picture is painted with.
struct Painting<'p> {
    painter: &'p Painter,
    layout: &'p Layout,
    corners: wgpu::Buffer,
    /// The corners of all marks.
    artwork: wgpu::Buffer,
    draws: &'p [Call],
    turn: wgpu::BindGroup,
    works: wgpu::BindGroup,
    /// The textures with finished pixels, or that will have some.
    finished: Vec<Rc<Finished>>,
}

impl Painting<'_> {
    /// Paint the images of a batch and average them on a texture.
    fn batch(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        batch: &Batch,
        sheets: &Sheets,
        calls: &[Range<usize>],
        to: usize,
    ) {
        for (number, (passes, data)) in sheets.turns.iter().enumerate() {
            for (run, calls) in batch.runs.iter().zip(calls) {
                let mut pass = begin(encoder, &sheets.sheets[run.sheet], run.fresh);
                pass.set_bind_group(0, &self.turn, &[data[run.sheet]]);
                pass.set_vertex_buffer(0, self.corners.slice(..));
                for call in &self.draws[calls.clone()] {
                    self.draw(&mut pass, call, &sheets.sheets, run.sheet, *passes);
                }
            }
            self.painter.averager.average(
                encoder,
                (&self.turn, data[0]),
                &sheets.sheets[0],
                &self.finished[to],
                number == 0,
            );
        }
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        call: &Call,
        sheets: &[Rc<Sheet>],
        here: usize,
        passes: u32,
    ) {
        pass.set_pipeline(self.painter.brushes.pipeline(call.brush));
        pass.set_stencil_reference(call.masks);
        let source = match call.source {
            Source::Nothing => None,
            Source::Pixels(number) => Some(self.painter.textures.pixels(number)),
            Source::Still(texture) => Some(&self.finished[texture].pixels),
            Source::Shown => Some(&sheets[here + 1].samples),
            Source::Below => Some(&sheets[here - 1].samples),
        };
        if let Some(source) = source {
            pass.set_bind_group(1, source, &[]);
        }
        let share = match call.share {
            Share::All => None,
            Share::Tone(texture) => Some(&self.finished[texture].tone),
            Share::Weight => Some(&sheets[here + 1].samples),
        };
        if let Some(share) = share {
            pass.set_bind_group(2, share, &[]);
        }
        pass.draw(call.corners.clone(), 0..passes);
    }

    /// Lay the artwork of all marks of a shelf.
    fn tones(&self, encoder: &mut wgpu::CommandEncoder, shelf: &Shelf, to: usize) {
        let to = &self.finished[to];
        let taken = self.painter.pool.taken(to.size);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tones"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &to.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &taken,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let [width, height] = shelf.size;
        pass.set_viewport(0., 0., width as f32, height as f32, 0., 1.);
        pass.set_vertex_buffer(0, self.artwork.slice(..));
        for (number, [x, y], [width, height]) in self.layout.tones.boxes(shelf) {
            pass.set_scissor_rect(x, y, width, height);
            for call in &self.layout.tones.calls[number] {
                pass.set_pipeline(self.painter.press.pipeline(call.lay));
                pass.set_bind_group(0, self.painter.textures.pixels(call.artwork), &[]);
                pass.draw(call.corners.clone(), 0..1);
            }
        }
    }

    /// Do all works of a shelf.
    fn shelf(&self, encoder: &mut wgpu::CommandEncoder, shelf: &Shelf, to: usize) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("works"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.finished[to].view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        });
        pass.set_bind_group(0, &self.works, &[]);
        let read = |from: From| match from {
            From::Pixels(number) => self.painter.textures.pixels(number),
            _ => {
                let place = self.layout.place(from).unwrap_or_default();
                &self.finished[place.texture].pixels
            }
        };
        for &(number, [x, y]) in &shelf.boxes {
            let work = &self.layout.works.list[number];
            let [width, height] = work.size;
            pass.set_pipeline(self.painter.workshop.pipeline(work.tool));
            pass.set_scissor_rect(x, y, width, height);
            pass.set_bind_group(1, read(work.from), &[]);
            if let Some(place) = work.other.and_then(|other| self.layout.place(other)) {
                pass.set_bind_group(2, &self.finished[place.texture].tone, &[]);
            }
            let number = number as u32;
            pass.draw(0..3, number..number + 1);
        }
    }

    /// Make the smaller copies of an album.
    fn copies(&self, encoder: &mut wgpu::CommandEncoder, album: &Album, to: usize) {
        for (tool, copy) in album.halves().zip(&self.finished[to].copies) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a smaller copy"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &copy.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations::default(),
                })],
                ..Default::default()
            });
            pass.set_pipeline(self.painter.workshop.pipeline(tool));
            pass.set_bind_group(0, &self.works, &[]);
            pass.set_bind_group(1, &copy.source, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn begin<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    sheet: &Sheet,
    fresh: bool,
) -> wgpu::RenderPass<'e> {
    // Masks and depths are only of use within one run.
    fn once<T>(clear: T) -> Option<wgpu::Operations<T>> {
        Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(clear),
            store: wgpu::StoreOp::Discard,
        })
    }
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("sheet"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &sheet.color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if fresh {
                    wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                } else {
                    wgpu::LoadOp::Load
                },
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &sheet.depth,
            depth_ops: once(1.),
            stencil_ops: once(0),
        }),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests;
