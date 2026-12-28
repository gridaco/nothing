//! Lists everything in a picture that can be seen through a window.
use super::{Glass, Limit, Node, Study, Subject, Things, Together, What, edges};
use crate::{
    cut::{Cuts, rough},
    effects,
    end::End,
    lens::Sight,
    pixels::{Block, Growth},
    soften::Spread,
};
use nothing_picture::{
    Blend, Bounds, Content, Effect, Group, Iter, Kind, Mask, Merged, Place, Plane, Scene, Shape,
    Shared, Standing,
};

/// The nodes of a picture or of a study. None of them is measured yet.
pub(super) fn listed<'p>(subject: &Subject<'p>, window: Block, cuts: &mut Cuts) -> Vec<Node<'p>> {
    let mut list = List {
        nodes: Vec::new(),
        steps: Vec::new(),
        cuts,
    };
    let shown = |window| subject.shown(window).area();
    let around = |place, end| Around {
        place,
        seen: Seen {
            here: shown(window),
            anywhere: shown(subject.block()),
            plain: None,
        },
        end,
        on_part: false,
    };
    match subject {
        Subject::Picture(picture) => {
            let place = Place::scaled(picture.scale.map(f64::from));
            list.open(&picture.scene, around(place, None));
        }
        Subject::Study(study) => list.study(study, around(study.place, study.around)),
    }
    list.finish();
    list.nodes
}

/// Scenes nest thousands of groups, so what is still to do waits on the heap.
struct List<'a, 'c> {
    nodes: Vec<Node<'a>>,
    steps: Vec<Step<'a>>,
    cuts: &'c mut Cuts,
}

