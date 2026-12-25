//! Works on finished pixels. Each fills a block with what a shader makes of
//! other blocks: it softens them, lays a shadow, or averages a video.
//!
//! Works that don't wait for each other lie side by side on one texture. So a
//! hundred shadows take as many passes over the device as a single one.
use crate::{
    bindings::Bindings,
    look::Looks,
    pixels::Block,
    pool::STILL,
    shader::own_shader,
    sheet::{Shelf, shelves},
};
use std::{collections::HashMap, ops::Range};

/// What a work reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum From {
    /// The image that was painted for a still, or its tone.
    Image(usize),
    /// What another work has left.
    Work(usize),
    /// Counts the pixels that `Textures` holds.
    Pixels(usize),
    /// Images side by side, in several sizes.
    Album(usize),
}

/// What a work does. Each has an entry point of the same name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Tool {
    /// Fills the pixels of a scene that its edges cut into parts.
    Whole,
    /// Turns stored colors into light.
    Light,
    /// Adds up pixels that lie around each one.
    Gather,
    /// Brings a softened image back to its size.
    Grow,
    /// Brings it back inside of a shape. Outside the image itself shows.
    Within,
    /// Brings it back and lays the image over it as its shadow.
    Drop,
    /// Brings it back and shades the inside of the image with it.
    Shade,
    /// Averages the pixels of a video that fall together.
    Shrink,
    /// Tells how much the copies of a brush cover together.
    Cover,
    /// Lays an image on an album.
    Lay,
    /// Lays it there with fewer pixels, as light.
    LayLight,
    /// Lays only the squares of its alpha there.
    LaySquares,
    /// Makes an album half as large.
    Halve,
    /// Shows the planes of an album through a lens.
    Follow,
    /// Asks an author's shader, by its number in [`Looks`].
    Look(usize),
}

impl Tool {
    /// Whether it needs the image itself beside a soft one.
    pub(crate) fn reads_two(self) -> bool {
        matches!(
            self,
            Self::Within | Self::Drop | Self::Shade | Self::Look(_)
        )
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Light => "light",
            Self::Gather => "gather",
            Self::Grow => "grow",
            Self::Within => "within",
            Self::Drop => "drop",
            Self::Shade => "shade",
            Self::Shrink => "shrink",
            Self::Cover => "cover",
            Self::Lay => "lay",
            Self::LayLight => "lay_light",
            Self::LaySquares => "lay_squares",
            Self::Halve => "halve",
            Self::Follow => "follow",
            Self::Look(_) => "look",
        }
    }

    /// The module that has it, by name and text. Tools of other modules know
    /// nothing of a mistake in it. `None` if an author wrote some of it.
    fn module(self) -> Option<(&'static str, &'static str)> {
        let module = match self {
            Self::Whole
            | Self::Light
            | Self::Gather
            | Self::Grow
            | Self::Within
            | Self::Drop
            | Self::Shade => (
                "soften",
                concat!(
                    include_str!("shaders/works.wgsl"),
                    include_str!("shaders/light.wgsl"),
                    include_str!("shaders/soften.wgsl"),
                ),
            ),
            Self::Shrink => (
                "footage",
                concat!(
                    include_str!("shaders/works.wgsl"),
                    include_str!("shaders/together.wgsl"),
                    include_str!("shaders/footage.wgsl"),
                ),
            ),
            Self::Cover => (
                "cover",
                concat!(
                    include_str!("shaders/works.wgsl"),
                    include_str!("shaders/density.wgsl"),
                    include_str!("shaders/cover.wgsl"),
                ),
            ),
            Self::Lay | Self::LayLight | Self::LaySquares | Self::Halve | Self::Follow => (
                "lens",
                concat!(
                    include_str!("shaders/works.wgsl"),
                    include_str!("shaders/light.wgsl"),
                    include_str!("shaders/lens.wgsl"),
                ),
            ),
            Self::Look(_) => return None,
        };
        Some(module)
    }
}

/// What a shader has to know, besides where the blocks are.
pub(crate) type About = [u32; 24];

