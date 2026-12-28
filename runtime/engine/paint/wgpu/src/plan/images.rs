//! What goes on an image, in which order.
use super::{
    Coat, Draw, Form, Image, Lay, Step, Tone, Weight,
    nodes::{Limit, List, Node, Together, What, cut, edges, frame, piles},
    stills::{Name, Planner, Role},
};
use crate::{
    cut::Shape,
    footage,
    mark::ends_itself,
    pixels::{Block, covers},
    sheet::COUNTED,
    soften::{self, Spread},
};
use nothing_picture::{
    Blend, Bounds, BoxShadow, Clip, Color, Fill, Ink, Mark, Place, Reading, Scene,
};

/// There is no room to count more masks. A deeper group gets an image of its
/// own. Box shadows go one deeper.
const DEEPEST: u32 = COUNTED - 1;

pub(super) const SOLID: Color = Color {
    red: 1.,
    green: 1.,
    blue: 1.,
    alpha: 1.,
};

/// An image whose steps aren't all known yet.
pub(super) struct Job<'a> {
    image: usize,
    /// The still that it is painted for.
    still: usize,
    /// Glass that shows what is painted before it. The groups that hold it
    /// are still open there.
    until: Option<usize>,
    /// The last one comes next. Groups nest thousands deep, so they wait here.
    todo: Vec<Todo<'a>>,
}

pub(super) enum Todo<'a> {
    /// From one node to another.
    Nodes(usize, usize, On<'a>),
    Step(Step<'a>),
}

/// How things stand on an image.
#[derive(Clone, Copy)]
pub(super) struct On<'a> {
    pub(super) list: List<'a>,
    pub(super) cut: Bounds,
    depth: u32,
    pub(super) fade: f32,
    /// Takes the place of the normal blend.
    blend: Blend,
    /// The first node on this image. It can be the scene that it belongs to.
    pub(super) from: usize,
}

impl<'a> On<'a> {
    /// `needed` is what has to be painted, and `from` the first node of it.
    pub(super) fn new(list: List<'a>, needed: Block, from: usize) -> Self {
        Self {
            list,
            cut: needed.area(),
            depth: 0,
            fade: 1.,
            blend: Blend::Normal,
            from,
        }
    }

    pub(super) fn draw(&self, form: Form<'a>, coat: Coat<'a>, blend: Blend) -> Draw<'a> {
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

    /// For an image that this one shows.
    fn alone(&self, from: usize) -> Self {
        // Both end in the same way at whole pixels.
        Self::new(self.list, self.block(), from)
    }

    /// The pixels that an image takes for it.
    pub(super) fn block(&self) -> Block {
        Block::around(self.cut)
    }
}

