//! What a picture takes to paint: which images, and what goes on each of them
//! in which order.
//!
//! An [`Image`] keeps the samples of every pass apart until the end, so what
//! is laid on it later meets the very same edges. A [`Still`] is an image that
//! is finished over all passes before something else reads it. Effects need
//! that, because they read many pixels at once.
pub(crate) mod batch;
pub(crate) mod layout;
pub(crate) mod nodes;
pub(crate) mod order;

use crate::{
    cut::Shape,
    footage,
    lens::Sight,
    mark::ends_itself,
    pixels::{Area, Block, ToPixels},
    sheet::LONGEST,
    soften::{self, Spread},
};
use nodes::{End, Limit, Node, Together, What, cut, edges, fills_pixels, frame, piles};
use nothing_picture::{
    Blend, Bounds, BoxShadow, Clip, Color, Effect, Fill, Gradient, Ink, Mark, Mesh, Pixels,
    Reading, Scene,
};
use std::collections::HashMap;

/// What a picture takes to paint. The numbers in it count from the start of
/// these lists.
#[derive(Debug, Default)]
pub(crate) struct Plan<'a> {
    pub(crate) images: Vec<Image<'a>>,
    /// The first one is the picture itself.
    pub(crate) stills: Vec<Still<'a>>,
}

/// An image that is painted in every pass, on samples of its own. One other
/// image shows it, at one point of its steps.
#[derive(Debug)]
pub(crate) struct Image<'a> {
    pub(crate) block: Block,
    /// Whether it reads the image that shows it. That one has to be painted up
    /// to there first.
    pub(crate) looks_down: bool,
    pub(crate) steps: Vec<Step<'a>>,
}

/// An image that is finished before others read it.
#[derive(Debug)]
pub(crate) struct Still<'a> {
    pub(crate) block: Block,
    pub(crate) source: Source<'a>,
    /// Everything it reads is finished in earlier rounds.
    pub(crate) round: usize,
}

/// What a still is made of. Images count from the start of
/// [`Plan::images`].
#[derive(Debug)]
pub(crate) enum Source<'a> {
    /// The average over all passes.
    Painted(usize),
    /// Coats that lie on each other all over it. One pass is enough, because
    /// colors are read at the centers of pixels.
    Piled(usize),
    /// The average over a few passes. Several of its pixels fall together on
    /// one that shows them.
    Fine(usize),
    /// The planes of a scene, as a lens sees them. For each part of a plane the
    /// still that shows it flat, if something stands there.
    Seen {
        background: Option<Color>,
        sight: &'a Sight<'a>,
        parts: Vec<Option<usize>>,
    },
    /// What effects leave of an image.
    Changed {
        image: usize,
        effects: &'a [Effect],
        place: ToPixels,
    },
    /// The alpha of an image, softened and moved.
    Shadow {
        image: usize,
        spread: Spread,
        by: [f64; 2],
    },
    /// What glass shows of an image. Past the end its outermost colors go on.
    Behind {
        image: usize,
        spread: Spread,
        end: Option<End>,
        /// The part of the image that it looks at.
        looks: Block,
        /// How far away from each pixel the image says how much of it lies in
        /// the glass, unless all do.
        covers: Option<[i32; 2]>,
    },
    /// How strong the ink of a brush is.
    Tone(&'a Mark, ToPixels),
    Footage(&'a Pixels, ToPixels),
}

impl Source<'_> {
    /// The image that has to be painted for it.
    pub(crate) fn image(&self) -> Option<usize> {
        match *self {
            Self::Painted(image)
            | Self::Piled(image)
            | Self::Fine(image)
            | Self::Changed { image, .. }
            | Self::Shadow { image, .. }
            | Self::Behind { image, .. } => Some(image),
            Self::Seen { .. } | Self::Tone(..) | Self::Footage(..) => None,
        }
    }
}

#[derive(Debug)]
pub(crate) enum Step<'a> {
    Draw(Draw<'a>),
    /// Count one mask more inside of a form.
    Mask {
        form: Form<'a>,
        cut: Area,
        /// How many masks are around it.
        depth: u32,
    },
    /// Forget all masks above this depth.
    Unmask {
        cut: Area,
        depth: u32,
    },
}