/// The numbers of a shader, one after another.
pub(crate) fn about(numbers: &[u32]) -> About {
    let mut about = About::default();
    about[..numbers.len()].copy_from_slice(numbers);
    about
}

/// One of them that isn't whole.
pub(crate) fn bits(number: f64) -> u32 {
    (number as f32).to_bits()
}

/// The middles of the outermost pixels of a block, from its corner.
pub(crate) fn middles(block: Block) -> [f64; 4] {
    let [width, height] = block.size.map(f64::from);
    [0.5, 0.5, width - 0.5, height - 0.5]
}

/// A point to read, from the middle of a pixel, and how much it counts.
pub(crate) type Tap = ([f64; 2], f64);

#[derive(Debug)]
pub(crate) struct Work {
    pub(crate) tool: Tool,
    pub(crate) size: [u32; 2],
    pub(crate) from: From,
    pub(crate) other: Option<From>,
    pub(crate) about: About,
}

/// All works of a picture. A work only reads those before it.
#[derive(Default)]
pub(crate) struct Works {
    pub(crate) list: Vec<Work>,
    /// What has no room in [`Work::about`], like the taps of a blur.
    pub(crate) numbers: Vec<[f32; 4]>,
    /// Those that can take a device long.
    long: HashMap<usize, Turns>,
    /// Some that fill a box together, by the first one of them.
    joined: HashMap<usize, Joined>,
    /// The first of them, by the blocks that they show of what they read.
    once: HashMap<Vec<(From, Block)>, From>,
}

/// Works that follow each other and fill one box together, as if they were one.
#[derive(Debug)]
struct Joined {
    /// Where each has its corner in it. The first one has that of the box.
    corners: Vec<[u32; 2]>,
    size: [u32; 2],
}

/// A work that is done in turns. Each fills some of its pixels, in passes of
/// their own, so that a device can do something else in between.
#[derive(Clone, Debug)]
struct Turns {
    count: u32,
    /// How long each takes, see [`BUSY`].
    each: u64,
    /// What a device calls the work if it gives up on it.
    name: String,
}

/// A pass over a texture that does works of one name.
#[derive(Debug)]
pub(crate) struct Pass<'w> {
    pub(crate) name: &'w str,
    /// Each work with the corner of its block, and which of its turns it is.
    pub(crate) turns: Vec<(usize, [u32; 2], u32)>,
    /// How much longer it can take.
    left: u64,
}

/// A device should be busy with a pass for no longer than rays take to glance at
/// planes so often. An Apple M4 Pro does that in about 15 milliseconds, and in 30
/// if many planes cross.
pub(crate) const BUSY: u64 = 1 << 29;

/// The same as `Work` in `works.wgsl`: where the blocks are, on the texture of
/// the work itself and on those that it reads.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct WorkData {
    pub(crate) here: [u32; 2],
    pub(crate) from: [u32; 2],
    pub(crate) other: [u32; 2],
    pub(crate) turns: u32,
    pub(crate) unused: u32,
    pub(crate) about: About,
}

impl Works {
    pub(crate) fn add(&mut self, work: Work) -> From {
        self.list.push(work);
        From::Work(self.list.len() - 1)
    }

    /// Add up some points around each pixel of a block. They lie on the block
    /// that is `read`, which has two pixels for one where this halves it. See
    /// `Gather` in `works.wgsl`.
    pub(crate) fn gather(
        &mut self,
        (from, read): (From, Block),
        here: Block,
        halves: [bool; 2],
        taps: &[Tap],
    ) -> From {
        let first = self.numbers.len() as u32;
        let tap = |&([x, y], share): &Tap| [x, y, share, 0.].map(|n| n as f32);
        self.numbers.extend(taps.iter().map(tap));
        let scale = halves.map(|halves| if halves { 2. } else { 1. });
        let offset =
            [0, 1].map(|axis| f64::from(here.min[axis]) * scale[axis] - f64::from(read.min[axis]));
        let numbers = [scale, offset].concat();
        let mut all: Vec<_> = numbers.into_iter().map(bits).collect();
        all.extend(middles(read).map(bits));
        all.extend([first, taps.len() as u32]);
        self.add(Work {
            tool: Tool::Gather,
            size: here.size,
            from,
            other: None,
            about: about(&all),
        })
    }

