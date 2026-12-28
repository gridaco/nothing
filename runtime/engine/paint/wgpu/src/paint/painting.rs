//! Records what the device has to do for a window, stage by stage.
use super::{
    Tools,
    prepared::Prepared,
    sheets::{self, Geometry, Row},
};
use crate::{
    lens::Album,
    look::Watched,
    mark::{Lay, TAKEN},
    plan::layout::Stage,
    pool::{Finished, Kind, Pool},
    portions::{Portions, Triangles},
    recorder::Recorder,
    sheet::Shelf,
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
    pub(super) geometry: Geometry,
    /// What lays all marks.
    pub(super) strips: Triangles,
    pub(super) copies: Portions,
    /// What all works share, if there are any.
    pub(super) works: Option<wgpu::BindGroup>,
    /// Authors' shaders, if there are any.
    pub(super) watched: Option<&'p Watched>,
}

/// The textures with finished pixels, as long as something reads them.
#[derive(Default)]
pub(super) struct There(Vec<Option<Arc<Finished>>>);

impl There {
    pub(super) fn at(&self, texture: usize) -> &Finished {
        let there = self.0[texture].as_deref();
        there.expect("a stage reads what others have finished")
    }
}

impl Painting<'_> {
    /// A single turn can finish a whole picture directly. Otherwise return
    /// the texture of the window for the final copy.
    pub(super) fn record(
        mut self,
        recorder: &mut Recorder<'_>,
        whole: Option<&wgpu::TextureView>,
    ) -> Option<Arc<Finished>> {
        let Prepared { layout, memory, .. } = self.prepared;
        let mut there = There::default();
        for (number, stage) in layout.stages.iter().enumerate() {
            if memory.waits[number] {
                recorder.hand_in();
                self.pool.wait(&stage.takes());
            }
            if let Some(to) = whole
                && let Stage::Images(_) = stage
                && number == layout.stills[0].texture
                && number + 1 == layout.stages.len()
                && self.prepared.turns[number].len() == 1
            {
                self.batch(recorder, number, &there, to);
                return None;
            }
            let (kind, size) = stage.texture();
            let bindings = &self.tools.bindings;
            let to = self.pool.still(bindings, self.textures, kind, size);
            match stage {
                Stage::Tones(shelf) => self.tones(recorder, shelf, &to),
                Stage::Images(_) => self.batch(recorder, number, &there, &to.view),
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
        Some(window.expect("the picture itself is there at the end"))
    }

    fn batch(
        &mut self,
        recorder: &mut Recorder<'_>,
        stage: usize,
        there: &There,
        to: &wgpu::TextureView,
    ) {
        let row = Row {
            prepared: self.prepared,
            geometry: &self.geometry,
            stage,
            top: 0,
        };
        sheets::paint(
            recorder,
            self.tools,
            self.textures,
            self.pool,
            there,
            &[row],
            to,
        );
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
/// Depths, and masks if there are any, that are only of use within one pass.
pub(super) fn fresh(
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
