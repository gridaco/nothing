//! Records what the device has to do for a window, stage by stage.
use super::{Tools, prepared::Prepared};
use crate::{
    fill::{Call, Share, Source},
    lens::Album,
    look::Watched,
    mark::{Lay, TAKEN},
    plan::{batch::Batch, layout::Stage},
    pool::{Finished, Kind, Pool, Sheet},
    portions::{Portions, Triangles},
    recorder::Recorder,
    sheet::{DEPTH, LONGEST, Shelf},
    split::SPLIT,
    textures::Textures,
    works::{From, Tool},
};
use std::sync::Arc;

/// Everything that a window is painted with.
pub(super) struct Painting<'p> {
    pub(super) tools: &'p Tools,
    pub(super) textures: &'p Textures,
    /// What looks read that is painted already.
    pub(super) studies: &'p [Arc<Finished>],
    pub(super) pool: &'p mut Pool,
    pub(super) prepared: &'p Prepared,
    pub(super) triangles: Triangles,
    /// Where all that is painted begins and ends.
    pub(super) lines: Portions,
    /// What lays all marks.
    pub(super) strips: Triangles,
    pub(super) copies: Portions,
    /// What all draws share.
    pub(super) turn: wgpu::BindGroup,
    /// What all works share, if there are any.
    pub(super) works: Option<wgpu::BindGroup>,
    /// Authors' shaders, if there are any.
    pub(super) watched: Option<&'p Watched>,
}

/// The textures with finished pixels, as long as something reads them.
#[derive(Default)]
struct There(Vec<Option<Arc<Finished>>>);

impl There {
    fn at(&self, texture: usize) -> &Finished {
        let there = self.0[texture].as_deref();
        there.expect("a stage reads what others have finished")
    }
}