#[derive(Debug)]
pub(crate) struct Draw<'a> {
    pub(crate) form: Form<'a>,
    /// Nothing shows outside of this.
    pub(crate) cut: Area,
    /// It shows where exactly so many masks are.
    pub(crate) depth: u32,
    pub(crate) coat: Coat<'a>,
    /// How much of the coat shows at each pixel.
    pub(crate) tone: Option<Tone>,
    /// How much of it shows everywhere.
    pub(crate) fade: f32,
    pub(crate) lay: Lay,
}

/// What a draw covers.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Form<'a> {
    Shape(&'a Shape, ToPixels),
    /// Where triangles overlap, the last one shows.
    Mesh(&'a Mesh, ToPixels),
    Box(Bounds, ToPixels),
    /// All that its cut leaves.
    All,
}

/// Where a draw takes its color from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Coat<'a> {
    Color(Color),
    /// In units that stand here.
    Gradient(&'a Gradient, ToPixels),
    /// One unit to a pixel, from a corner that stands here.
    Pixels(&'a Pixels, ToPixels),
    /// Bent with the mesh that it is laid on.
    Bent(&'a Pixels),
    /// Counts from the start of [`Plan::stills`].
    Still(usize),
    /// An image of the same pass, sample by sample.
    Image(usize),
    /// How much of a group shows, as an alpha.
    Weight(Weight),
    /// The image that shows this one, as far as it is painted.
    Below,
    /// The same, except for what a weight, faded as well, lets show instead.
    Rest(Weight),
}

/// An image that says how much of a group shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Weight {
    pub(crate) image: usize,
    pub(crate) reading: Reading,
    pub(crate) inverted: bool,
}

/// The alpha of a still.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tone {
    pub(crate) still: usize,
    pub(crate) inverted: bool,
}

/// How a draw changes what is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Lay {
    Blend(Blend),
    /// Takes its place.
    Replace,
    /// Leaves as much of it as the coat is opaque.
    Keep,
    /// Adds up with it.
    Add,
}

/// The longest side of an image. Its texture has some pixels around it.
const LONG: u32 = LONGEST - 64;

/// Masks are counted in eight bits. A deeper group gets an image of its own.
/// Box shadows go one deeper.
const DEEPEST: u32 = 254;

const SOLID: Color = Color {
    red: 1.,
    green: 1.,
    blue: 1.,
    alpha: 1.,
};

impl<'a> Plan<'a> {
    /// Plan the part of a picture that lies in a window.
    pub(crate) fn new(nodes: &'a [Node<'a>], window: Block) -> Self {
        let mut planner = Planner {
            nodes,
            plan: Self::default(),
            stills: HashMap::new(),
            reads: Vec::new(),
            waiting: Vec::new(),
        };
        let all = Todo::Nodes(0, nodes.len(), On::new(window, 0));
        planner.still((usize::MAX, Role::Painted), window, |planner, still| {
            Source::Painted(planner.image(still, window, None, vec![all]))
        });
        while let Some(job) = planner.waiting.pop() {
            planner.work(job);
        }
        planner.count_rounds();
        planner.plan
    }

    /// Whether no image takes more than so many pixels, and each fits on a
    /// texture.
    pub(crate) fn fits(&self, room: u64) -> bool {
        let images = self.images.iter().map(|image| &image.block);
        let mut blocks = images.chain(self.stills.iter().map(|still| &still.block));
        blocks.all(|block| block.count() <= room && block.size.iter().all(|&side| side <= LONG))
    }
}

struct Planner<'a> {
    nodes: &'a [Node<'a>],
    plan: Plan<'a>,
    /// Each still is made once, however many images show it.
    stills: HashMap<(usize, Role), usize>,
    /// Which stills each still reads.
    reads: Vec<Vec<usize>>,
    waiting: Vec<Job<'a>>,
}

/// What a still is for, of all that a node needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Role {
    Painted,
    Behind,
    Tone,
}

/// An image whose steps aren't all known yet.
struct Job<'a> {
    image: usize,
    /// The still that it is painted for.
    still: usize,
    /// Glass that shows what is painted before it. The groups that hold it
    /// are still open there.
    until: Option<usize>,
    /// The last one comes next. Groups nest thousands deep, so they wait here.
    todo: Vec<Todo<'a>>,
}

enum Todo<'a> {
    /// From one node to another.
    Nodes(usize, usize, On),
    Step(Step<'a>),
}

