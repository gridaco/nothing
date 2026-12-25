//! Which stills a picture takes, how large each of them is, and in which order
//! they are made.
//!
//! Whatever reads a still says how much of it is needed. So a still is made
//! once nothing can ask for more of it, and it is no larger than it has to be.
//! Parts of the same thing that are far from each other are stills of their
//! own, like a shadow's caster that stands outside of the picture.
use super::{
    Plan, Room, Source, Still,
    images::{Job, On, Todo},
    nodes::{List, Nodes, Nudge, What},
    sources::Here,
};
use crate::{
    average::Quality,
    pixels::{Area, Block},
};
use std::{cmp::Reverse, collections::BTreeMap};

/// What a still is for, of all that a node needs. A still never reads one of
/// the same node that comes before it here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Role {
    /// What glass shows of all that is below it.
    Behind,
    /// The same without any softening, for glass that has an edge.
    Edge,
    /// What is below glass, only to soften it.
    Below,
    /// What so many effects leave of the things in a group.
    After(Reverse<usize>),
    /// The node by itself, before anything cuts it or fades it.
    Alone,
    /// What casts the shadow of a box.
    Caster,
    /// How strong the ink of a brush is.
    Tone,
}

impl Role {
    pub(super) fn after(effects: usize) -> Self {
        Self::After(Reverse(effects))
    }

    /// Whether it shows what is painted before a node, and not the node.
    fn is_below(self) -> bool {
        matches!(self, Self::Behind | Self::Edge | Self::Below)
    }
}

/// Tells a still from all others.
#[derive(Clone, Copy)]
pub(super) struct Name<'a> {
    pub(super) list: List<'a>,
    pub(super) node: usize,
    pub(super) role: Role,
    /// Whether nobody can tell its pixels apart, see [`Still::rough`].
    pub(super) rough: bool,
}

impl<'a> Name<'a> {
    pub(super) fn new(list: List<'a>, node: usize, role: Role) -> Self {
        Self {
            list,
            node,
            role,
            rough: false,
        }
    }

    /// Whether it holds light, because only the next effect reads it.
    fn is_light(&self) -> bool {
        match (self.role, &self.list.node(self.node).what) {
            (Role::After(Reverse(count)), What::Together(group)) => {
                (1..group.effects.len()).contains(&count)
            }
            _ => false,
        }
    }
}

/// The same in an order in which all that read a still come before it. They
/// belong to the same node, to one that holds it, or to a later one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    /// The first node after all that it can show.
    end: Reverse<usize>,
    /// What glass shows ends where its own node starts.
    shows_node: bool,
    node: usize,
    role: Role,
    halved: [u32; 2],
    nudge: Nudge,
    rough: bool,
}

impl Key {
    fn new(name: &Name<'_>) -> Self {
        let &Name {
            list,
            node,
            role,
            rough,
        } = name;
        let shows_node = !role.is_below();
        let next = list.node(node).next;
        Self {
            end: Reverse(if shows_node { next } else { node }),
            shows_node,
            node,
            role,
            halved: list.halved,
            nudge: list.nudge,
            rough,
        }
    }
}

/// What is needed of a still.
struct Want<'a> {
    still: usize,
    name: Name<'a>,
    area: Area,
    /// The first node on the image that shows it.
    from: usize,
    /// The still that asked for it first.
    by: usize,
}

impl Want<'_> {
    /// Whether it should show another area too, for the still `by`. A piece only
    /// does so if both together have no more pixels than `piece`.
    fn takes(&self, by: usize, area: &Area, piece: Option<u64>) -> bool {
        let [one, other, both] = [self.area, *area, self.area.with(*area)].map(Block::around);
        let pixels = |block: Block| block.count() as f64;
        // The edge of a glass is painted beneath what the glass shows, for only
        // one of them.
        (self.name.role != Role::Edge || self.by == by)
            && pixels(both) <= 1.25 * (pixels(one) + pixels(other))
            && piece.is_none_or(|piece| both == one || both == other || both.count() <= piece)
    }
}

/// The stills that another one reads.
#[derive(Default)]
struct Reads {
    /// Its images show them.
    shown: Vec<usize>,
    /// Works make it out of them.
    worked_on: Vec<usize>,
    /// Whether it is only a piece of something that is too large, or there for
    /// one.
    is_piece: bool,
}

