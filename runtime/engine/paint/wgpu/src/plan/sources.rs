//! What each still is made of.
use super::{
    Coat, Form, Planes, Source, Step, fits,
    images::{On, SOLID, Todo, coat},
    nodes::{Glass, HALVINGS, List, Node, What, cut, filled},
    stills::{Name, Planner, Role},
};
use crate::{
    effects,
    lens::{Flat, Sight},
    pixels::{Area, Block, ToPixels},
    soften::{self, Softening, Spread},
};
use nothing_picture::{Blend, Effect, Ink};
use std::cmp::Reverse;

/// A still that is made.
pub(super) struct Here<'a> {
    pub(super) still: usize,
    pub(super) name: Name<'a>,
    /// All that is needed of it.
    pub(super) shown: Block,
    /// The first node on the image that shows it.
    pub(super) from: usize,
    /// The still that asked for it first.
    pub(super) by: usize,
}

/// What is painted to soften it.
struct Soft<'a> {
    name: Name<'a>,
    looks: Block,
    softening: Softening,
}

impl<'a> Planner<'a, '_> {
    pub(super) fn source(&mut self, here: &Here<'a>) -> Source<'a> {
        let Name {
            list, node, role, ..
        } = here.name;
        if here.shown.is_empty() {
            // Nothing is seen of it, but something reads it.
            return Source::Painted(self.painted(here, node, |_| Vec::new()));
        }
        match role {
            Role::Behind => self.behind(here),
            Role::Edge => self.edge(here),
            Role::Below => {
                let on = On::new(list, here.shown, here.from);
                Source::Painted(self.image_below(here.still, &on, node, None))
            }
            Role::After(Reverse(0)) => Source::Painted(self.inside_of(here)),
            Role::After(Reverse(count)) => self.after(here, count),
            Role::Alone => self.alone(here),
            Role::Caster => {
                let What::BoxShadow {
                    caster: Some(caster),
                    ..
                } = &list.node(node).what
                else {
                    unreachable!("nothing else casts the shadow of a box");
                };
                let form = Form::Shape(caster, shade(list.node(node)));
                Source::Painted(self.painted(here, node, |on| {
                    let white = on.draw(form, Coat::Color(SOLID), Blend::Normal);
                    vec![Todo::Step(Step::Draw(white))]
                }))
            }
            Role::Tone => match list.node(node) {
                Node {
                    what:
                        What::Shape {
                            mark: Some(mark), ..
                        },
                    place,
                    ..
                } => Source::Tone(mark, *place),
                _ => unreachable!("only brushes leave marks"),
            },
        }
    }

    /// Start an image for all that is needed of a still.
    fn painted(
        &mut self,
        here: &Here<'a>,
        from: usize,
        todo: impl FnOnce(On<'a>) -> Vec<Todo<'a>>,
    ) -> usize {
        let on = On::new(here.name.list, here.shown, from);
        self.image(here.still, &on, todo(on))
    }

    /// Paint what stands in a node.
    fn inside_of(&mut self, here: &Here<'a>) -> usize {
        let Name { list, node, .. } = here.name;
        let end = list.node(node).mask;
        self.painted(here, node + 1, |on| vec![Todo::Nodes(node + 1, end, on)])
    }

    /// The things that paint only themselves.
    fn alone(&mut self, here: &Here<'a>) -> Source<'a> {
        let Name { list, node: at, .. } = here.name;
        let node = list.node(at);
        match &node.what {
            What::Shape { inks, .. } => Source::Piled(self.pile(here, inks, node.place)),
            What::BoxShadow {
                shadow,
                caster: Some(caster),
                ..
            } => {
                let softening = Softening::of_blur(shadow.shadow.sigma, &node.place);
                self.softened(here, Role::Caster, softening, |list| {
                    shade(list.node(at)).area(&cut(caster).bounds)
                })
            }
            What::Footage(pixels) => Source::Footage(pixels, node.place),
            What::Space(scene, sight) => Source::Seen {
                background: scene.background,
                sight,
                parts: self.parts(here),
            },
            What::Part => Source::Painted(self.inside_of(here)),
            _ => unreachable!("others aren't painted by themselves"),
        }
    }

    /// Lay several inks on each other, before their shape cuts them.
    fn pile(&mut self, here: &Here<'a>, inks: &'a [Ink], place: ToPixels) -> usize {
        self.painted(here, here.name.node, |on| {
            let coats = inks.iter().enumerate().map(|(above, ink)| {
                let blend = if above == 0 { Blend::Normal } else { ink.blend };
                Todo::Step(Step::Draw(on.draw(Form::All, coat(ink, place), blend)))
            });
            coats.collect()
        })
    }

    /// Paint each part of a plane that has something on it, as if one stood
    /// right in front of it.
    fn parts(&mut self, here: &Here<'a>) -> Vec<Flat<'a>> {
        let Name { list, node, .. } = here.name;
        // They have pixels of their own, however the picture is moved.
        let list = self.nodes.halved(list.halved);
        let sight_in = |list: List<'a>| match &list.node(node).what {
            What::Space(_, sight) => sight,
            _ => unreachable!("only a scene in space has parts"),
        };
        let end = list.node(node).mask;
        let next = |&at: &usize| Some(list.node(at).next).filter(|&next| next < end);
        let first = Some(node + 1).filter(|&first| first < end);
        let nodes: Vec<_> = std::iter::successors(first, next).collect();
        let met = |list: List<'a>, number: usize| {
            // More can stand there, but only glass reads that.
            let seen = sight_in(list).parts[number].seen;
            list.node(nodes[number]).area.within(seen)
        };
        let areas: Vec<_> = (0..nodes.len()).map(|number| met(list, number)).collect();
        let small = match self.room.planes {
            Planes::Small => self.together(list, sight_in(list), &areas),
            Planes::Fine | Planes::Plain => vec![[0; 2]; areas.len()],
        };
        let parts = small.into_iter().enumerate().map(|(number, times)| {
            let list = self.smaller(list, times);
            let part = &sight_in(list).parts[number];
            let halved = self.spared(list, sight_in(list), number);
            let list = self.smaller(list, [halved; 2]);
            let all = Block::around(met(list, number));
            let name = Name {
                // Several pixels of it fall together on one that shows them.
                rough: true,
                ..Name::new(list, nodes[number], Role::Alone)
            };
            let still = (!all.is_empty()).then(|| self.worked_on(here, name, all));
            Flat {
                part,
                still,
                halved,
            }
        });
        parts.collect()
    }

    /// What so many effects leave of a group.
    fn after(&mut self, here: &Here<'a>, count: usize) -> Source<'a> {
        let Name { list, node: at, .. } = here.name;
        let What::Together(group) = &list.node(at).what else {
            unreachable!("only groups have effects");
        };
        let (before, effect) = (&group.effects()[..count - 1], &group.effects()[count - 1]);
        // Where the ones before it can leave something.
        let there = |list: List<'a>| {
            let node = list.node(at);
            let leaves = |area, effect| effects::leaves(area, effect, &node.place);
            before.iter().fold(node.inside, leaves)
        };
        let place = &list.node(at).place;
        let (shadow, inner) = match effect {
            Effect::Blur { sigma } => {
                let softening = Softening::of_blur(*sigma, place);
                return self.softened(here, Role::after(count - 1), softening, there);
            }
            Effect::DropShadow(shadow) => (shadow, false),
            Effect::InnerShadow(shadow) => (shadow, true),
        };
        let role = Role::after(count - 1);
        let sharp = Block::around(here.shown.area().within(there(list)));
        let softening = Softening::of_shadow(shadow, place);
        let caster = match self.crisp(here, count, softening, there) {
            Some(caster) => caster,
            None => self.soft(here, role, softening, there, Some(sharp)),
        };
        Source::Shaded {
            still: self.worked_on(here, Name::new(list, at, role), sharp),
            caster: self.worked_on(here, caster.name, caster.looks),
            softening: caster.softening,
            shadow,
            inner,
        }
    }

    /// Soften another still of the same node, and nothing else.
    fn softened(
        &mut self,
        here: &Here<'a>,
        role: Role,
        softening: Softening,
        there: impl Fn(List<'a>) -> Area,
    ) -> Source<'a> {
        let soft = self.soft(here, role, softening, there, None);
        Source::Softened {
            still: self.worked_on(here, soft.name, soft.looks),
            softening: soft.softening,
        }
    }

    /// What glass shows of all that is below it.
    fn behind(&mut self, here: &Here<'a>) -> Source<'a> {
        let Name { list, node: at, .. } = here.name;
        let glass_on = |list: List<'a>| glass(list.node(at));
        let (place, glass) = (&list.node(at).place, glass_on(list));
        let has_edge = (glass.within.as_ref()).is_some_and(|shape| filled(shape, place).is_none());
        let Soft {
            name: below,
            looks,
            softening,
        } = self.soft(
            here,
            Role::Below,
            Softening::of_glass(glass.sigma, place, glass.end.as_ref()),
            |list| (glass_on(list).end).map_or(Area::EVERYWHERE, |end| end.there()),
            has_edge.then_some(here.shown),
        );
        let end = glass_on(below.list).end;
        let edge = Name::new(list, at, Role::Edge);
        let (below, edge) = if !has_edge {
            (self.worked_on(here, below, looks), None)
        } else if !below.rough && below.list.is_like(&list) {
            // One image has all that both need.
            let both = self.worked_on(here, edge, looks.with(here.shown));
            (both, Some(both))
        } else {
            let below = self.worked_on(here, below, looks);
            (below, Some(self.worked_on(here, edge, here.shown)))
        };
        Source::Behind {
            below,
            softening,
            end,
            edge,
        }
    }

    /// What is below glass that ends within pixels. Along its edge, sharp and
    /// softened mix as light. So how much of each pixel it covers has to be
    /// known, and that is painted beneath.
    fn edge(&mut self, here: &Here<'a>) -> Source<'a> {
        let Name { list, node: at, .. } = here.name;
        let node = list.node(at);
        let shown = self.plan.stills[here.by].block;
        let beneath = soften::beneath(here.shown, shown);
        let by = [0, 1].map(|axis| f64::from(beneath.min[axis] - shown.min[axis]));
        let shape = glass(node).within.as_ref();
        let edge = shape.map(|shape| (Form::Shape(shape, node.place.moved(by)), beneath));
        let on = On::new(list, here.shown, here.from);
        Source::Painted(self.image_below(here.still, &on, at, edge))
    }

    /// Choose how something is painted whose shadow is no softer than itself.
    /// So it is painted where that falls, apart from whole pixels. `None` if
    /// nobody can tell the difference, or if it takes too many images or too
    /// much room.
    fn crisp(
        &self,
        here: &Here<'a>,
        count: usize,
        softening: Softening,
        there: impl Fn(List<'a>) -> Area,
    ) -> Option<Soft<'a>> {
        let Name { list, node: at, .. } = here.name;
        let What::Together(group) = &list.node(at).what else {
            return None;
        };
        let place = &list.node(at).place;
        let hides = |effect: &Effect| match effect {
            Effect::Blur { sigma } => !Spread::new(*sigma, place).is_fine(),
            _ => false,
        };
        let is_soft = !softening.spread.is_fine();
        if is_soft || list.halved != [0; 2] || group.effects()[..count - 1].iter().any(hides) {
            return None;
        }
        let falls = falls_together(group.effects(), count - 1, place);
        let (list, by) = self.nodes.nudged(list, at, falls)?;
        let softening = Softening { by, ..softening };
        let looks = Block::around(softening.looks(here.shown).area().within(there(list)));
        // What is sharp to its sides can still go on forever.
        fits(looks.size.map(f64::from), self.room.pixels).then(|| Soft {
            name: Name::new(list, at, Role::after(count - 1)),
            looks,
            softening,
        })
    }

    /// Choose how something of the same node is painted that is softened.
    /// `there` tells where it can be, for an image of any size, and `sharp` what
    /// is needed of it without any softening.
    fn soft(
        &self,
        here: &Here<'a>,
        role: Role,
        mut softening: Softening,
        there: impl Fn(List<'a>) -> Area,
        sharp: Option<Block>,
    ) -> Soft<'a> {
        let Name { mut list, node, .. } = here.name;
        softening.spread = softening.spread.on(list.halved);
        if !softening.spread.is_fine() {
            // It hides where between pixels it falls. So nothing is painted
            // only for an image that is moved by a part of one.
            let nudge = list.nudge.by();
            softening.by = [0, 1].map(|axis| softening.by[axis] + nudge[axis]);
            list = self.nodes.halved(list.halved);
        }
        let sharp = sharp.filter(|_| list.is_like(&here.name.list));
        let most = Block::around(list.node(node).seen).with(here.shown);
        let mut all = softening.looks(most).area();
        let mut hides = self.room.hides(softening.spread.halvings());
        let end = match role {
            Role::Below => glass(list.node(node)).end,
            _ => None,
        };
        match end.filter(|end| !end.goes_on_evenly()) {
            // Works fill all of it, also past the end. The first one halves it.
            Some(end) => {
                all = ToPixels::halving([1; 2]).area_of(&all);
                hides = hides.map(|times| times.min(end.halvings()));
            }
            None => all = there(list).within(all),
        }
        let painted = self.halvings(list, hides, &all, self.room.each);
        let list = self.smaller(list, painted);
        let softening = Softening {
            painted,
            ..softening
        };
        let looks = Block::around(softening.looks(here.shown).area().within(there(list)));

        // Works leave the same pixels anyway.
        let is_painted = matches!(role, Role::After(Reverse(0)) | Role::Below | Role::Caster);
        let is_apart = sharp.is_none_or(|sharp| {
            // Painting all of it in every pass can take less than painting some
            // of it once more.
            let more = looks.with(sharp).count() - sharp.count();
            painted != [0; 2] || more * 4 > looks.count()
        });
        let rough = is_painted && is_apart && softening.spread.is_wide();
        Soft {
            name: Name {
                rough,
                ..Name::new(list, node, role)
            },
            looks,
            softening,
        }
    }

    /// The nodes for images that are halved more often.
    fn smaller(&self, list: List<'a>, times: [u32; 2]) -> List<'a> {
        if times == [0; 2] {
            return list;
        }
        let halved = [0, 1].map(|axis| list.halved[axis] + times[axis]);
        self.nodes.halved(halved)
    }

    /// How often each part of the planes in a scene is halved. If all of them
    /// take too much together, the largest ones get smaller first.
    fn together(&self, list: List<'_>, sight: &Sight<'_>, parts: &[Area]) -> Vec<[u32; 2]> {
        let mut each = self.room.each;
        loop {
            let halvings = parts.iter().enumerate().map(|(number, all)| {
                // The rays read whole pixels then.
                let hides = [sight.hides(number, self.quality); 2];
                self.halvings(list, hides, all, each)
            });
            let halvings: Vec<_> = halvings.collect();
            let pixels = parts.iter().zip(&halvings).map(|(all, &times)| {
                let [width, height] = sides(all, times);
                width * height
            });
            if each == 0 || pixels.sum::<f64>() <= self.room.together() {
                return halvings;
            }
            each /= 2;
        }
    }

    /// How often the image of a part is halved because no ray would read its
    /// single pixels. One for each of the picture is enough then.
    fn spared(&mut self, list: List<'_>, sight: &Sight<'_>, number: usize) -> u32 {
        let can = list.halved.iter().all(|&times| times < HALVINGS);
        let can = can && sight.spares(number, self.quality);
        let halved = u32::from(can && self.room.planes != Planes::Fine);
        let is_smallest = self.room.planes == Planes::Small;
        self.plan.saves |= !is_smallest && sight.hides(number, self.quality) > halved;
        halved
    }

    /// How often something is halved that would take more than `each` pixels.
    /// `hides` tells how often that can be without being seen.
    fn halvings(&self, list: List<'_>, hides: [u32; 2], all: &Area, each: u64) -> [u32; 2] {
        let most = [0, 1].map(|axis| hides[axis].min(HALVINGS - list.halved[axis]));
        let mut halvings = [0; 2];
        loop {
            let sides = sides(all, halvings);
            let longer = usize::from(sides[1] > sides[0]);
            let mut next = [longer, 1 - longer].into_iter();
            match next.find(|&axis| halvings[axis] < most[axis]) {
                Some(axis) if !fits(sides, each) => halvings[axis] += 1,
                _ => return halvings,
            }
        }
    }
}

/// How many pixels an area has across and down once it is halved so often.
fn sides(all: &Area, halvings: [u32; 2]) -> [f64; 2] {
    [0, 1].map(|axis| {
        let side = (all.max[axis] - all.min[axis]).max(0.);
        side / f64::from(1_u32 << halvings[axis])
    })
}

/// Where the shadow of a box falls.
fn shade(node: &Node<'_>) -> ToPixels {
    let What::BoxShadow { shadow, .. } = &node.what else {
        unreachable!("nothing else casts the shadow of a box");
    };
    node.place.moved(soften::falls(&shadow.shadow, &node.place))
}

/// How far the shadow of one of some effects falls. More than two that are as
/// sharp as what casts them all fall on quarters of a pixel, so that a few
/// images are enough for shadows of shadows of shadows. The first ones together
/// still fall as far as they should.
fn falls_together(effects: &[Effect], number: usize, place: &ToPixels) -> [f64; 2] {
    let falls = effects.iter().map(|effect| match effect {
        Effect::DropShadow(shadow) | Effect::InnerShadow(shadow)
            if Spread::new(shadow.sigma, place).is_fine() =>
        {
            Some(soften::falls(shadow, place))
        }
        _ => None,
    });
    let falls: Vec<_> = falls.collect();
    if falls.iter().flatten().count() <= 2 {
        return falls[number].unwrap_or_default();
    }
    let ends = [number, number + 1].map(|end| {
        [0, 1].map(|axis| {
            let sum: f64 = falls[..end].iter().flatten().map(|by| by[axis]).sum();
            (sum * 4.).round() / 4.
        })
    });
    [0, 1].map(|axis| ends[1][axis] - ends[0][axis])
}

fn glass<'n>(node: &'n Node<'_>) -> &'n Glass {
    match &node.what {
        What::Together(group) => group.glass.as_ref(),
        _ => None,
    }
    .expect("only glass shows what is below")
}