/// How things stand on an image.
#[derive(Clone, Copy)]
struct On {
    cut: Area,
    depth: u32,
    fade: f32,
    /// Takes the place of the normal blend.
    blend: Blend,
    /// The first node on this image. It can be the scene that it belongs to.
    from: usize,
}

impl On {
    fn new(block: Block, from: usize) -> Self {
        Self {
            cut: block.area(),
            depth: 0,
            fade: 1.,
            blend: Blend::Normal,
            from,
        }
    }

    fn draw<'a>(&self, form: Form<'a>, coat: Coat<'a>, blend: Blend) -> Draw<'a> {
        let blend = match blend {
            Blend::Normal => self.blend,
            other => other,
        };
        Draw {
            form,
            cut: self.cut,
            depth: self.depth,
            coat,
            tone: None,
            fade: self.fade,
            lay: Lay::Blend(blend),
        }
    }
}

impl<'a> Planner<'a> {
    fn still(
        &mut self,
        key: (usize, Role),
        block: Block,
        source: impl FnOnce(&mut Self, usize) -> Source<'a>,
    ) -> usize {
        if let Some(&still) = self.stills.get(&key) {
            return still;
        }
        let still = self.plan.stills.len();
        self.stills.insert(key, still);
        self.reads.push(Vec::new());
        self.plan.stills.push(Still {
            block,
            source: Source::Painted(usize::MAX),
            round: 0,
        });
        self.plan.stills[still].source = source(self, still);
        still
    }

    /// Start an image. What goes on it is listed in order.
    fn image(
        &mut self,
        still: usize,
        block: Block,
        until: Option<usize>,
        mut todo: Vec<Todo<'a>>,
    ) -> usize {
        let image = self.plan.images.len();
        self.plan.images.push(Image {
            block,
            looks_down: false,
            steps: Vec::new(),
        });
        todo.reverse();
        self.waiting.push(Job {
            image,
            still,
            until,
            todo,
        });
        image
    }

    fn work(&mut self, mut job: Job<'a>) {
        while let Some(next) = job.todo.pop() {
            match next {
                Todo::Step(step) => self.push(&job, step),
                Todo::Nodes(at, end, on) if at < end => {
                    job.todo.push(Todo::Nodes(self.nodes[at].next, end, on));
                    self.node(&mut job, at, on);
                }
                Todo::Nodes(..) => {}
            }
        }
    }

    fn push(&mut self, job: &Job<'a>, step: Step<'a>) {
        if let Step::Draw(draw) = &step {
            let reads = &mut self.reads[job.still];
            if let Coat::Still(still) = draw.coat {
                reads.push(still);
            }
            reads.extend(draw.tone.map(|tone| tone.still));
        }
        self.plan.images[job.image].steps.push(step);
    }

    fn draw(&mut self, job: &Job<'a>, draw: Draw<'a>) {
        self.push(job, Step::Draw(draw));
    }

