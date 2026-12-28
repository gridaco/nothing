//! Paint independent small pictures in rows on a common set of sheets.
//! Only the work surfaces are shared. A finished source has its own exact
//! dimensions, edge behavior, cache key and lifetime.
use super::{
    Destination, Job, Painter, Prepared, Quality, Recorder, Room, Stage, Subject, Unpainted,
    Window,
    sheets::{self, Geometry, Row},
};
use crate::{
    average::PICTURE,
    plan::{batch::Batch, order::Run},
    pool::{Kind, Pool},
    sheet::{DEPTH, LONGEST, SHEET},
    split::SPLIT,
    textures::Grid,
};
use anyhow::Result;

// Bound the color textures and the lists waiting for a pass. There can
// briefly be two sets of textures when the next strip has a different size.
const SCRATCH: u64 = 16 << 20;
const LISTS: u64 = 1 << 20;
const ROWS: usize = 32;

struct Ready<'a> {
    grid: &'a Grid,
    prepared: Prepared,
    top: u32,
}

#[derive(Default)]
struct Strip<'a> {
    rows: Vec<Ready<'a>>,
    size: [u32; 2],
    widths: Vec<u32>,
    scratch: u64,
    lists: u64,
}

fn batch(p: &Prepared) -> Option<&Batch> {
    match &p.layout.stages[..] {
        [Stage::Images(b)] if p.turns[0].len() == 1 => Some(b),
        _ => None,
    }
}

impl Strip<'_> {
    /// Make room on every sheet, or change nothing. A deeper sheet can
    /// have a different size, but a pass must start on the same sheet for
    /// every row and agree about when to clear it.
    fn place(&mut self, p: &mut Prepared) -> Option<u32> {
        let b = batch(p)?;
        let top = self.size[1];
        let height = top + b.sheets.iter().map(|s| s.sheet()[1]).max()?;
        let lists = self.lists + p.bytes();
        if height > LONGEST || lists > LISTS || self.rows.len() >= ROWS {
            return None;
        }
        if let Some(first) = self.rows.first() {
            let other = batch(&first.prepared).unwrap();
            let pass = |run: &Run| (run.sheet, run.fresh);
            if b.sheets.len() != other.sheets.len()
                || !b.runs.iter().map(pass).eq(other.runs.iter().map(pass))
            {
                return None;
            }
        }
        let size = [self.size[0].max(b.sheets[0].size[0]), height];
        let mut scratch = Kind::plain(SPLIT).bytes(size) + Kind::plain(PICTURE).bytes(size);
        for (i, sheet) in b.sheets.iter().enumerate() {
            let width = self
                .widths
                .get(i)
                .copied()
                .unwrap_or(0)
                .max(sheet.sheet()[0]);
            scratch += Kind::sampled(SHEET).bytes([width, height]);
        }
        if scratch > SCRATCH || !p.move_colors(top) {
            return None;
        }
        let b = batch(p).unwrap();
        self.widths.resize(b.sheets.len(), 0);
        for (width, sheet) in self.widths.iter_mut().zip(&b.sheets) {
            *width = (*width).max(sheet.sheet()[0]);
        }
        self.size = size;
        self.lists = lists;
        self.scratch = scratch;
        Some(top)
    }
}

fn job(grid: &Grid, room: Room) -> Job<'_> {
    let subject = Subject::Picture(&grid.art.picture);
    let block = subject.block();
    Job::new(subject, block, room)
}

impl Painter {
    pub(super) fn supply(&mut self, quality: Quality, name: &str, room: Room) -> Result<()> {
        let all = std::mem::take(&mut self.textures.grids);
        let mut scratch = Pool::new(&self.device);
        let available = room.bytes.saturating_sub(self.textures.reserved_grids());
        for round in all.chunk_by(|a, b| a.round == b.round) {
            let mut strip = Strip::default();
            let together = round.len() > 1 && available >= SCRATCH * 2;
            for (index, grid) in round.iter().enumerate() {
                // A later edit often asks for one of these sizes. Leave a
                // single set of work surfaces in the ordinary pool for it.
                let spare = round.len() > ROWS && index + 1 == round.len();
                let picture = &grid.art.picture;
                let small = picture.size.iter().all(|side| (1..=256).contains(side));
                if together
                    && small
                    && !spare
                    && let Some(mut prepared) = self.prepare_grid(grid, quality, room)?
                {
                    let mut top = strip.place(&mut prepared);
                    if top.is_none() && !strip.rows.is_empty() {
                        self.finish_strip(&mut strip, name, room, &mut scratch)?;
                        top = strip.place(&mut prepared);
                    }
                    if let Some(top) = top {
                        strip.rows.push(Ready {
                            grid,
                            prepared,
                            top,
                        });
                    } else {
                        scratch = Pool::new(&self.device);
                        self.alone(grid, prepared, name, room)?;
                    }
                } else {
                    self.finish_strip(&mut strip, name, room, &mut scratch)?;
                    scratch = Pool::new(&self.device);
                    let texture = self.render(picture, picture.size, quality, name, room)?;
                    self.store_grid(grid, texture, name, room)?;
                }
            }
            self.finish_strip(&mut strip, name, room, &mut scratch)?;
        }
        Ok(())
    }