    /// Add a work that can take long, and has passes with a name of its own.
    /// `all` is how often its rays glance at a plane at most, and `most` the
    /// same for a single pixel.
    pub(crate) fn add_long(&mut self, work: Work, name: &str, all: u64, most: u64) -> From {
        // A device works on about 16 boxes of 32 x 32 pixels at the same time,
        // and isn't done any earlier with fewer.
        let long = all.max(most * 16 * 32 * 32);
        let count = long.div_ceil(BUSY).max(1);
        let turns = Turns {
            count: count as u32,
            each: long.div_ceil(count),
            name: name.to_owned(),
        };
        self.long.insert(self.list.len(), turns);
        self.add(work)
    }

    /// Add works that fill a box together, unless there are some already that
    /// show the same blocks. `add` tells where each has its corner, and how large
    /// the box is.
    pub(crate) fn once(
        &mut self,
        reads: Vec<(From, Block)>,
        add: impl FnOnce(&mut Self) -> (Vec<[u32; 2]>, [u32; 2]),
    ) -> From {
        if let Some(from) = self.once.get(&reads) {
            return *from;
        }
        let first = self.list.len();
        let (corners, size) = add(self);
        debug_assert_eq!(self.list.len(), first + corners.len());
        debug_assert_eq!(corners[0], [0; 2]);
        self.joined.insert(first, Joined { corners, size });
        self.once.insert(reads, From::Work(first));
        From::Work(first)
    }

    /// How many turns a work takes.
    pub(crate) fn turns(&self, work: usize) -> u32 {
        self.long.get(&work).map_or(1, |turns| turns.count)
    }

    /// Divide what lies on a shelf into passes.
    pub(crate) fn passes(&self, shelf: &Shelf) -> Vec<Pass<'_>> {
        let mut passes: Vec<Pass<'_>> = Vec::new();
        for &(work, corner) in &shelf.boxes {
            let long = self.long.get(&work);
            let (name, each) = long.map_or(("works", 0), |turns| (&*turns.name, turns.each));
            for turn in 0..self.turns(work) {
                let last = passes.iter_mut().rfind(|pass| pass.name == name);
                let turn = (work, corner, turn);
                match last.filter(|pass| pass.left >= each) {
                    Some(pass) => {
                        pass.left -= each;
                        pass.turns.push(turn);
                    }
                    None => passes.push(Pass {
                        name,
                        turns: vec![turn],
                        left: BUSY.saturating_sub(each),
                    }),
                }
            }
        }
        passes
    }

    /// Find out which works can be done at once. All that they read outside of
    /// the range is there already. Those that fill an album are left out.
    pub(crate) fn shelves(&self, range: Range<usize>) -> Vec<Shelf> {
        let mut turns: Vec<Vec<(usize, [u32; 2])>> = Vec::new();
        let mut turn_of = vec![0; range.len()];
        let mut at = range.start;
        while at < range.end {
            let first = at;
            let joined = self.joined.get(&first);
            at += joined.map_or(1, |joined| joined.corners.len());
            let works = &self.list[first..at];
            let reads = works.iter().flat_map(|work| [Some(work.from), work.other]);
            let after = reads.flatten().filter_map(|from| match from {
                From::Work(other) if range.contains(&other) => {
                    Some(turn_of[other - range.start] + 1)
                }
                _ => None,
            });
            if matches!(works[0].tool, Tool::Lay | Tool::LayLight | Tool::LaySquares) {
                continue;
            }
            let turn = after.max().unwrap_or(0);
            turn_of[first - range.start..at - range.start].fill(turn);
            if turns.len() == turn {
                turns.push(Vec::new());
            }
            let size = joined.map_or(works[0].size, |joined| joined.size);
            turns[turn].push((first, size));
        }
        let mut all: Vec<_> = turns.into_iter().flat_map(shelves).collect();
        for shelf in &mut all {
            let boxes = shelf.boxes.iter().flat_map(|&(first, at)| {
                let joined = self.joined.get(&first);
                let corners = joined.map_or(&[[0; 2]][..], |joined| &joined.corners);
                let corners = corners.iter().enumerate();
                corners.map(move |(by, corner)| {
                    (first + by, [0, 1].map(|axis| at[axis] + corner[axis]))
                })
            });
            shelf.boxes = boxes.collect();
        }
        all
    }
}