    fn node(&mut self, job: &mut Job<'a>, at: usize, on: On) {
        let node = &self.nodes[at];
        if let Some(glass) = job.until.filter(|&glass| glass < node.next) {
            return self.enter(job, at, glass, on);
        }
        let on = On {
            cut: on.cut.within(node.area),
            ..on
        };
        if on.cut.is_empty() {
            return;
        }
        let place = node.place;
        match &node.what {
            What::Shape { shape, inks, mark } => {
                let form = match mark {
                    Some(mark) if ends_itself(mark) => Form::All,
                    _ => Form::Shape(shape, place),
                };
                let tone = mark.map(|mark| Tone {
                    still: self.still((at, Role::Tone), Block::around(node.area), |_, _| {
                        Source::Tone(mark, place)
                    }),
                    inverted: false,
                });
                let mut draw = |coat, blend| {
                    let draw = on.draw(form, coat, blend);
                    self.draw(job, Draw { tone, ..draw });
                };
                if piles(inks, *mark) {
                    let pile = self.pile(at, inks);
                    let draw = on.draw(form, Coat::Still(pile), inks[0].blend);
                    self.draw(job, Draw { tone, ..draw });
                } else {
                    for ink in *inks {
                        draw(coat(ink, place), ink.blend);
                    }
                }
            }
            What::BoxShadow {
                shadow,
                edge,
                caster,
            } => self.box_shadow(job, at, on, shadow, edge, caster.as_ref()),
            What::Footage(pixels) => {
                let coat = if footage::shrinks(&place) {
                    let block = Block::around(node.area);
                    let source = Source::Footage(pixels, place);
                    Coat::Still(self.still((at, Role::Painted), block, |_, _| source))
                } else {
                    Coat::Pixels(pixels, place)
                };
                let form = Form::Box(frame(pixels), place);
                self.draw(job, on.draw(form, coat, Blend::Normal));
            }
            What::Bent(bent) => {
                let form = Form::Mesh(&bent.mesh, place);
                self.draw(job, on.draw(form, Coat::Bent(&bent.image), Blend::Normal));
            }
            What::Together(group) => {
                if node.own || on.depth >= DEEPEST {
                    self.own_group(job, at, group, on);
                } else {
                    self.straight_group(job, at, group, on);
                }
            }
            What::Scene(scene) => {
                let on = self.within_edges(job, node, scene, on);
                if node.own || on.depth >= DEEPEST {
                    let block = Block::around(on.cut);
                    let inside = self.ground(at, scene, On::new(block, at));
                    let image = self.image(job.still, block, None, inside);
                    self.draw(job, on.draw(Form::All, Coat::Image(image), Blend::Normal));
                } else {
                    let inside = self.ground(at, scene, on);
                    job.todo.extend(inside.into_iter().rev());
                }
            }
            What::Space(scene, sight) => {
                let on = self.within_edges(job, node, scene, on);
                let coat = Coat::Still(self.space(at, scene, sight));
                self.draw(job, on.draw(Form::All, coat, Blend::Normal));
            }
            What::Part => unreachable!("only a lens shows parts of planes"),
        }
    }

    /// What a lens shows of a scene.
    fn space(&mut self, at: usize, scene: &'a Scene, sight: &'a Sight<'a>) -> usize {
        let node = &self.nodes[at];
        let shown = Block::around(node.area);
        self.still((at, Role::Painted), shown, |planner, still| {
            let mut parts = Vec::new();
            let mut part = at + 1;
            while part < node.mask {
                let image = (!planner.nodes[part].area.is_empty()).then(|| planner.part(part));
                planner.reads[still].extend(image);
                parts.push(image);
                part = planner.nodes[part].next;
            }
            Source::Seen {
                background: scene.background,
                sight,
                parts,
            }
        })
    }

    /// A part of a plane, seen from right in front of it.
    fn part(&mut self, at: usize) -> usize {
        let node = &self.nodes[at];
        let block = Block::around(node.area);
        self.still((at, Role::Painted), block, |planner, still| {
            let inside = Todo::Nodes(at + 1, node.mask, On::new(block, at + 1));
            Source::Fine(planner.image(still, block, None, vec![inside]))
        })
    }

    /// Paint what stands in a group so far. It holds the glass for which this
    /// is painted, so its mask, clip and opacity don't apply yet.
    fn enter(&mut self, job: &mut Job<'a>, at: usize, glass: usize, on: On) {
        let node = &self.nodes[at];
        match &node.what {
            What::Scene(scene) => {
                let ground = self.ground(at, scene, on);
                let ground = ground.into_iter().map(|todo| match todo {
                    Todo::Nodes(from, _, on) => Todo::Nodes(from, glass, on),
                    step => step,
                });
                job.todo.extend(ground.rev());
            }
            What::Together(group) => {
                job.todo.push(Todo::Nodes(at + 1, glass, on));
                let below = self.behind(at, group, on);
                job.todo.extend(below);
            }
            _ => unreachable!("only groups and scenes hold something"),
        }
    }

