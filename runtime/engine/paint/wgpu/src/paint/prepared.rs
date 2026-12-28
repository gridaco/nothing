//! Gets a window ready, as far as that needs no device.
use super::{
    Painter,
    jobs::{DENSE, Full, Job, TooMuch, Unpainted, Window},
};
use crate::{
    average::{Quality, TurnData, shifts},
    fill::{Call, CoatData, Fill, Lists, StopData},
    plan::{
        Plan,
        batch::Batch,
        layout::{Layout, Stage},
        memory::Memory,
        nodes::Nodes,
    },
    works::WorkData,
};
use std::ops::Range;

/// What a window is painted from.
pub(super) struct Prepared {
    pub(super) layout: Layout,
    /// A complete picture in one window. A single turn can write it without
    /// an intermediate sum.
    pub(super) whole: bool,
    /// One sheet, with no split pixels. Even the sheet itself can go.
    pub(super) direct: bool,
    pub(super) memory: Memory,
    pub(super) lists: Lists,
    pub(super) draws: Vec<Call>,
    /// The draws of each run, by stage.
    pub(super) calls: Vec<Vec<Range<usize>>>,
    /// The lines that split pixels, by stage.
    pub(super) splits: Vec<Range<u32>>,
    /// The turns of each batch, by stage.
    pub(super) turns: Vec<Vec<Turn>>,
    works: Vec<WorkData>,
    coats: Vec<CoatData>,
    stops: Vec<StopData>,
    /// What the shaders have to know about each turn.
    data: Vec<u8>,
}

/// Some passes that are painted at the same time.
pub(super) struct Turn {
    pub(super) passes: u32,
    /// Where the data for each sheet starts.
    pub(super) data: Vec<u32>,
}

impl Prepared {
    /// The works, their numbers, the coats, their stops, and the turns. Every
    /// draw can read all of these, so none can be divided.
    pub(super) fn data(&self) -> [&[u8]; 5] {
        [
            bytemuck::cast_slice(&self.works),
            bytemuck::cast_slice(&self.layout.works.numbers),
            bytemuck::cast_slice(&self.coats),
            bytemuck::cast_slice(&self.stops),
            &self.data,
        ]
    }

    /// Move sampling by the same whole-pixel offset as the viewport.
    /// References between images need no adjustment, since they move together.
    pub(super) fn move_colors(&mut self, top: u32) -> bool {
        if !self.coats.iter().all(|coat| coat.fits_row(top)) {
            return false;
        }
        for coat in &mut self.coats {
            coat.move_down(top);
        }
        true
    }

    /// About how many bytes the device gets, without the works and their
    /// numbers. Those go by themselves.
    pub(super) fn bytes(&self) -> u64 {
        let Lists {
            corners,
            triangles,
            lines,
            marks,
            ..
        } = &self.lists;
        let lists = [
            size_of_val(&**corners),
            size_of_val(&**triangles),
            size_of_val(&**lines),
            size_of_val(&*marks.corners),
            size_of_val(&*marks.triangles),
            size_of_val(&*marks.copies),
        ];
        let [_, _, data @ ..] = self.data();
        let data = data.map(<[u8]>::len);
        // Between them is a little room.
        let all = lists
            .into_iter()
            .chain(data)
            .map(|bytes| bytes as u64 + 256);
        all.sum()
    }
}

impl Painter {
    /// Prepare a window, unless that takes too much at once. All studies take so
    /// many bytes meanwhile.
    pub(super) fn prepare<'p>(
        &mut self,
        job: &Job<'p>,
        &Window { block, before }: &Window,
        (quality, studies): (Quality, u64),
    ) -> Result<Prepared, Unpainted<'p>> {
        #[cfg(test)]
        let _plan = crate::testing::cost::Part::Plan.start();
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
        let mut lists = std::mem::take(&mut self.lists);
        let looks = &mut self.tools.workshop.looks;
        let kept = (&mut self.textures, looks, &mut lists.marks);
        let layout = Layout::new(&plan, quality, room, kept)?;
        let mut layout = layout.ok_or(full(pixels))?;

        let limit = if block.count() > DENSE {
            room.corners / 3
        } else {
            usize::MAX
        };
        let (images, stills) = (&layout.images, &layout.stills);
        let mut fill = Fill::new(&plan, images, stills, &mut self.textures, lists, limit);
        let runs = layout.stages.iter_mut().map(|stage| {
            let Stage::Images(batch) = stage else {
                return Default::default();
            };
            let first = fill.lists.lines.len() as u32;
            let calls: Vec<_> = batch.runs.iter().map(|run| fill.run(run)).collect();
            let lines = first..fill.lists.lines.len() as u32;
            if lines.is_empty() {
                batch.paint_once();
            }
            let triangles = calls.iter().map(|calls| fill.triangles_of(calls)).max();
            batch.ease(triangles.unwrap_or(0) * 3);
            (calls, lines)
        });
        let (calls, splits): (Vec<_>, Vec<_>) = runs.unzip();
        if fill.is_crowded() {
            return Err(full(TooMuch::Things));
        }
        let Fill {
            lists,
            coats,
            stops,
            calls: draws,
            ..
        } = fill;

        let drawn = calls.iter().map(|calls: &Vec<Range<usize>>| {
            let draws = calls.iter().flat_map(|calls| &draws[calls.clone()]);
            draws.flat_map(Call::reads).collect()
        });
        let drawn: Vec<_> = drawn.collect();
        if !self.textures.grids.is_empty() {
            self.reserve_grids()?;
        }
        let grids = self.textures.reserved_grids();
        let available = room.bytes.saturating_sub(grids);
        let whole = job.is_new
            && matches!(job.subject, super::Subject::Picture(_))
            && block == job.subject.block();
        let direct = whole
            && matches!(&layout.stages[..], [Stage::Images(b)]
            if splits[0].is_empty() && b.sheets.len() == 1 && b.runs.len() == 1);
        let memory = if direct {
            Memory::direct()
        } else {
            Memory::new(&layout, &drawn, available)
        };
        let much = TooMuch::Bytes(memory.bytes);
        if memory.bytes > available && (saves.any() || !much.stays(before)) {
            return Err(full(much));
        }

        let mut data = Turns::new(&self.device);
        let turns = layout.stages.iter().map(|stage| match stage {
            Stage::Images(batch) => data.turns(batch),
            _ => Vec::new(),
        });
        let turns = turns.collect();
        let prepared = Prepared {
            whole,
            direct,
            works: layout.data(),
            data: data.bytes,
            layout,
            memory,
            lists,
            draws,
            calls,
            splits,
            turns,
            coats,
            stops,
        };
        let limits = self.device.limits();
        let largest = (limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        if (prepared.data().iter()).any(|list| list.len() as u64 > largest) {
            return Err(full(TooMuch::Things));
        }
        // The same limit applies if every requested grid is already ready.
        if grids > room.bytes {
            return Err(anyhow::anyhow!("sampled pictures exceed the texture budget").into());
        }
        self.textures
            .fit_grids(room.bytes.saturating_sub(prepared.memory.bytes));
        Ok(prepared)
    }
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