/// How the device does the works. Each tool, and the module that has it, is made
/// when it is used for the first time.
pub(crate) struct Workshop {
    /// The tools that authors wrote.
    pub(crate) looks: Looks,
    device: wgpu::Device,
    shared: wgpu::BindGroupLayout,
    /// For tools that read one texture, and for those that read two.
    layouts: [wgpu::PipelineLayout; 2],
    modules: HashMap<&'static str, wgpu::ShaderModule>,
    tools: HashMap<Tool, wgpu::RenderPipeline>,
}

impl Workshop {
    pub(crate) fn new(device: &wgpu::Device, bindings: &Bindings) -> Self {
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let shared = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("works"),
            entries: &[entry(0), entry(1)],
        });
        let groups = [&shared, &bindings.pixels, &bindings.tone];
        let layouts = [2, 3].map(|count| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("works"),
                bind_group_layouts: &groups.map(Some)[..count],
                ..Default::default()
            })
        });
        Self {
            looks: Looks::new(device, groups),
            device: device.clone(),
            shared,
            layouts,
            modules: HashMap::new(),
            tools: HashMap::new(),
        }
    }

    /// Make a tool ready. One that an author wrote is ready before anything is
    /// asked of it.
    pub(crate) fn want(&mut self, tool: Tool) {
        let Some((name, text)) = tool.module() else {
            return;
        };
        self.tools.entry(tool).or_insert_with(|| {
            let module = self.modules.entry(name);
            let module = module.or_insert_with(|| own_shader(&self.device, name, text));
            let layout = &self.layouts[usize::from(tool.reads_two())];
            pipeline(&self.device, layout, module, tool.name())
        });
    }

    pub(crate) fn pipeline(&self, tool: Tool) -> &wgpu::RenderPipeline {
        match tool {
            Tool::Look(number) => self.looks.pipeline(number),
            _ => &self.tools[&tool],
        }
    }

    /// What all works share.
    pub(crate) fn shared(&self, works: &wgpu::Buffer, numbers: &wgpu::Buffer) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("works"),
            layout: &self.shared,
            entries: &[(0, works), (1, numbers)].map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            }),
        })
    }
}

