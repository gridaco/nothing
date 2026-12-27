//! Authors' shaders that a graphics card can run.
use super::{Looked, Program, contract::bounds, given_up, link::linked, unfinished};
use crate::{
    shader::{Mistake, card_shader},
    works::pipeline,
};
use nothing_picture::{Bounds, Shader, Shared};
use std::sync::Arc;

/// A shader that nobody showed in so many pictures is made again if somebody
/// does.
const PATIENCE: u32 = 120;

/// Every shader that was shown lately. If something is wrong with one, that is
/// kept as well, so that nobody looks for it in every picture.
pub(crate) struct Looks {
    pub(super) device: wgpu::Device,
    /// Where the device writes down what it can't finish.
    pub(super) unfinished: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    kept: Vec<Option<Kept>>,
}

struct Kept {
    shader: Shared<Shader>,
    made: Result<Made, Mistake>,
    /// How many pictures were painted since one showed it.
    waits: u32,
}

pub(super) struct Made {
    program: Arc<Program>,
    pipeline: wgpu::RenderPipeline,
}

/// What it takes to paint a look.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ready {
    /// Stands for its shader until the next [`Looks::sweep`].
    pub(crate) number: usize,
    /// How many steps one point takes, see [`super::stop`].
    pub(super) steps: u32,
}

impl Looks {
    /// All looks get what a tool gets that reads two textures.
    pub(crate) fn new(
        device: &wgpu::Device,
        [works, first, second]: [&wgpu::BindGroupLayout; 3],
    ) -> Self {
        let unfinished = unfinished::layout(device);
        let groups = [works, first, second, &unfinished].map(Some);
        Self {
            layout: device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("a look"),
                bind_group_layouts: &groups,
                ..Default::default()
            }),
            unfinished,
            device: device.clone(),
            kept: Vec::new(),
        }
    }

    /// Make a look ready, unless something is wrong with its shader.
    pub(crate) fn want(&mut self, looked: &Looked<'_>) -> Result<Ready, Mistake> {
        let shader = &looked.look.shader;
        given_up::check(shader)?;
        let is_it = |kept: &Option<Kept>| kept.as_ref().is_some_and(|kept| kept.shader == *shader);
        let number = match self.kept.iter().position(is_it) {
            Some(number) => number,
            None => self.keep(shader),
        };
        let kept = self.kept[number].as_mut();
        let kept = kept.expect("a shader stays until the next sweep");
        kept.waits = 0;
        let made = kept.made.as_ref().map_err(Mistake::clone)?;
        let bounds = bounds(&looked.bounds);
        let points = tried(&looked.within);
        let cost = (made.program).cost(&looked.look.values, bounds, points)?;
        Ok(Ready {
            number,
            steps: cost.all(),
        })
    }

    /// Read a shader and compile it.
    pub(super) fn make(&self, shader: &Shared<Shader>) -> Result<Made, Mistake> {
        let program = Program::read(shader.clone())?;
        let module = linked(&program, self.device.adapter_info().backend);
        let pipeline = card_shader(&self.device, &shader.file, module, |module| {
            pipeline(&self.device, &self.layout, module, "look")
        })?;
        Ok(Made {
            program: Arc::new(program),
            pipeline,
        })
    }

    fn keep(&mut self, shader: &Shared<Shader>) -> usize {
        let kept = Some(Kept {
            shader: shader.clone(),
            made: self.make(shader),
            waits: 0,
        });
        match self.kept.iter().position(Option::is_none) {
            Some(free) => {
                self.kept[free] = kept;
                free
            }
            None => {
                self.kept.push(kept);
                self.kept.len() - 1
            }
        }
    }

    pub(super) fn program(&self, number: usize) -> &Arc<Program> {
        &self.made(number).program
    }

    pub(crate) fn pipeline(&self, number: usize) -> &wgpu::RenderPipeline {
        &self.made(number).pipeline
    }

    fn made(&self, number: usize) -> &Made {
        let made = self.kept[number].as_ref().map(|kept| &kept.made);
        match made {
            Some(Ok(made)) => made,
            _ => unreachable!("only a shader that is ready has a number"),
        }
    }

    /// A picture is painted, or it can't be. Let go of what nobody has shown for
    /// long.
    pub(crate) fn sweep(&mut self) {
        for kept in &mut self.kept {
            kept.take_if(|kept| kept.waits > PATIENCE);
            if let Some(kept) = kept {
                kept.waits += 1;
            }
        }
    }
}

/// A few points to try a look at: the middle of all that it paints in, and those
/// of its quarters.
fn tried(within: &Bounds) -> [[f32; 2]; 5] {
    let shares = [[0.5; 2], [0.25; 2], [0.75, 0.25], [0.25, 0.75], [0.75; 2]];
    shares.map(|share| {
        [0, 1].map(|axis| {
            let (min, max) = (within.min[axis], within.max[axis]);
            (min + (max - min) * share[axis]) as f32
        })
    })
}
