//! Paint one batch of a window, or compatible batches of independent grids.
//! Each row keeps its own coordinate system, cuts, depth order and turns.
use super::{
    Prepared, Tools,
    painting::{There, fresh},
    something,
};
use crate::{
    carrier::Load,
    fill::{Call, Share, Source},
    plan::{batch::Batch, layout::Stage},
    pool::{Finished, Kind, Pool, Sheet},
    portions::{Portions, Triangles},
    recorder::Recorder,
    sheet::{DEPTH, LONGEST},
    split::SPLIT,
    textures::Textures,
};
use std::sync::Arc;

/// What the device reads for all image stages of a window.
pub(super) struct Geometry {
    triangles: Triangles,
    lines: Portions,
    turn: wgpu::BindGroup,
}

impl Geometry {
    pub(super) fn new(
        p: &Prepared,
        tools: &Tools,
        device: &wgpu::Device,
        load: &mut Load<'_>,
        most: usize,
    ) -> Self {
        let [_, _, coats, stops, turns] = p.data();
        let turn = [turns, coats, stops].map(|data| load.add(something(data)));
        let lists = &p.lists;
        Self {
            triangles: Triangles::new(load, &lists.corners, &lists.triangles, most),
            lines: Portions::new(load, &lists.lines, most),
            turn: tools.turn(device, turn),
        }
    }
}

/// On every sheet the same row starts at the same height. Reads between
/// sheets keep their ordinary offsets, including blend and mask reads.
pub(super) struct Row<'a> {
    pub(super) prepared: &'a Prepared,
    pub(super) stage: usize,
    pub(super) geometry: &'a Geometry,
    pub(super) top: u32,
}

impl Row<'_> {
    fn batch(&self) -> &Batch {
        let Stage::Images(batch) = &self.prepared.layout.stages[self.stage] else {
            unreachable!("only images are painted on sheets");
        };
        batch
    }

    fn clip(&self, pass: &mut wgpu::RenderPass<'_>, [width, height]: [u32; 2]) {
        pass.set_scissor_rect(0, self.top, width, height);
    }
}