    /// The background of a scene and what stands in it.
    fn ground(&self, at: usize, scene: &'a Scene, on: On) -> Vec<Todo<'a>> {
        let on = On { from: at, ..on };
        let background = scene.background.map(|color| {
            let draw = on.draw(Form::All, Coat::Color(color), Blend::Normal);
            Todo::Step(Step::Draw(draw))
        });
        let inside = Todo::Nodes(at + 1, self.nodes[at].mask, on);
        background.into_iter().chain([inside]).collect()
    }

    /// Leave out what lies past the edges of a scene.
    fn within_edges(&mut self, job: &mut Job<'a>, node: &Node<'_>, scene: &Scene, on: On) -> On {
        let edges = edges(scene);
        let on = On {
            cut: on.cut.within(node.place.area(&edges)),
            ..on
        };
        if node.place.is_upright() || node.place.covers(&edges, &on.cut) {
            on
        } else {
            self.mask(job, Form::Box(edges, node.place), on)
        }
    }

    /// Let nothing show outside of a form, until what is added to the job from
    /// here on is done.
    fn mask(&mut self, job: &mut Job<'a>, form: Form<'a>, on: On) -> On {
        let On { cut, depth, .. } = on;
        self.push(job, Step::Mask { form, cut, depth });
        job.todo.push(Todo::Step(Step::Unmask { cut, depth }));
        On {
            depth: depth + 1,
            ..on
        }
    }

    /// Apply the mask of a group if it has hard edges.
    fn limit(&mut self, job: &mut Job<'a>, node: &Node<'a>, group: &'a Together<'a>, on: On) -> On {
        match &group.mask {
            Some(Limit::Outline(shape, place)) if place.is_upright() && cut(shape).is_box() => on,
            Some(Limit::Outline(shape, place)) => self.mask(job, Form::Shape(shape, *place), on),
            Some(Limit::Silhouette(mesh)) => self.mask(job, Form::Mesh(mesh, node.place), on),
            Some(Limit::Painted(_)) | None => on,
        }
    }

    fn straight_group(&mut self, job: &mut Job<'a>, at: usize, group: &'a Together<'a>, on: On) {
        let mut on = self.limit(job, &self.nodes[at], group, on);
        on.fade *= group.opacity;
        let below = self.behind(at, group, on);
        if let Some(merged) = group.merged
            && merged.blend != Blend::Normal
        {
            on.blend = merged.blend;
        }
        let inside = self.inside(at, group, on);
        job.todo.extend(inside);
        job.todo.extend(below);
    }

    /// Paint a group on an image of its own first.
    fn own_group(&mut self, job: &mut Job<'a>, at: usize, group: &'a Together<'a>, on: On) {
        let node = &self.nodes[at];
        let on = self.limit(job, node, group, on);
        let block = Block::around(on.cut);
        // What stands in it can need what is below. Then the image starts with
        // that, and in the end takes the place of it.
        let below = node.mixes && group.merged.is_none();
        let inside = On::new(block, if below { on.from } else { at + 1 });
        let fade = on.fade * group.opacity;
        let lay = |coat, lay, fade| {
            Todo::Step(Step::Draw(Draw {
                lay,
                fade,
                ..inside.draw(Form::All, coat, Blend::Normal)
            }))
        };
        let mut todo = Vec::new();
        if below {
            todo.push(lay(Coat::Below, Lay::Replace, 1.));
            todo.extend(self.behind(at, group, inside));
        }
        todo.extend(self.inside(at, group, inside));
        match (self.weight(job.still, at, group, block), below) {
            (Some(weight), true) => {
                todo.push(lay(Coat::Weight(weight), Lay::Keep, fade));
                todo.push(lay(Coat::Rest(weight), Lay::Add, fade));
            }
            (Some(weight), false) => todo.push(lay(Coat::Weight(weight), Lay::Keep, 1.)),
            (None, true) => {
                todo.push(lay(Coat::Color(SOLID), Lay::Keep, fade));
                todo.push(lay(Coat::Below, Lay::Add, 1. - fade));
            }
            (None, false) => {}
        }
        let image = self.image(job.still, block, None, todo);
        self.plan.images[image].looks_down = below;
        let blend = group.merged.map_or(Blend::Normal, |merged| merged.blend);
        let draw = on.draw(Form::All, Coat::Image(image), blend);
        let draw = if below {
            Draw {
                fade: 1.,
                lay: Lay::Replace,
                ..draw
            }
        } else {
            Draw { fade, ..draw }
        };
        self.draw(job, draw);
    }

    /// What stands in a group, after its effects.
    fn inside(&mut self, at: usize, group: &'a Together<'a>, on: On) -> Option<Todo<'a>> {
        let effects = group.effects();
        if effects.is_empty() {
            return Some(Todo::Nodes(at + 1, self.nodes[at].mask, on));
        }
        let coat = Coat::Still(self.changed(at, effects)?);
        let draw = on.draw(Form::All, coat, Blend::Normal);
        Some(Todo::Step(Step::Draw(draw)))
    }