/// Make a tool of a module that has an entry point of this name.
pub(crate) fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    name: &str,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(name),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("everywhere"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(name),
            compilation_options: Default::default(),
            targets: &[Some(STILL.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_work_waits_for_what_it_reads() {
        let mut works = Works::default();
        let mut add = |from, other| {
            works.add(Work {
                tool: Tool::Gather,
                size: [10, 20],
                from,
                other,
                about: About::default(),
            })
        };
        let earlier = add(From::Image(0), None);
        let [a, b] = [add(earlier, None), add(From::Pixels(3), None)];
        let c = add(b, Some(From::Image(1)));
        let _last = add(a, Some(c));
        // What was done before the range is there already.
        let shelves = works.shelves(1..5);
        let turns: Vec<Vec<usize>> = (shelves.iter())
            .map(|shelf| {
                let mut works: Vec<_> = shelf.boxes.iter().map(|&(work, _)| work).collect();
                works.sort();
                works
            })
            .collect();
        assert_eq!(turns, [vec![1, 2], vec![3], vec![4]]);
        assert_eq!(shelves[0].size, [20, 20]);
    }

    #[test]
    fn some_works_fill_a_box_together() {
        let mut works = Works::default();
        let work = |size, from| Work {
            tool: Tool::Light,
            size,
            from,
            other: None,
            about: About::default(),
        };
        let earlier = works.add(work([10, 20], From::Image(0)));
        let part = |min, size| Block { min, size };
        let reads = |wide| {
            let parts = [part([0, 0], [wide, 20]), part([wide as i32, 0], [30, 20])];
            [(From::Image(1), parts[0]), (earlier, parts[1])]
        };
        let mut add = |wide| {
            works.once(reads(wide).to_vec(), |works| {
                for (from, part) in reads(wide) {
                    works.add(work(part.size, from));
                }
                (vec![[0, 0], [wide, 0]], [wide + 30, 20])
            })
        };
        let both = add(40);
        // The same once more, and another part of the same images.
        assert_eq!(add(40), both);
        assert_ne!(add(35), both);
        let last = works.add(work([5, 5], both));
        assert_eq!((both, last), (From::Work(1), From::Work(5)));
        // One of them waits for the first work, so both do.
        let shelves = works.shelves(0..6);
        let boxes: Vec<_> = shelves.iter().map(|shelf| shelf.boxes.clone()).collect();
        let together = vec![(1, [0, 0]), (2, [40, 0]), (3, [0, 20]), (4, [35, 20])];
        assert_eq!(boxes, [vec![(0, [0, 0])], together, vec![(5, [0, 0])]]);
        assert_eq!(shelves[1].size, [70, 40]);
    }

    #[test]
    fn no_pass_keeps_a_device_busy_for_long() {
        let mut works = Works::default();
        // How long all of it takes, and a single pixel.
        let long = [
            (BUSY * 5 / 2, 1),
            (1, 1),
            (BUSY / 3, 1),
            (BUSY / 3, 1),
            (1000, BUSY / 5000),
            (BUSY, 1),
        ];
        let work = |tool| Work {
            tool,
            size: [10, 20],
            from: From::Image(0),
            other: None,
            about: About::default(),
        };
        for (all, most) in long {
            works.add_long(work(Tool::Follow), "lens", all, most);
        }
        // This one is so fast that it doesn't count.
        works.add(work(Tool::Gather));
        let shelf = works.shelves(0..7).remove(0);
        let passes = works.passes(&shelf);
        for pass in &passes {
            let each = pass
                .turns
                .iter()
                .filter_map(|(work, ..)| works.long.get(work));
            assert!(each.map(|turns| turns.each).sum::<u64>() <= BUSY);
        }
        // Three turns, some that fit into one pass, four, and one.
        assert_eq!(
            [0, 1, 4, 5, 6].map(|work| works.turns(work)),
            [3, 1, 4, 1, 1]
        );
        let lens = passes.iter().filter(|pass| pass.name == "lens").count();
        assert!((8..=9).contains(&lens), "{passes:?}");
        let all = passes.iter().flat_map(|pass| &pass.turns);
        let mut all: Vec<_> = all.map(|&(work, _, turn)| (work, turn)).collect();
        all.sort();
        let turns = (0..7).flat_map(|work| (0..works.turns(work)).map(move |turn| (work, turn)));
        assert!(all.into_iter().eq(turns));
    }

    /// A device names the pass that it gave up on. So the name has to say whose
    /// work that was.
    #[test]
    fn works_of_different_names_share_no_pass() {
        let mut works = Works::default();
        let work = || Work {
            tool: Tool::Gather,
            size: [10, 20],
            from: From::Image(0),
            other: None,
            about: About::default(),
        };
        works.add_long(work(), "one", BUSY / 4, 1);
        works.add(work());
        works.add_long(work(), "other", BUSY / 4, 1);
        works.add_long(work(), "one", BUSY / 4, 1);
        works.add(work());
        let shelf = works.shelves(0..5).remove(0);
        let mut named: Vec<_> = (works.passes(&shelf).iter())
            .map(|pass| {
                let mut works: Vec<_> = pass.turns.iter().map(|(work, ..)| *work).collect();
                works.sort();
                (pass.name.to_owned(), works)
            })
            .collect();
        named.sort();
        let expected = [
            ("one", vec![0, 3]),
            ("other", vec![2]),
            ("works", vec![1, 4]),
        ];
        assert_eq!(
            named,
            expected.map(|(name, works)| (name.to_owned(), works))
        );
    }
}
