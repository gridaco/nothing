//! Finish a filter on the same command queue as its sampled picture. A
//! step has an exact grid, even when the pool lends it a larger texture.
//! Release each result at its last read, including across branches.
mod parameters;

use super::{Painter, Room};
use crate::{
    average::PICTURE,
    pool::{self, Finished, Kind, STILL, Taken},
    recorder::Recorder,
    works::Tool,
};
use anyhow::{Result, ensure};
use nothing_picture::{
    Artwork,
    filter::{Graph, Input, Operation, Region, Step},
};
use std::sync::Arc;
use wgpu::util::DeviceExt;

// Layout of Filter in filter.wgsl. min then max in absolute pixel positions.
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Filter {
    output: [i32; 4],
    first: [i32; 4],
    second: [i32; 4],
    start: u32,
    first_scale: f32,
    second_scale: f32,
    keep_fraction: u32,
}

fn rect(area: Region) -> [i32; 4] {
    [area.min[0], area.min[1], area.max[0], area.max[1]]
}

struct Draw {
    tool: Tool,
    size: [u32; 2],
    kind: Kind,
    wait: bool,
    rows: u32,
}

struct Schedule {
    filters: Vec<Filter>,
    values: Vec<f32>,
    draws: Vec<Draw>,
    last: Vec<usize>,
    /// Peak temporary texture bytes. Source and output are reserved separately.
    bytes: u64,
}

impl Schedule {
    fn new(
        size: [u32; 2],
        graph: &Graph,
        steps: &[&Step],
        room: u64,
        limits: &wgpu::Limits,
    ) -> Result<Self> {
        let mut last: Vec<_> = (0..=steps.len()).collect();
        for (n, step) in steps.iter().enumerate() {
            for input in step.operation.inputs() {
                last[input.index()] = n + 1;
            }
        }
        let mut filters = Vec::new();
        let mut values = Vec::new();
        let mut draws = Vec::<Draw>::new();
        let mut taken = Taken::new(room);
        for (n, step) in steps.iter().enumerate() {
            let size_here = step.region.size();
            ensure!(
                size_here
                    .iter()
                    .all(|&v| v <= limits.max_texture_dimension_2d),
                "filter exceeds the device's texture limit"
            );
            let mut inputs = step.operation.inputs();
            let input = |slot: Option<Input>| slot.map_or([0; 4], |i| rect(graph.region(i, size)));
            // Between axes, store byte units. Exact eighths through 255
            // fit in a float16. Normalized eighths of a byte do not.
            let scale = |slot: Option<Input>| {
                if slot
                    .and_then(|i| graph.step(i))
                    .is_some_and(|s| s.operation.keeps_fraction())
                {
                    1. / 255.
                } else {
                    1.
                }
            };
            let first = inputs.next();
            let second = inputs.next();
            filters.push(Filter {
                output: rect(step.region),
                first: input(first),
                second: input(second),
                start: values.len() as u32,
                first_scale: scale(first),
                second_scale: scale(second),
                keep_fraction: u32::from(step.operation.keeps_fraction()),
            });
            let (entry, cost) = parameters::write(step, &mut values);
            ensure!(
                values.len() as u64 * 4 <= limits.max_storage_buffer_binding_size,
                "filter parameters exceed the device's buffer limit"
            );
            let precise = step.operation.keeps_fraction();
            let kind = Kind::plain(if precise { STILL } else { PICTURE });
            let tool = Tool::Filter {
                entry,
                pair: second.is_some(),
                precise,
            };
            // The finished grid itself is already charged to Textures.
            let wait = n + 1 < steps.len() && taken.take(&[(kind, size_here)]);
            ensure!(
                taken.most <= room,
                "filter intermediates exceed the texture budget"
            );
            // Split expensive passes so the device gets a break even at
            // the maximum kernel size.
            let rows = ((1 << 24) / cost / size_here[0].max(1)).max(1);
            draws.push(Draw {
                tool,
                size: size_here,
                kind,
                wait,
                rows,
            });
            let mut previous = 0;
            for index in step.operation.inputs().map(|i| i.index()).chain([n + 1]) {
                if index != 0 && index != previous && last[index] == n + 1 {
                    let draw = &draws[index - 1];
                    taken.give_back((draw.kind, draw.size));
                }
                previous = index;
            }
        }
        if values.is_empty() {
            values.push(0.);
        }
        Ok(Self {
            filters,
            values,
            draws,
            last,
            bytes: taken.most,
        })
    }
}