    /// Paint how much of a group shows at each point.
    fn weight(
        &mut self,
        still: usize,
        at: usize,
        group: &'a Together<'a>,
        block: Block,
    ) -> Option<Weight> {
        let node = &self.nodes[at];
        let clip = group
            .clip
            .map(|clip| self.clip(still, clip, node.place, block));
        let Some(Limit::Painted(reading)) = group.mask else {
            return clip;
        };
        let on = On::new(block, node.mask);
        let mut todo = vec![Todo::Nodes(node.mask, node.next, on)];
        if let Some(clip) = clip {
            todo.push(Todo::Step(Step::Draw(Draw {
                lay: Lay::Keep,
                ..on.draw(Form::All, Coat::Weight(clip), Blend::Normal)
            })));
        }
        Some(Weight {
            image: self.image(still, block, None, todo),
            reading,
            inverted: false,
        })
    }

    fn clip(&mut self, still: usize, clip: &'a Clip, place: ToPixels, block: Block) -> Weight {
        let on = On::new(block, 0);
        let bents = clip.by.iter().map(|bent| {
            let form = Form::Mesh(&bent.mesh, place);
            Todo::Step(Step::Draw(on.draw(
                form,
                Coat::Bent(&bent.image),
                Blend::Normal,
            )))
        });
        let bents = bents.collect();
        Weight {
            image: self.image(still, block, None, bents),
            reading: Reading::Alpha,
            inverted: clip.inverted,
        }
    }