impl Painting<'_> {
    /// Record all stages. The window is on the texture that this returns.
    pub(super) fn record(mut self, recorder: &mut Recorder<'_>) -> Arc<Finished> {
        let Prepared { layout, memory, .. } = self.prepared;
        let mut there = There::default();
        for (number, stage) in layout.stages.iter().enumerate() {
            if memory.waits[number] {
                recorder.hand_in();
                self.pool.wait(&stage.takes());
            }
            let (kind, size) = stage.texture();
            let bindings = &self.tools.bindings;
            let to = self.pool.still(bindings, self.textures, kind, size);
            match stage {
                Stage::Tones(shelf) => self.tones(recorder, shelf, &to),
                Stage::Images(batch) => self.batch(recorder, (number, batch), &there, &to),
                Stage::Album(album) => self.album(recorder, album, &there, &to),
                Stage::Works(shelf) => self.shelf(recorder, shelf, &there, &to.view),
            }
            there.0.push(Some(to));
            for &texture in &memory.done[number] {
                there.0[texture] = None;
            }
        }
        let window = &layout.stills[0];
        debug_assert_eq!(window.at, [0; 2], "it has a texture for itself");
        let window = there.0[window.texture].take();
        window.expect("the picture itself is there at the end")
    }

    /// Paint the images of a batch and average them on a texture.
    fn batch(
        &mut self,
        recorder: &mut Recorder<'_>,
        (number, batch): (usize, &Batch),
        there: &There,
        to: &Finished,
    ) {
        let Prepared {
            draws,
            calls,
            splits,
            turns,
            ..
        } = self.prepared;
        let bindings = &self.tools.bindings;
        let (kind, size) = (Kind::plain(SPLIT), batch.sheets[0].size);
        let split = self.pool.still(bindings, self.textures, kind, size);
        (self.tools.splitter).split(recorder, &self.lines, &splits[number], &split);
        for (count, turn) in turns[number].iter().enumerate() {
            let mut sheets: Vec<Option<Arc<Sheet>>> = batch.sheets.iter().map(|_| None).collect();
            for (run, calls) in batch.runs.iter().zip(&calls[number]) {
                let size = batch.sheets[run.sheet].sheet();
                if run.fresh {
                    sheets[run.sheet] = Some(self.pool.sheet(bindings, size));
                }
                let depth = self.pool.depth(Kind::sampled(DEPTH), size);
                let depth = Some(fresh(&depth, Some(0)));
                let sheet = sheet(&sheets, run.sheet);
                let mut pass = recorder.pass("sheet", &sheet.color, run.fresh, depth);
                // See `SIDE` in `fill.wgsl`.
                let side = LONGEST as f32;
                pass.set_viewport(0., 0., side, side, 0., 1.);
                pass.set_bind_group(0, &self.turn, &[turn.data[run.sheet]]);
                let mut set = None;
                for call in &draws[calls.clone()] {
                    let sheets = (&*sheets, run.sheet);
                    self.set(&mut pass, call, sheets, (there, &split));
                    let passes = 0..turn.passes;
                    (self.triangles).draw(&mut pass, &call.triangles, &mut set, &passes);
                }
                // No other image shows what these have shown.
                if let Some(shown) = sheets.get_mut(run.sheet + 1) {
                    *shown = None;
                }
            }
            let turn = (&self.turn, turn.data[0]);
            let averager = &self.tools.averager;
            let from = (sheet(&sheets, 0), &*split);
            averager.average(recorder, turn, from, to, count == 0);
        }
    }

    /// Set all that a call needs, except for its corners.
    fn set(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        call: &Call,
        (sheets, here): (&[Option<Arc<Sheet>>], usize),
        (there, split): (&There, &Finished),
    ) {
        pass.set_pipeline(self.tools.pipelines.get(call.pipeline));
        pass.set_stencil_reference(call.masks);
        let source = match call.source {
            Source::Nothing => None,
            Source::Pixels(number) => Some(self.textures.pixels(number)),
            Source::Still(texture) => Some(&there.at(texture).pixels),
            Source::Shown => Some(&sheet(sheets, here + 1).samples),
            Source::Below => Some(&sheet(sheets, here - 1).samples),
            Source::Split => Some(&split.pixels),
        };
        pass.set_bind_group(1, source, &[]);
        let share = match call.share {
            Share::All => None,
            Share::Tone(texture) => Some(&there.at(texture).tone),
            Share::Weight => Some(&sheet(sheets, here + 1).samples),
            Share::Below => Some(&sheet(sheets, here - 1).samples),
        };
        pass.set_bind_group(2, share, &[]);
    }

    /// Lay the artwork of all marks of a shelf.
    fn tones(&mut self, recorder: &mut Recorder<'_>, shelf: &Shelf, to: &Finished) {
        let taken = self.pool.depth(Kind::plain(TAKEN), shelf.size);
        let mut pass = recorder.pass("tones", &to.view, true, Some(fresh(&taken, None)));
        let [width, height] = shelf.size;
        pass.set_viewport(0., 0., width as f32, height as f32, 0., 1.);
        let tones = &self.prepared.layout.tones;
        // Which corners the pass has already. Both kinds take the same place.
        let (mut strips, mut copies) = (None, None);
        for (number, [x, y], [width, height]) in tones.boxes(shelf) {
            pass.set_scissor_rect(x, y, width, height);
            for call in &tones.calls[number] {
                pass.set_pipeline(self.tools.press.pipeline(call.lay));
                pass.set_bind_group(0, self.textures.pixels(call.artwork), &[]);
                match call.lay {
                    Lay::Strips | Lay::Beyond => {
                        copies = None;
                        (self.strips).draw(&mut pass, &call.these, &mut strips, &(0..1));
                    }
                    Lay::Copies(_) => {
                        strips = None;
                        (self.copies).draw(&mut pass, &call.these, &mut copies, |pass, corners| {
                            pass.draw(corners, 0..1);
                        });
                    }
                }
            }
        }
    }

    /// Do all works of a shelf.
    fn shelf(
        &self,
        recorder: &mut Recorder<'_>,
        shelf: &Shelf,
        there: &There,
        to: &wgpu::TextureView,
    ) {
        let layout = &self.prepared.layout;
        let finished = |from: From| match from {
            From::Study(number) => &*self.studies[number],
            _ => there.at(layout.place(from).unwrap_or_default().texture),
        };
        let read = |from: From| match from {
            From::Pixels(number) => self.textures.pixels(number),
            _ => &finished(from).pixels,
        };
        for (count, works) in layout.works.passes(shelf).into_iter().enumerate() {
            let mut pass = recorder.pass(works.name, to, count == 0, None);
            pass.set_bind_group(0, &self.works, &[]);
            if let Some(watched) = self.watched {
                pass.set_bind_group(3, &watched.group, &[]);
            }
            for (number, [x, y], turn) in works.turns {
                let work = &layout.works.list[number];
                let [width, height] = work.size;
                pass.set_pipeline(self.tools.workshop.pipeline(work.tool));
                pass.set_scissor_rect(x, y, width, height);
                pass.set_bind_group(1, read(work.from), &[]);
                if let Some(other) = work.other {
                    pass.set_bind_group(2, &finished(other).tone, &[]);
                }
                let number = number as u32;
                pass.draw(turn * 3..turn * 3 + 3, number..number + 1);
            }
        }
    }

    /// Fill an album and make its smaller copies.
    fn album(&self, recorder: &mut Recorder<'_>, album: &Album, there: &There, to: &Finished) {
        let views = [&to.view].into_iter();
        let views = views.chain(to.copies.iter().map(|copy| &copy.view));
        for (shelf, view) in album.shelves.iter().zip(views) {
            self.shelf(recorder, shelf, there, view);
        }
        for copy in &to.copies[album.shelves.len() - 1..] {
            let mut pass = recorder.pass("a smaller copy", &copy.view, true, None);
            pass.set_pipeline(self.tools.workshop.pipeline(Tool::Halve));
            pass.set_bind_group(0, &self.works, &[]);
            pass.set_bind_group(1, &copy.source, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// The sheet with the images of one step of depth.
fn sheet(sheets: &[Option<Arc<Sheet>>], number: usize) -> &Sheet {
    let sheet = sheets[number].as_deref();
    sheet.expect("a sheet stays until its images were shown")
}

/// Depths, and masks if there are any, that are only of use within one pass.
fn fresh(
    view: &wgpu::TextureView,
    masks: Option<u32>,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    fn from<T>(clear: T) -> wgpu::Operations<T> {
        wgpu::Operations {
            load: wgpu::LoadOp::Clear(clear),
            store: wgpu::StoreOp::Discard,
        }
    }
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(from(1.)),
        stencil_ops: masks.map(from),
    }
}