impl Painter {
    pub(super) fn filter(
        &mut self,
        art: &Artwork,
        source: wgpu::Texture,
        room: Room,
        name: &str,
    ) -> Result<wgpu::Texture> {
        let graph = &art.filters;
        let Some(last) = graph.steps().last() else {
            return Ok(source);
        };
        let size = art.picture.size;
        let finish = Step {
            region: Region::grid(size),
            operation: Operation::Offset(graph.output(), [0; 2]),
        };
        let mut steps = graph.steps().iter().collect::<Vec<_>>();
        if last.region != finish.region || last.operation.keeps_fraction() {
            steps.push(&finish);
        }
        let grids = self.textures.reserved_grids();
        let source_bytes = u64::from(size[0]) * u64::from(size[1]) * 4;
        ensure!(
            grids + source_bytes <= room.bytes,
            "filter source exceeds the texture budget"
        );
        #[cfg(test)]
        let plan = crate::testing::cost::Part::Plan.start();
        let schedule = Schedule::new(
            size,
            graph,
            &steps,
            room.bytes - grids - source_bytes,
            &self.device.limits(),
        )?;
        self.textures
            .fit_grids(room.bytes - source_bytes - schedule.bytes);
        #[cfg(test)]
        drop(plan);
        let buffer = |data| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("filter parameters"),
                    contents: data,
                    usage: wgpu::BufferUsages::STORAGE,
                })
        };
        let headers = buffer(bytemuck::cast_slice(&schedule.filters));
        let values = buffer(bytemuck::cast_slice(&schedule.values));
        let common = self.tools.workshop.shared(&headers, &values);
        self.tools
            .workshop
            .want(schedule.draws.iter().map(|draw| draw.tool));
        let bindings = &self.tools.bindings;
        let view = source.create_view(&Default::default());
        let original = Finished {
            pixels: self.textures.group(bindings, &view),
            tone: pool::group(&self.device, &bindings.tone, &view),
            view,
            copies: Vec::new(),
        };
        let mut images = vec![None; steps.len() + 1];
        images[0] = Some(Arc::new(original));
        let output = self.target(size)?;
        let final_view = output.create_view(&Default::default());
        let mut recorder = Recorder::new(&self.device, &self.queue, name);
        for (n, (step, draw)) in steps.iter().zip(schedule.draws.iter()).enumerate() {
            if draw.wait {
                recorder.hand_in();
                self.pool.wait(&[(draw.kind, draw.size)]);
            }
            let temporary = (n + 1 < steps.len()).then(|| {
                self.pool
                    .still(bindings, &self.textures, draw.kind, draw.size)
            });
            let target = temporary.as_ref().map_or(&final_view, |v| &v.view);
            let image = |i: Input| images[i.index()].as_ref().expect("live filter input");
            let mut inputs = step.operation.inputs();
            let pixels = if let Operation::Image(other) = &step.operation {
                let (id, _) = self.textures.grid(other);
                self.textures.pixels(id)
            } else {
                &image(inputs.next().unwrap_or(Input::SOURCE)).pixels
            };
            let tone = inputs.next().map(|i| &image(i).tone);
            let [w, h] = draw.size;

            for y in (0..h).step_by(draw.rows as usize) {
                let mut pass = recorder.pass(draw.tool.name(), target, y == 0, None);
                pass.set_pipeline(self.tools.workshop.pipeline(draw.tool));
                pass.set_bind_group(0, &common, &[]);
                pass.set_bind_group(1, pixels, &[]);
                if let Some(second) = tone {
                    pass.set_bind_group(2, second, &[]);
                }
                pass.set_scissor_rect(0, y, w, draw.rows.min(h - y));
                pass.draw(0..3, n as u32..n as u32 + 1);
            }
            images[n + 1] = temporary;
            for index in step.operation.inputs().map(|i| i.index()).chain([n + 1]) {
                if index != 0 && schedule.last[index] == n + 1 {
                    images[index] = None;
                }
            }
        }
        recorder.hand_in();
        #[cfg(test)]
        crate::testing::cost::released(source_bytes);
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::filter::{Boundary, Composite, Kernel};

    #[test]
    fn a_chain_reuses_two_targets_but_a_live_branch_needs_its_own() {
        let size = [32; 2];
        let one = Kind::plain(PICTURE).bytes(size);
        let region = Region::grid(size);
        let fits = |graph: &Graph, bytes| {
            let steps = graph.steps().iter().collect::<Vec<_>>();
            Schedule::new(size, graph, &steps, bytes, &wgpu::Limits::default()).is_ok()
        };
        let mut graph = Graph::default();
        let original = graph.push(region, Operation::Alpha(Input::SOURCE)).unwrap();
        for _ in 0..100 {
            graph
                .push(region, Operation::Offset(graph.output(), [0; 2]))
                .unwrap();
        }
        assert!(fits(&graph, 2 * one));
        assert!(!fits(&graph, 2 * one - 1));
        graph
            .push(
                region,
                Operation::Composite {
                    source: graph.output(),
                    backdrop: original,
                    operator: Composite::In,
                },
            )
            .unwrap();
        assert!(fits(&graph, 3 * one));
        assert!(!fits(&graph, 3 * one - 1));
    }

    #[test]
    fn a_large_kernel_is_applied_in_short_passes() {
        let size = [512; 2];
        let kernel = Kernel {
            size: [32; 2],
            target: [16; 2],
            weights: vec![1. / 1024.; 1024],
            bias: 0.,
            edge: Boundary::Transparent,
            preserve_alpha: false,
        };
        let mut graph = Graph::default();
        graph
            .push(
                Region::grid(size),
                Operation::Convolve(Input::SOURCE, kernel),
            )
            .unwrap();
        let plan = Schedule::new(
            size,
            &graph,
            &[&graph.steps()[0]],
            0,
            &wgpu::Limits::default(),
        )
        .unwrap();
        assert!((1..size[1]).contains(&plan.draws[0].rows));
    }
}