impl<'a> Planner<'a, '_> {
    /// Start an image for a still. What goes on it is listed in order.
    pub(super) fn image(&mut self, still: usize, on: &On<'a>, todo: Vec<Todo<'a>>) -> usize {
        self.start(still, on, None, todo, None)
    }

    /// Start an image of what is below some glass.
    pub(super) fn image_below(
        &mut self,
        still: usize,
        on: &On<'a>,
        glass: usize,
        edge: Option<(Form<'a>, Block)>,
    ) -> usize {
        let below = vec![Todo::Nodes(on.from, glass, *on)];
        self.start(still, on, Some(glass), below, edge)
    }

    /// Start an image of a scene that an edge ends.
    pub(super) fn image_within(
        &mut self,
        still: usize,
        on: &On<'a>,
        todo: Vec<Todo<'a>>,
        edge: (Form<'a>, Block),
    ) -> usize {
        self.start(still, on, None, todo, Some(edge))
    }

    /// If it has an edge, how much of each pixel in a block that covers is
    /// painted there, beneath everything else.
    fn start(
        &mut self,
        still: usize,
        on: &On<'a>,
        until: Option<usize>,
        mut todo: Vec<Todo<'a>>,
        edge: Option<(Form<'a>, Block)>,
    ) -> usize {
        let mut block = on.block();
        if let Some((form, beneath)) = edge {
            let on = On::new(on.list, beneath, on.from);
            let white = on.draw(form, Coat::Color(SOLID), Blend::Normal);
            todo.push(Todo::Step(Step::Draw(white)));
            block = block.with(on.block());
        }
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

    /// List the steps of all images that were started.
    pub(super) fn finish_images(&mut self) {
        while let Some(mut job) = self.waiting.pop() {
            while let Some(next) = job.todo.pop() {
                match next {
                    Todo::Step(step) => self.push(&job, step),
                    Todo::Nodes(at, end, on) if at < end => {
                        let next = on.list.node(at).next;
                        job.todo.push(Todo::Nodes(next, end, on));
                        self.node(&mut job, at, on);
                    }
                    Todo::Nodes(..) => {}
                }
            }
        }
    }

    fn push(&mut self, job: &Job<'a>, step: Step<'a>) {
        let step = match step {
            Step::Draw(draw) => match draw.lay {
                Lay::Blend(Blend::Normal | Blend::Multiply | Blend::Screen) => Step::Draw(draw),
                Lay::Blend(mode) => self.mix(draw, mode),
                _ => Step::Draw(draw),
            },
            _ => step,
        };
        self.plan.images[job.image].steps.push(step);
    }

    /// Fixed blend factors cannot see both straight colors. A separate
    /// image looks down at the interrupted parent and up at the finished
    /// source. Its result replaces the parent through the original stencil.
    fn mix(&mut self, draw: Draw<'a>, mode: Blend) -> Step<'a> {
        let Draw {
            cut, depth, fade, ..
        } = draw;
        let block = Block::around(cut);
        let (source, opacity) = match (draw.form, draw.coat, draw.tone) {
            (Form::All, Coat::Image(image), None) => (image, fade),
            _ => {
                let number = self.plan.images.len();
                self.plan.images.push(Image {
                    block,
                    looks_down: false,
                    steps: vec![Step::Draw(Draw {
                        depth: 0,
                        lay: Lay::Blend(Blend::Normal),
                        ..draw
                    })],
                });
                (number, 1.)
            }
        };
        let mixed = self.plan.images.len();
        self.plan.images.push(Image {
            block,
            looks_down: true,
            steps: vec![Step::Draw(Draw {
                form: Form::All,
                cut: block.area(),
                depth: 0,
                coat: Coat::Image(source),
                tone: None,
                fade: opacity,
                lay: Lay::Mix(mode),
            })],
        });
        Step::Draw(Draw {
            form: Form::All,
            cut,
            depth,
            coat: Coat::Image(mixed),
            tone: None,
            fade: 1.,
            lay: Lay::Replace,
        })
    }

    fn draw(&mut self, job: &Job<'a>, draw: Draw<'a>) {
        self.push(job, Step::Draw(draw));
    }

    /// A still of a node, for all of this image that it has to cover.
    fn show(&mut self, still: usize, node: usize, role: Role, on: &On<'a>) -> usize {
        let name = Name::new(on.list, node, role);
        self.shown(still, name, on.cut, on.from)
    }

    fn node(&mut self, job: &mut Job<'a>, at: usize, on: On<'a>) {
        let node = on.list.node(at);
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
            What::Shape {
                shape,
                inks,
                mark,
                crisp,
            } => {
                self.shape(job, at, on, (shape, inks, *mark, *crisp));
            }
            What::BoxShadow {
                shadow,
                edge,
                caster,
            } => self.box_shadow(job, at, on, shadow, edge, caster.as_ref()),
            What::Footage(pixels) => {
                let coat = if footage::shrinks(&place) {
                    Coat::Still(self.show(job.still, at, Role::Alone, &on))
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
                    let alone = on.alone(at);
                    let inside = self.ground(at, scene, alone);
                    let image = self.image(job.still, &alone, inside);
                    self.draw(job, on.draw(Form::All, Coat::Image(image), Blend::Normal));
                } else {
                    let inside = self.ground(at, scene, on);
                    job.todo.extend(inside.into_iter().rev());
                }
            }
            What::Space(scene, _) => {
                let on = self.within_edges(job, node, scene, on);
                let coat = Coat::Still(self.show(job.still, at, Role::Alone, &on));
                self.draw(job, on.draw(Form::All, coat, Blend::Normal));
            }
            What::Part => unreachable!("only a lens shows parts of planes"),
        }
    }

    fn shape(
        &mut self,
        job: &Job<'a>,
        at: usize,
        on: On<'a>,
        (shape, inks, mark, crisp): (&'a Shape, &'a [Ink], Option<&'a Mark>, bool),
    ) {
        let place = on.list.node(at).place;
        let form = match mark {
            Some(mark) if ends_itself(mark) => Form::All,
            _ if crisp => Form::Crisp(shape, place),
            _ => Form::Shape(shape, place),
        };
        let tone = mark.map(|_| Tone {
            still: self.show(job.still, at, Role::Tone, &on),
            inverted: false,
        });
        if piles(inks, mark) {
            let pile = self.show(job.still, at, Role::Alone, &on);
            let draw = on.draw(form, Coat::Still(pile), inks[0].blend);
            self.draw(job, Draw { tone, ..draw });
        } else {
            for ink in inks {
                let draw = on.draw(form, coat(ink, place), ink.blend);
                self.draw(job, Draw { tone, ..draw });
            }
        }
    }

    /// Paint what stands in a group so far. It holds the glass for which this
    /// is painted, so its mask, clip and opacity don't apply yet.
    fn enter(&mut self, job: &mut Job<'a>, at: usize, glass: usize, on: On<'a>) {
        match &on.list.node(at).what {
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
                let below = self.lay_glass(job.still, at, group, on);
                job.todo.extend(below);
            }
            _ => unreachable!("only groups and scenes hold something"),
        }
    }

    /// The background of a scene and what stands in it.
    fn ground(&self, at: usize, scene: &'a Scene, on: On<'a>) -> Vec<Todo<'a>> {
        let on = On { from: at, ..on };
        let background = scene.background.map(|color| {
            let draw = on.draw(Form::All, Coat::Color(color), Blend::Normal);
            Todo::Step(Step::Draw(draw))
        });
        let inside = Todo::Nodes(at + 1, on.list.node(at).mask, on);
        background.into_iter().chain([inside]).collect()
    }

    /// Leave out what lies past the edges of a scene.
    fn within_edges(
        &mut self,
        job: &mut Job<'a>,
        node: &Node<'_>,
        scene: &Scene,
        on: On<'a>,
    ) -> On<'a> {
        let edges = edges(scene);
        let on = On {
            cut: on.cut.within(node.place.around(&edges)),
            ..on
        };
        if node.place.is_upright() || covers(&node.place, &edges, &on.cut) {
            on
        } else {
            self.mask(job, Form::Box(edges, node.place), on)
        }
    }

    /// Let nothing show outside of a form, until what is added to the job from
    /// here on is done.
    fn mask(&mut self, job: &mut Job<'a>, form: Form<'a>, on: On<'a>) -> On<'a> {
        let On { cut, depth, .. } = on;
        self.push(job, Step::Mask { form, cut, depth });
        job.todo.push(Todo::Step(Step::Unmask { cut, depth }));
        On {
            depth: depth + 1,
            ..on
        }
    }

    /// Apply the mask of a group if it has hard edges.
    fn limit(
        &mut self,
        job: &mut Job<'a>,
        node: &Node<'a>,
        group: &'a Together<'a>,
        on: On<'a>,
    ) -> On<'a> {
        match &group.mask {
            Some(Limit::Outline(shape, place)) if place.is_upright() && cut(shape).is_box() => on,
            Some(Limit::Outline(shape, place)) => self.mask(job, Form::Shape(shape, *place), on),
            Some(Limit::Silhouette(mesh)) => self.mask(job, Form::Mesh(mesh, node.place), on),
            Some(Limit::Frame(scene)) => self.within_edges(job, node, scene, on),
            Some(Limit::Painted(_)) | None => on,
        }
    }

    fn straight_group(
        &mut self,
        job: &mut Job<'a>,
        at: usize,
        group: &'a Together<'a>,
        on: On<'a>,
    ) {
        let mut on = self.limit(job, on.list.node(at), group, on);
        on.fade *= group.opacity;
        let below = self.lay_glass(job.still, at, group, on);
        if let Some(blend) = group.blend.filter(|&blend| blend != Blend::Normal) {
            on.blend = blend;
        }
        let inside = self.inside(job.still, at, group, on);
        job.todo.push(inside);
        job.todo.extend(below);
    }

    /// Paint a group on an image of its own first.
    fn own_group(&mut self, job: &mut Job<'a>, at: usize, group: &'a Together<'a>, on: On<'a>) {
        let node = on.list.node(at);
        let on = self.limit(job, node, group, on);
        // What stands in it can need what is below. Then the image starts with
        // that, and in the end takes the place of it.
        let below = node.mixes && group.blend.is_none();
        let inside = on.alone(if below { on.from } else { at + 1 });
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
            todo.extend(self.lay_glass(job.still, at, group, inside));
        }
        todo.push(self.inside(job.still, at, group, inside));
        let weight = self.weight(job.still, at, group, &on);
        if below {
            if weight.is_some() || fade < 1. {
                todo.push(lay(Coat::Below, Lay::Rest(weight), fade));
            }
        } else if let Some(weight) = weight {
            todo.push(lay(Coat::Weight(weight), Lay::Keep, 1.));
        }
        let image = self.image(job.still, &inside, todo);
        self.plan.images[image].looks_down = below;
        let blend = group.blend.unwrap_or(Blend::Normal);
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
    fn inside(&mut self, still: usize, at: usize, group: &'a Together<'a>, on: On<'a>) -> Todo<'a> {
        let effects = group.effects.len();
        if effects == 0 {
            return Todo::Nodes(at + 1, on.list.node(at).mask, on);
        }
        let coat = Coat::Still(self.show(still, at, Role::after(effects), &on));
        Todo::Step(Step::Draw(on.draw(Form::All, coat, Blend::Normal)))
    }

    /// Paint how much of a group shows at each point.
    fn weight(
        &mut self,
        still: usize,
        at: usize,
        group: &'a Together<'a>,
        on: &On<'a>,
    ) -> Option<Weight> {
        let node = on.list.node(at);
        let clip = group
            .clip
            .map(|clip| self.clip(still, clip, node.place, on));
        let Some(Limit::Painted(reading)) = group.mask else {
            return clip;
        };
        let on = on.alone(node.mask);
        let mut todo = vec![Todo::Nodes(node.mask, node.next, on)];
        if let Some(clip) = clip {
            todo.push(Todo::Step(Step::Draw(Draw {
                lay: Lay::Keep,
                ..on.draw(Form::All, Coat::Weight(clip), Blend::Normal)
            })));
        }
        Some(Weight {
            image: self.image(still, &on, todo),
            reading,
            inverted: false,
        })
    }

    fn clip(&mut self, still: usize, clip: &'a Clip, place: Place, on: &On<'a>) -> Weight {
        let on = on.alone(on.from);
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
            image: self.image(still, &on, bents),
            reading: Reading::Alpha,
            inverted: clip.inverted,
        }
    }

    /// What glass shows, laid on what is below it.
    fn lay_glass(
        &mut self,
        still: usize,
        at: usize,
        group: &'a Together<'a>,
        on: On<'a>,
    ) -> Option<Todo<'a>> {
        let node = on.list.node(at);
        let glass = group.glass.as_ref()?;
        let on = On {
            cut: on.cut.within(node.softened),
            ..on
        };
        let spread = Spread::new(glass.sigma, &node.place);
        if on.cut.is_empty() || spread.is_sharp() {
            return None;
        }
        let coat = Coat::Still(self.show(still, at, Role::Behind, &on));
        Some(Todo::Step(Step::Draw(Draw {
            fade: 1.,
            lay: Lay::Replace,
            ..on.draw(Form::All, coat, Blend::Normal)
        })))
    }

    fn box_shadow(
        &mut self,
        job: &mut Job<'a>,
        at: usize,
        on: On<'a>,
        about: &'a BoxShadow,
        edge: &'a Shape,
        caster: Option<&'a Shape>,
    ) {
        let node = on.list.node(at);
        let spread = Spread::new(about.shadow.sigma, &node.place);
        let edge = Form::Shape(edge, node.place);
        let (form, outside, tone) = match caster {
            // A shadow with a sharp edge has the shape of what casts it.
            Some(caster) if spread.is_sharp() => {
                let by = soften::falls(&about.shadow, &node.place);
                let caster = Form::Shape(caster, node.place.moved(by));
                if about.inset {
                    (edge, Some(caster), None)
                } else {
                    (caster, Some(edge), None)
                }
            }
            Some(_) => {
                let tone = Tone {
                    still: self.show(job.still, at, Role::Alone, &on),
                    inverted: about.inset,
                };
                if about.inset {
                    (edge, None, Some(tone))
                } else {
                    (Form::All, Some(edge), Some(tone))
                }
            }
            // Without a hole the shadow falls everywhere.
            None if about.inset => (edge, None, None),
            None => return,
        };
        if let Some(form) = outside {
            self.mask(job, form, on);
        }
        let draw = on.draw(form, Coat::Color(about.shadow.color), Blend::Normal);
        self.draw(job, Draw { tone, ..draw });
    }
}

/// The color of an ink on a thing that stands here.
pub(super) fn coat(ink: &Ink, place: Place) -> Coat<'_> {
    match &ink.fill {
        Fill::Color(color) => Coat::Color(*color),
        Fill::Gradient(gradient) => Coat::Gradient(gradient, place),
        Fill::Image(paint) => Coat::Sampled(paint, place.after(&paint.place)),
    }
}