    /// Only a complete window can share a strip. Let the ordinary planner
    /// divide crowded pictures or supply any studies they need.
    fn prepare_grid(
        &mut self,
        grid: &Grid,
        quality: Quality,
        room: Room,
    ) -> Result<Option<Prepared>> {
        let job = job(grid, room);
        match self.prepare(&job, &Window::first(job.all), (quality, 0)) {
            Ok(p) => Ok(Some(p)),
            Err(Unpainted::Wrong(error)) => Err(error),
            Err(Unpainted::Full(_) | Unpainted::Without(_)) => Ok(None),
        }
    }

    fn store_grid(
        &mut self,
        grid: &Grid,
        texture: wgpu::Texture,
        name: &str,
        room: Room,
    ) -> Result<()> {
        let texture = self.filter(&grid.art, texture, room, name)?;
        self.textures.store(grid.id, &self.tools.bindings, &texture);
        Ok(())
    }

    /// A single prepared window can use the regular painter as it is.
    fn alone(&mut self, grid: &Grid, prepared: Prepared, name: &str, room: Room) -> Result<()> {
        let texture = self.target(grid.art.picture.size)?;
        let to = Destination {
            name,
            view: texture.create_view(&Default::default()),
        };
        let mut job = job(grid, room);
        let first = Window::first(job.all);
        self.record(&mut job, first, 0, &to, prepared);
        self.store_grid(grid, texture, name, room)
    }

    fn finish_strip(
        &mut self,
        strip: &mut Strip<'_>,
        name: &str,
        room: Room,
        scratch: &mut Pool,
    ) -> Result<()> {
        let mut strip = std::mem::take(strip);
        match strip.rows.len() {
            0 => return Ok(()),
            1 => {
                *scratch = Pool::new(&self.device);
                let row = strip.rows.pop().unwrap();
                return self.alone(row.grid, row.prepared, name, room);
            }
            _ => {}
        }
        // The ordinary painter may still have idle surfaces from a
        // preceding window. Leave space for both strip sizes on a change.
        let left = room.bytes - scratch.bytes() - strip.scratch;
        if self.pool.bytes() + self.textures.reserved_grids() > left {
            self.pool.wait(&[]);
        }
        self.textures
            .fit_grids(left.saturating_sub(self.pool.bytes()));
        let mut recorder = Recorder::new(&self.device, &self.queue, name);
        self.textures
            .finish(&self.tools.bindings, &mut recorder, &mut self.carrier);
        let mut load = self.carrier.load(strip.lists);
        let single = strip.rows.iter().all(|r| r.prepared.direct);
        let draws = strip.rows.iter().flat_map(|r| &r.prepared.draws);
        self.tools.pipelines.want(draws.map(|c| c.pipeline), single);
        let data: Vec<_> = strip
            .rows
            .iter()
            .map(|row| {
                let p = &row.prepared;
                Geometry::new(p, &self.tools, &self.device, &mut load, room.corners)
            })
            .collect();
        load.send(&mut recorder);
        let rows: Vec<_> = strip
            .rows
            .iter()
            .zip(&data)
            .map(|(g, geometry)| Row {
                prepared: &g.prepared,
                geometry,
                stage: 0,
                top: g.top,
            })
            .collect();
        let size = sheets::extent(&rows, |b| b.sheets[0].size);
        let mut next = vec![(Kind::plain(PICTURE), size)];
        if single {
            next.push((Kind::plain(DEPTH), size));
        } else {
            next.push((Kind::plain(SPLIT), size));
            for i in 0..strip.widths.len() {
                let sheet = sheets::extent(&rows, |b| b.sheets[i].sheet());
                next.push((Kind::sampled(SHEET), sheet));
                next.push((Kind::sampled(DEPTH), sheet));
            }
        }
        scratch.keep(&next);
        let output = scratch.still(
            &self.tools.bindings,
            &self.textures,
            Kind::plain(PICTURE),
            size,
        );
        sheets::paint(
            &mut recorder,
            &self.tools,
            &self.textures,
            scratch,
            &Default::default(),
            &rows,
            &output.view,
        );
        let mut textures = Vec::with_capacity(rows.len());
        for row in &strip.rows {
            let texture = self.target(row.grid.art.picture.size)?;
            recorder.copy(output.view.texture(), row.top, &texture);
            textures.push(texture);
        }
        recorder.hand_in();
        self.carrier.rest();
        drop(output);
        // Even a small picture can have a filter with very large inputs.
        // Give it the same budget as it would have on its own.
        if strip
            .rows
            .iter()
            .any(|r| !r.grid.art.filters.steps().is_empty())
        {
            *scratch = Pool::new(&self.device);
        }
        for (row, texture) in strip.rows.into_iter().zip(textures) {
            self.store_grid(row.grid, texture, name, room)?;
            self.lists = row.prepared.lists.again();
        }
        Ok(())
    }
}
