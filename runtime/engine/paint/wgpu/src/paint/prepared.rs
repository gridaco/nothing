//! Gets a window ready, as far as that needs no device.
use super::{
    Painter,
    jobs::{DENSE, Full, Job, TooMuch, Unpainted, Window},
};
use crate::{
    average::{Quality, TurnData, shifts},
    fill::{Call, CoatData, Corner, Fill, StopData},
    plan::{
        Plan,
        batch::Batch,
        layout::{Layout, Stage},
        memory::Memory,
        nodes::Nodes,
    },
    split::Line,
    works::WorkData,
};
use std::ops::Range;

/// What a window is painted from.
pub(super) struct Prepared {
    pub(super) layout: Layout,
    pub(super) memory: Memory,
    pub(super) corners: Vec<Corner>,
    /// Where all that is painted begins and ends.
    pub(super) lines: Vec<Line>,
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
    pub(super) fn lists(&self) -> [&[u8]; 5] {
        [
            bytemuck::cast_slice(&self.works),
            bytemuck::cast_slice(&self.layout.works.numbers),
            bytemuck::cast_slice(&self.coats),
            bytemuck::cast_slice(&self.stops),
            &self.data,
        ]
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

        let limit = if block.count() > DENSE {
            room.corners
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
        let prepared = Prepared {
            works: layout.data(),
            data: data.bytes,
            layout,
            memory,
            corners,
            lines,
            draws,
            calls,
            splits,
            turns,
            coats,
            stops,
        };
        let limits = self.device.limits();
        let largest = (limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        if (prepared.lists().iter()).any(|list| list.len() as u64 > largest) {
            return Err(full(TooMuch::Things));
        }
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