pub(super) struct Planner<'a, 'p> {
    pub(super) nodes: &'a Nodes<'p>,
    pub(super) quality: Quality,
    pub(super) room: Room,
    pub(super) plan: Plan<'a>,
    /// Images that were started.
    pub(super) waiting: Vec<Job<'a>>,
    /// Stills that aren't made yet. Those with the same key show different parts
    /// of the same.
    wanted: BTreeMap<Key, Vec<Want<'a>>>,
    /// The last one that was made. Nothing asks for those before it any more.
    last: Option<Key>,
    /// What each still reads.
    reads: Vec<Reads>,
}

/// Plan the part of a picture that lies in a window.
pub(super) fn plan<'a>(
    nodes: &'a Nodes<'_>,
    window: Block,
    quality: Quality,
    room: Room,
) -> Plan<'a> {
    let mut planner = Planner {
        nodes,
        quality,
        room,
        plan: Plan::default(),
        waiting: Vec::new(),
        wanted: BTreeMap::new(),
        last: None,
        reads: Vec::new(),
    };
    let list = nodes.whole();
    let picture = planner.number();
    let on = On::new(list, window, 0);
    let all = Todo::Nodes(0, list.end(), on);
    let image = planner.image(picture, &on, vec![all]);
    planner.finish(picture, window, Source::Painted(image));
    while let Some((key, wants)) = planner.wanted.pop_first() {
        planner.last = Some(key);
        for want in wants {
            let shown = Block::around(want.area);
            let source = planner.source(&Here {
                still: want.still,
                name: want.name,
                shown,
                from: want.from,
                by: want.by,
            });
            let still = &mut planner.plan.stills[want.still];
            still.light = want.name.is_light();
            still.rough = want.name.rough;
            planner.finish(want.still, shown, source);
        }
    }
    planner.count_rounds();
    planner.plan
}

impl<'a> Planner<'a, '_> {
    /// Number a still. What it is made of is found out later.
    fn number(&mut self) -> usize {
        self.reads.push(Reads::default());
        self.plan.stills.push(Still {
            block: Block::default(),
            source: Source::Painted(usize::MAX),
            light: false,
            rough: false,
            round: 0,
        });
        self.plan.stills.len() - 1
    }

    /// Note what a still is made of, and ask for all that its images show.
    fn finish(&mut self, still: usize, block: Block, source: Source<'a>) {
        let about = &mut self.plan.stills[still];
        about.block = block;
        about.source = source;
        self.plan.order.push(still);
        self.finish_images();
    }

    fn want(&mut self, by: usize, name: Name<'a>, area: Area, from: usize) -> usize {
        let key = Key::new(&name);
        debug_assert!(Some(key) > self.last, "{key:?} was made too early");
        let (reads, room) = (&mut self.reads, self.room.piece());
        let is_piece = reads[by].is_piece;
        let mut others = self.wanted.entry(key).or_default().iter_mut();
        let other = others.find(|want| {
            let piece = is_piece || reads[want.still].is_piece;
            want.takes(by, &area, piece.then_some(room))
        });
        if let Some(want) = other {
            want.area = want.area.with(area);
            reads[want.still].is_piece |= is_piece;
            return want.still;
        }
        let still = self.number();
        self.reads[still].is_piece = is_piece;
        let want = Want {
            still,
            name,
            area,
            from,
            by,
        };
        self.wanted.entry(key).or_default().push(want);
        still
    }

    /// Ask for a part of a still that the image of another one shows. `from` is
    /// the first node on that image.
    pub(super) fn shown(&mut self, by: usize, name: Name<'a>, area: Area, from: usize) -> usize {
        let still = self.want(by, name, area, from);
        self.reads[by].shown.push(still);
        still
    }

    /// Ask for some pixels of a still that works make another one of.
    pub(super) fn worked_on(&mut self, by: &Here<'a>, name: Name<'a>, block: Block) -> usize {
        let still = self.want(by.still, name, block.area(), by.from);
        self.reads[by.still].worked_on.push(still);
        still
    }

    /// The same for a piece of something that is too large for one still.
    pub(super) fn piece_of(&mut self, by: &Here<'a>, name: Name<'a>, block: Block) -> usize {
        let still = self.worked_on(by, name, block);
        self.reads[still].is_piece = true;
        still
    }

    /// Find out in which order stills have to be finished.
    fn count_rounds(&mut self) {
        let Plan { stills, order, .. } = &mut self.plan;
        order.reverse();
        for &still in order.iter() {
            let round = |other: &usize| stills[*other].round;
            let Reads {
                shown, worked_on, ..
            } = &self.reads[still];
            // Each round paints images first, and then does the works.
            let shown = shown.iter().map(|other| round(other) + 1);
            let round = shown.chain(worked_on.iter().map(round)).max();
            stills[still].round = round.unwrap_or(0);
        }
    }
}