pub(super) fn extent(rows: &[Row<'_>], size: impl Fn(&Batch) -> [u32; 2]) -> [u32; 2] {
    rows.iter().fold([0, 0], |[w, h], row| {
        let [width, height] = size(row.batch());
        [w.max(width), h.max(row.top + height)]
    })
}

pub(super) fn paint(
    recorder: &mut Recorder<'_>,
    tools: &Tools,
    textures: &Textures,
    pool: &mut Pool,
    there: &There,
    rows: &[Row<'_>],
    to: &wgpu::TextureView,
) {
    if to.texture().format() == crate::average::PICTURE
        && rows.iter().all(|row| row.prepared.direct)
    {
        let depth = pool.picture_depth([to.texture().width(), to.texture().height()]);
        let mut pass = recorder.pass("settle", to, true, Some(fresh(&depth, Some(0))));
        Draw {
            tools,
            textures,
            there,
            sheets: &[],
            split: None,
        }
        .run(&mut pass, rows, 0, 0);
        return;
    }
    let first = &rows[0];
    let batch = first.batch();
    let bindings = &tools.bindings;
    let size = extent(rows, |b| b.sheets[0].size);
    let split = pool.still(bindings, textures, Kind::plain(SPLIT), size);
    {
        let mut pass = recorder.pass("split", &split.view, true, None);
        for row in rows {
            if rows.len() > 1 {
                row.clip(&mut pass, row.batch().sheets[0].size);
            }
            tools.splitter.split(
                &mut pass,
                &row.geometry.lines,
                &row.prepared.splits[row.stage],
                row.top,
            );
        }
    }
    for count in 0..first.prepared.turns[first.stage].len() {
        let mut sheets: Vec<Option<Arc<Sheet>>> = batch.sheets.iter().map(|_| None).collect();
        for (index, run) in batch.runs.iter().enumerate() {
            let size = extent(rows, |b| b.sheets[run.sheet].sheet());
            if run.fresh {
                sheets[run.sheet] = Some(pool.sheet(bindings, size));
            }
            let depth = pool.depth(Kind::sampled(DEPTH), size);
            let depth = Some(fresh(&depth, Some(0)));
            let sheet = sheet(&sheets, run.sheet);
            let mut pass = recorder.pass("sheet", &sheet.color, run.fresh, depth);
            Draw {
                tools,
                textures,
                there,
                sheets: &sheets,
                split: Some(&split),
            }
            .run(&mut pass, rows, count, index);
            if let Some(shown) = sheets.get_mut(run.sheet + 1) {
                *shown = None;
            }
        }
        let from = (sheet(&sheets, 0), &*split);
        let mut pass = tools.averager.average(recorder, from, to, count == 0);
        for row in rows {
            if rows.len() > 1 {
                row.clip(&mut pass, row.batch().sheets[0].size);
            }
            let turn = &row.prepared.turns[row.stage][count];
            pass.set_bind_group(0, &row.geometry.turn, &[turn.data[0]]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// A run has the same target and inputs for every row. On the final
/// picture with no split pixels there is no spare mask or other sheet.
struct Draw<'a> {
    tools: &'a Tools,
    textures: &'a Textures,
    there: &'a There,
    sheets: &'a [Option<Arc<Sheet>>],
    split: Option<&'a Finished>,
}

impl Draw<'_> {
    fn run(&self, pass: &mut wgpu::RenderPass<'_>, rows: &[Row<'_>], count: usize, index: usize) {
        let here = rows[0].batch().runs[index].sheet;
        for row in rows {
            // Move by whole pixels. The vertex shader still does its
            // floating-point arithmetic in the original grid.
            let side = LONGEST as f32;
            pass.set_viewport(0., row.top as f32, side, side, 0., 1.);
            if rows.len() > 1 {
                row.clip(pass, row.batch().sheets[here].sheet());
            }
            let turn = &row.prepared.turns[row.stage][count];
            pass.set_bind_group(0, &row.geometry.turn, &[turn.data[here]]);
            let mut set = None;
            let calls = &row.prepared.calls[row.stage][index];
            for call in &row.prepared.draws[calls.clone()] {
                if self.split.is_none() && call.source == Source::Split {
                    continue;
                }
                self.set(pass, call, here);
                row.geometry
                    .triangles
                    .draw(pass, &call.triangles, &mut set, &(0..turn.passes));
            }
        }
    }

    /// Set all that a call needs, except for its corners.
    fn set(&self, pass: &mut wgpu::RenderPass<'_>, call: &Call, here: usize) {
        pass.set_pipeline(
            self.tools
                .pipelines
                .get(call.pipeline, self.split.is_none()),
        );
        pass.set_stencil_reference(call.masks);
        let source = match call.source {
            Source::Nothing => None,
            Source::Pixels(number) => Some(self.textures.pixels(number)),
            Source::Still(texture) => Some(&self.there.at(texture).pixels),
            Source::Shown => Some(&sheet(self.sheets, here + 1).samples),
            Source::Below => Some(&sheet(self.sheets, here - 1).samples),
            Source::Split => Some(&self.split.unwrap().pixels),
        };
        pass.set_bind_group(1, source, &[]);
        let share = match call.share {
            Share::All => None,
            Share::Tone(texture) => Some(&self.there.at(texture).tone),
            Share::Weight => Some(&sheet(self.sheets, here + 1).samples),
            Share::Below => Some(&sheet(self.sheets, here - 1).samples),
        };
        pass.set_bind_group(2, share, &[]);
    }
}

fn sheet(sheets: &[Option<Arc<Sheet>>], number: usize) -> &Sheet {
    let sheet = sheets[number].as_deref();
    sheet.expect("a sheet stays until its images were shown")
}
