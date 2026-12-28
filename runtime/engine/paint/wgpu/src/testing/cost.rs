//! Counters for the single-threaded picture probe. Kept out of normal builds.
use std::{
    cell::RefCell,
    collections::HashSet,
    time::{Duration, Instant},
};

thread_local! {
    static FRAME: RefCell<Option<Frame>> = const { RefCell::new(None) };
}

#[derive(Default)]
pub(crate) struct Frame {
    grids: HashSet<usize>,
    pub(crate) misses: usize,
    pub(crate) targets: usize,
    pub(crate) pooled: usize,
    pub(crate) depths: usize,
    /// Live color textures, in bytes of their formats. Includes idle pool and
    /// cache entries, excludes transient depth, driver padding and buffers.
    targets_bytes: u64,
    pool_bytes: u64,
    pub(crate) peak: u64,
    pub(crate) passes: u32,
    pub(crate) submits: u32,
    pub(crate) waits: u32,
    pub(crate) plan: Duration,
    pub(crate) pipelines: Duration,
    pub(crate) submit: Duration,
    pub(crate) wait: Duration,
    queries: Option<wgpu::QuerySet>,
}

pub(crate) fn begin(device: &wgpu::Device, cached: u64, pool: u64) {
    let queries = device
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY)
        .then(|| {
            device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("time spent in paint passes"),
                ty: wgpu::QueryType::Timestamp,
                count: wgpu::QUERY_SET_MAX_QUERIES,
            })
        });
    FRAME.set(Some(Frame {
        targets_bytes: cached,
        pool_bytes: pool,
        peak: cached + pool,
        queries,
        ..Frame::default()
    }));
}

pub(crate) fn end() -> Frame {
    FRAME.take().unwrap()
}

fn note(f: impl FnOnce(&mut Frame)) {
    FRAME.with_borrow_mut(|frame| {
        if let Some(frame) = frame {
            f(frame);
        }
    });
}

pub(crate) fn grid(id: usize, new: bool) {
    note(|f| {
        if f.grids.insert(id) && new {
            f.misses += 1;
        }
    });
}

pub(crate) fn target(bytes: u64) {
    note(|f| {
        f.targets += 1;
        f.targets_bytes += bytes;
        f.peak = f.peak.max(f.pool_bytes + f.targets_bytes);
    });
}

pub(crate) fn released(bytes: u64) {
    note(|f| f.targets_bytes -= bytes);
}

pub(crate) fn pool(before: u64, after: u64, added: u64) {
    note(|f| {
        f.pooled += usize::from(added != 0);
        f.pool_bytes = f.pool_bytes - before + after;
        f.peak = f.peak.max(f.pool_bytes + f.targets_bytes);
    });
}

pub(crate) fn depth() {
    note(|f| f.depths += 1);
}

pub(crate) fn pass() -> Option<(wgpu::QuerySet, u32)> {
    FRAME.with_borrow_mut(|frame| {
        let f = frame.as_mut()?;
        let first = 2 * f.passes;
        f.passes += 1;
        (first < wgpu::QUERY_SET_MAX_QUERIES).then_some((f.queries.clone()?, first))
    })
}

pub(crate) enum Part {
    Plan,
    Pipeline,
    Wait,
    Submit,
}

pub(crate) struct Span(Part, Instant);

impl Part {
    pub(crate) fn start(self) -> Span {
        Span(self, Instant::now())
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        let time = self.1.elapsed();
        note(|f| match self.0 {
            Part::Plan => f.plan += time,
            Part::Pipeline => f.pipelines += time,
            Part::Submit => {
                f.submits += 1;
                f.submit += time;
            }
            Part::Wait => {
                f.waits += 1;
                f.wait += time;
            }
        });
    }
}

impl Frame {
    pub(crate) fn distinct(&self) -> usize {
        self.grids.len()
    }

    /// Union of the intervals reported by the device. Passes can overlap and
    /// some devices omit a timestamp for a pass that only clears a texture.
    pub(crate) fn gpu_us(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<(f64, usize)> {
        let set = self.queries.as_ref()?;
        let count = 2 * self.passes;
        if count == 0 || count > wgpu::QUERY_SET_MAX_QUERIES {
            return None;
        }
        let size = u64::from(count) * wgpu::QUERY_SIZE as u64;
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        use wgpu::BufferUsages as Use;
        let resolved = buffer(Use::QUERY_RESOLVE | Use::COPY_SRC);
        let read = buffer(Use::MAP_READ | Use::COPY_DST);
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.resolve_query_set(set, 0..count, &resolved, 0);
        encoder.copy_buffer_to_buffer(&resolved, 0, &read, 0, size);
        queue.submit([encoder.finish()]);
        read.slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = read.slice(..).get_mapped_range().unwrap();
        let mut intervals = bytemuck::cast_slice::<_, [u64; 2]>(&data).to_vec();
        intervals.retain(|&[a, b]| a != 0 && b > a && b != u64::MAX);
        if intervals.is_empty() {
            return None;
        }
        intervals.sort_unstable();
        let mut ticks = 0;
        let mut through = 0;
        for &[start, end] in &intervals {
            ticks += end.saturating_sub(start.max(through));
            through = through.max(end);
        }
        let us = ticks as f64 * f64::from(queue.get_timestamp_period()) / 1000.;
        Some((us, intervals.len()))
    }
}