enum Step<'a> {
    Things(Iter<'a>, Around),
    /// What can be seen of a plane, on an image at this place.
    Part(&'a Plane, Place, Bounds),
    /// Everything that stands in a node is listed, its mask is next.
    Mask(usize),
    /// Its mask is listed too.
    End(usize),
}

/// What holds a thing.
#[derive(Clone, Copy)]
struct Around {
    place: Place,
    seen: Seen,
    end: Option<End>,
    /// Whether all of this stands on a plane.
    on_part: bool,
}

impl Around {
    /// A group that stands here. Nothing changes what is in it but this.
    fn group<'a>(&self, things: Things<'a>, merged: Option<&'a Merged>) -> Together<'a> {
        Together {
            glass: None,
            blend: merged.map(|merged| merged.blend),
            effects: merged.map_or(&[], |merged| effects::busy(&merged.effects)),
            things,
            shows: self.seen.anywhere,
            on_part: self.on_part,
            end: self.end,
            clip: None,
            mask: None,
            opacity: 1.,
        }
    }

    /// The same for what stands in a group, before some steps change it.
    fn before(self, steps: &[Effect]) -> Self {
        let before = |seen: Seen, effect| seen.before(effect, &self.place);
        Self {
            seen: steps.iter().fold(self.seen, before),
            ..self
        }
    }
}

/// What can be seen of something.
#[derive(Clone, Copy)]
struct Seen {
    /// Through the window, and by all that shows there.
    here: Bounds,
    /// In the whole picture.
    anywhere: Bounds,
    /// The same, if there is an author's shader and it only looked at the points
    /// that it is asked for.
    plain: Option<Bounds>,
}

impl Seen {
    fn each(self, change: impl Fn(Bounds) -> Bounds) -> Self {
        Self {
            here: change(self.here),
            anywhere: change(self.anywhere),
            plain: self.plain.map(change),
        }
    }

    /// What an effect has to see, to show that.
    fn before(self, effect: &Effect, place: &Place) -> Self {
        let needs = self.each(|area| effects::needs(area, effect, place));
        match effect {
            Effect::Look(_) => Self {
                plain: self.plain.or(Some(self.anywhere)),
                ..needs
            },
            _ => needs,
        }
    }
}

impl<'a> List<'a, '_> {
    fn finish(&mut self) {
        while let Some(step) = self.steps.pop() {
            match step {
                Step::Things(mut things, around) => {
                    if let Some(thing) = things.next() {
                        self.steps.push(Step::Things(things, around));
                        self.add(thing, around);
                    }
                }
                Step::Part(plane, place, seen) => self.part(plane, place, seen),
                Step::Mask(at) => self.nodes[at].mask = self.nodes.len(),
                Step::End(at) => self.nodes[at].next = self.nodes.len(),
            }
        }
    }

    fn push(&mut self, what: What<'a>, place: Place, seen: Bounds) {
        let next = self.nodes.len() + 1;
        self.nodes.push(Node::new(what, place, seen, next..next));
    }

    fn add(&mut self, thing: Standing<'a>, around: Around) {
        let place = around.place.after(&thing.item.place);
        // Every window cuts an outline as the whole picture needs it. Only on a
        // plane in space, each cuts what it shows itself.
        let Seen {
            here: seen,
            anywhere,
            ..
        } = around.seen;
        let what = match &thing.item.kind {
            Kind::Drawing(drawing) => {
                let (outline, mark) = match &drawing.shape {
                    Shape::Outline(outline) | Shape::Crisp(outline) => (outline, None),
                    Shape::Mark(mark) => (&mark.footprint, Some(mark)),
                };
                if place.around(&rough(outline)).within(seen).is_empty() {
                    return;
                }
                What::Shape {
                    shape: self.cuts.want(outline, &place, &anywhere),
                    inks: &drawing.inks,
                    crisp: matches!(drawing.shape, Shape::Crisp(_)),
                    mark,
                }
            }
            Kind::BoxShadow(shadow) => {
                let looks = effects::needs(anywhere, &Effect::DropShadow(shadow.shadow), &place);
                What::BoxShadow {
                    shadow,
                    edge: self.cuts.want(&shadow.edge, &place, &anywhere),
                    caster: (shadow.caster.as_ref())
                        .map(|caster| self.cuts.want(&Shared::new(caster.clone()), &place, &looks)),
                }
            }
            Kind::Footage(frame) => What::Footage(frame),
            Kind::Bent(bent) => What::Bent(bent),
            Kind::Group(group) => {
                let around = Around { place, ..around };
                return self.group(group, (thing.inside, thing.mask), around);
            }
            Kind::Scene(scene) => return self.open(scene, Around { place, ..around }),
        };
        self.push(what, place, seen);
    }

    fn group(&mut self, group: &'a Group, (inside, mask): (Iter<'a>, Iter<'a>), around: Around) {
        if group.opacity <= 0. {
            return;
        }
        let (place, seen) = (around.place, around.seen.here);
        let anywhere = around.seen.anywhere;
        let things = || Things::Group(inside.clone());
        // Some glass softens nothing. It is only there for its box.
        let behind = group.behind.as_ref().filter(|behind| behind.sigma != 0.);
        let glass = behind.map(|behind| Glass {
            sigma: behind.sigma,
            within: (behind.within.as_ref())
                .map(|outline| self.cuts.want(outline, &place, &anywhere)),
        });
        let limit = group.mask.as_ref().map(|mask| match mask {
            Mask::Outline { place: at, outline } => {
                let at = place.after(at);
                Limit::Outline(self.cuts.want(outline, &at, &anywhere), at)
            }
            Mask::Silhouette(mesh) => Limit::Silhouette(mesh),
            Mask::Painted { reading, .. } => Limit::Painted(*reading),
        });
        let at = self.nodes.len();
        let merged = group.merged.as_ref();
        let two = glass.is_some() && merged.is_some();
        let together = Together {
            glass,
            clip: group.clip.as_ref(),
            mask: limit,
            opacity: group.opacity,
            ..around.group(things(), merged.filter(|_| !two))
        };
        self.push(What::Together(together), place, seen);
        self.steps.push(Step::End(at));
        self.steps.push(Step::Things(mask, around));
        self.steps.push(Step::Mask(at));
        if two {
            let merged = around.group(things(), merged);
            self.push(What::Together(merged), place, seen);
            self.hold(at + 1);
        }
        let steps = merged.map_or(&[][..], |merged| &merged.effects);
        self.steps.push(Step::Things(inside, around.before(steps)));
    }

    /// List what a study shows, in a group with the steps of the look that reads
    /// it.
    fn study(&mut self, study: &Study<'a>, around: Around) {
        let steps = study.steps;
        let before = &steps[..steps.len() - 1];
        match &study.things {
            Things::Scene(scene) => self.scene(scene, around, (steps, before)),
            Things::Group(things) => {
                let group = Together {
                    blend: Some(Blend::Normal),
                    effects: steps,
                    ..around.group(study.things.clone(), None)
                };
                let at = self.nodes.len();
                self.push(What::Together(group), around.place, around.seen.here);
                self.hold(at);
                let mut inside = around.before(before);
                // Glass near the edge of a window shows what stands beyond.
                let reach = glass_reach(things.clone(), around.place);
                inside.seen = inside.seen.each(|area| reach.around(area));
                self.steps.push(Step::Things(things.clone(), inside));
            }
        }
    }

    /// List a scene that stands at the place around it.
    fn open(&mut self, scene: &'a Scene, around: Around) {
        let steps = effects::busy(&scene.effects);
        self.scene(scene, around, (steps, steps));
    }

    /// The same with some steps of its camera, if there are any. `before` are
    /// those that change what is seen of it.
    fn scene(
        &mut self,
        scene: &'a Scene,
        around: Around,
        (steps, before): (&'a [Effect], &'a [Effect]),
    ) {
        let place = around.place;
        let ground = place.around(&edges(scene));
        let mut visible = around.seen.each(|area| area.within(ground));
        if visible.here.is_empty() {
            return;
        }
        let end = End::of(scene, place);
        if !steps.is_empty() {
            let around = Around {
                seen: visible,
                ..around
            };
            let camera = Together {
                blend: Some(Blend::Normal),
                effects: steps,
                mask: Some(Limit::Frame(scene)),
                ..around.group(Things::Scene(scene), None)
            };
            let at = self.nodes.len();
            self.push(What::Together(camera), place, visible.here);
            self.hold(at);
            for effect in before.iter().rev() {
                visible = visible
                    .before(effect, &place)
                    .each(|area| end.nearest(area));
            }
        }
        if let Content::Flat { view, items } = &scene.content
            && !visible.here.holds(&ground)
        {
            // Glass near the edge of what is seen shows what stands beyond.
            let reach = glass_reach(items.iter(), place.after(view));
            visible = visible.each(|area| reach.around(area).within(ground));
        }
        let at = self.nodes.len();
        match &scene.content {
            Content::Flat { view, items } => {
                self.push(What::Scene(scene), place, visible.here);
                self.hold(at);
                let around = Around {
                    place: place.after(view),
                    seen: visible,
                    end: Some(End {
                        whole: false,
                        ..end
                    }),
                    ..around
                };
                let things = items.iter();
                self.nodes.reserve(things.deep().len());
                self.steps.push(Step::Things(things, around));
            }
            Content::Space(space) => {
                let stands = (place, around.on_part);
                let seen = (visible.here, visible.plain);
                let sight = Sight::new(space, scene.extent, stands, seen);
                let Some(sight) = sight else {
                    return;
                };
                let parts = sight.parts.iter().rev();
                let parts = parts
                    .map(|part| Step::Part(&space.planes[part.plane], part.place, part.seen))
                    .collect::<Vec<_>>();
                self.push(What::Space(scene, sight), place, visible.here);
                self.hold(at);
                self.steps.extend(parts);
            }
        }
    }

    /// Whatever is listed next stands in a node, and nothing paints a mask for
    /// it.
    fn hold(&mut self, at: usize) {
        self.steps.push(Step::End(at));
        self.steps.push(Step::Mask(at));
    }

    fn part(&mut self, plane: &'a Plane, place: Place, seen: Bounds) {
        // Glass near the edge of what is seen shows what stands beyond.
        let seen = glass_reach(plane.items.iter(), place).around(seen);
        let at = self.nodes.len();
        self.push(What::Part, place, seen);
        self.hold(at);
        if !seen.is_empty() {
            let around = Around {
                place,
                seen: Seen {
                    here: seen,
                    anywhere: seen,
                    plain: None,
                },
                end: None,
                on_part: true,
            };
            self.steps.push(Step::Things(plane.items.iter(), around));
        }
    }
}

/// How far all glass in a scene looks, added up, because glass can show other
/// glass.
fn glass_reach(items: Iter<'_>, place: Place) -> Growth {
    let mut reach = Growth::default();
    let mut lists = vec![(items, place)];
    while let Some((mut things, holder)) = lists.pop() {
        let Some(thing) = things.next() else {
            continue;
        };
        lists.push((things, holder));
        if let Kind::Group(group) = &thing.item.kind {
            let place = holder.after(&thing.item.place);
            if let Some(behind) = &group.behind {
                reach = reach.then(Spread::new(behind.sigma, &place).reach());
            }
            lists.push((thing.inside, place));
            lists.push((thing.mask, place));
        }
    }
    reach
}