    /// What glass shows, laid on what is below it.
    fn behind(&mut self, at: usize, group: &'a Together<'a>, on: On) -> Option<Todo<'a>> {
        let node = &self.nodes[at];
        let glass = group.glass.as_ref()?;
        let spread = Spread::new(glass.sigma, &node.place);
        let mut looks = node.softened.grown(spread.reach());
        if let Some(end) = &glass.end {
            looks = looks.within(end.place.area_of(&end.area));
        }
        if looks.is_empty() || spread.is_sharp() {
            return None;
        }
        let shown = Block::around(node.softened);
        let edge = (glass.within.as_ref()).filter(|shape| !fills_pixels(shape, &node.place));
        let still = self.still((at, Role::Behind), shown, |planner, still| {
            let looks = Block::around(looks);
            let mut block = looks;
            let mut todo = vec![Todo::Nodes(on.from, at, On::new(looks, on.from))];
            // Along the edge of a shape, sharp and softened mix as light. So
            // how much of each pixel it covers has to be known. That is painted
            // beneath what the glass looks at.
            let covers = edge.map(|shape| {
                let beneath = Block {
                    min: [looks.min[0], looks.min[1] + looks.size[1] as i32],
                    size: shown.size,
                };
                block.size = [
                    looks.size[0].max(shown.size[0]),
                    looks.size[1] + shown.size[1],
                ];
                let by = [0, 1].map(|axis| beneath.min[axis] - shown.min[axis]);
                let form = Form::Shape(shape, node.place.moved(by.map(f64::from)));
                let draw = On::new(beneath, at).draw(form, Coat::Color(SOLID), Blend::Normal);
                todo.push(Todo::Step(Step::Draw(draw)));
                by
            });
            Source::Behind {
                image: planner.image(still, block, Some(at), todo),
                spread,
                end: glass.end,
                looks,
                covers,
            }
        });
        Some(Todo::Step(Step::Draw(Draw {
            cut: on.cut.within(shown.area()),
            fade: 1.,
            lay: Lay::Replace,
            ..on.draw(Form::All, Coat::Still(still), Blend::Normal)
        })))
    }

    /// What effects leave of the things in a group, unless that is nothing.
    fn changed(&mut self, at: usize, effects: &'a [Effect]) -> Option<usize> {
        let node = &self.nodes[at];
        let looks = effects.iter().rev().fold(node.area, |area, effect| {
            area.grown(soften::reads(effect, &node.place))
        });
        let block = Block::around(node.inside.within(looks));
        if block.is_empty() {
            return None;
        }
        let shown = Block::around(node.area);
        Some(self.still((at, Role::Painted), shown, |planner, still| {
            let inside = Todo::Nodes(at + 1, node.mask, On::new(block, at + 1));
            Source::Changed {
                image: planner.image(still, block, None, vec![inside]),
                effects,
                place: node.place,
            }
        }))
    }

    /// Lay several inks on each other, before their shape cuts them.
    fn pile(&mut self, at: usize, inks: &'a [Ink]) -> usize {
        let node = &self.nodes[at];
        let block = Block::around(node.area);
        self.still((at, Role::Painted), block, |planner, still| {
            let on = On::new(block, at);
            let coats = inks.iter().enumerate().map(|(above, ink)| {
                let blend = if above == 0 { Blend::Normal } else { ink.blend };
                let draw = on.draw(Form::All, coat(ink, node.place), blend);
                Todo::Step(Step::Draw(draw))
            });
            let coats = coats.collect();
            Source::Piled(planner.image(still, block, None, coats))
        })
    }

    fn box_shadow(
        &mut self,
        job: &mut Job<'a>,
        at: usize,
        on: On,
        about: &'a BoxShadow,
        edge: &'a Shape,
        caster: Option<&'a Shape>,
    ) {
        let node = &self.nodes[at];
        let spread = Spread::new(about.shadow.sigma, &node.place);
        let by = soften::falls(&about.shadow, &node.place);
        let edge = Form::Shape(edge, node.place);
        let (form, outside, tone) = match caster {
            // A shadow with a sharp edge has the shape of what casts it.
            Some(caster) if spread.is_sharp() => {
                let caster = Form::Shape(caster, node.place.moved(by));
                if about.inset {
                    (edge, Some(caster), None)
                } else {
                    (caster, Some(edge), None)
                }
            }
            _ => {
                let still = caster.and_then(|caster| self.shadow(at, caster, spread, by));
                let inverted = about.inset;
                let tone = still.map(|still| Tone { still, inverted });
                if about.inset {
                    // Without a hole the shadow falls everywhere.
                    (edge, None, tone)
                } else if tone.is_some() {
                    (Form::All, Some(edge), tone)
                } else {
                    return;
                }
            }
        };
        if let Some(form) = outside {
            self.mask(job, form, on);
        }
        let draw = on.draw(form, Coat::Color(about.shadow.color), Blend::Normal);
        self.draw(job, Draw { tone, ..draw });
    }

    /// The soft shadow that a shape casts, unless none of it is seen.
    fn shadow(
        &mut self,
        at: usize,
        caster: &'a Shape,
        spread: Spread,
        by: [f64; 2],
    ) -> Option<usize> {
        let node = &self.nodes[at];
        let looks = node.area.grown(soften::casts(&spread, by));
        let area = node.place.area(&cut(caster).bounds);
        let block = Block::around(area.within(looks));
        if block.is_empty() {
            return None;
        }
        let shown = Block::around(node.area);
        Some(self.still((at, Role::Painted), shown, |planner, still| {
            let form = Form::Shape(caster, node.place);
            let white = On::new(block, at).draw(form, Coat::Color(SOLID), Blend::Normal);
            let white = Todo::Step(Step::Draw(white));
            Source::Shadow {
                image: planner.image(still, block, None, vec![white]),
                spread,
                by,
            }
        }))
    }

    /// Find out in which order stills have to be finished.
    fn count_rounds(&mut self) {
        let mut readers = vec![Vec::new(); self.reads.len()];
        let mut open = Vec::new();
        for (reader, reads) in self.reads.iter().enumerate() {
            open.push(reads.len());
            for &still in reads {
                readers[still].push(reader);
            }
        }
        let stills = &mut self.plan.stills;
        let mut ready: Vec<_> = (0..open.len()).filter(|&still| open[still] == 0).collect();
        while let Some(still) = ready.pop() {
            for &reader in &readers[still] {
                stills[reader].round = stills[reader].round.max(stills[still].round + 1);
                open[reader] -= 1;
                if open[reader] == 0 {
                    ready.push(reader);
                }
            }
        }
    }
}

fn coat(ink: &Ink, place: ToPixels) -> Coat<'_> {
    match &ink.fill {
        Fill::Color(color) => Coat::Color(*color),
        Fill::Gradient(gradient) => Coat::Gradient(gradient, place),
        Fill::Image { pixels, place: at } => Coat::Pixels(pixels, place.stand(at)),
    }
}
