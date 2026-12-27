//! What an author's shader reads.
//!
//! It can ask for any point, and nobody knows which ones before it runs. So it
//! gets all that there is. Around what the picture shows, that is as fine as the
//! picture. What lies farther away can be coarser.
use super::{
    Finds, Source, fits,
    nodes::{HALVINGS, List, What},
    sources::Here,
    stills::{Name, Planner, Role},
    study::Study,
};
use crate::{
    effects,
    look::{Input, Looked},
    pixels::{ALL, Block, halving, snapped},
    sheet::LONGEST,
};
use nothing_picture::{Bounds, Effect, Look, Place, Within};

/// So far around what is shown everything is fine if there is room, compared
/// with its longer side, and at least so many pixels.
const WIDE: f64 = 1. / 16.;
const WIDER: f64 = 32.;

/// Otherwise it is so many. The fine part ends softly in there, see `FADE` in
/// `look.wgsl`.
const LEAST: f64 = 10.;

/// It isn't worth it to divide fewer pixels.
const FEW: u64 = 256 * 256;

/// If all that there is has at most so many times the pixels of the fine part,
/// everything is fine. That takes at most twice as long as both parts would.
const MANY: u64 = 4;

/// All that a look reads.
struct Parts<'a> {
    /// What is as fine as the picture.
    fine: Block,
    /// If that isn't all: everything, on an image that is smaller, and the way
    /// there from the pixels of the fine one.
    coarse: Option<(List<'a>, Block, Place)>,
}

/// Where it finds them.
type Inputs = (Input, Option<(Input, Place)>);

impl<'a> Planner<'a, '_> {
    /// Ask an author's shader, which is one of the steps of a group. `count` of
    /// them are done then, and `shows` tells what an area shows of all that the
    /// ones before it can leave.
    pub(super) fn looked(
        &mut self,
        here: &Here<'a>,
        (look, count): (&'a Look, usize),
        shows: impl Fn(List<'a>, Bounds) -> Bounds,
    ) -> Source<'a> {
        let Name {
            list,
            node: at,
            rough,
            ..
        } = here.name;
        let node = list.node(at);
        let What::Together(group) = &node.what else {
            unreachable!("only groups have effects");
        };
        let rough = rough || group.on_part;
        let end = node.frame().map(|(_, end)| end);
        let boxes = [look.around(), look.within()].map(|within| match within {
            Within::Nowhere => None,
            Within::Box(bounds) => Some(bounds),
            Within::Everywhere => end.map(|end| end.area),
        });
        let ([Some(bounds), Some(within)], Some(back)) = (boxes, node.place.back()) else {
            // There is no place for it, or only a line.
            return Source::Painted(self.painted(here, at, |_| Vec::new()));
        };

        // What the picture shows of it, with all that later steps need for that.
        // Another shader has a fine part of its own, with some pixels around it.
        let later = group.effects[count..].iter().rev();
        let picture = later.fold(group.shows, |area, effect| match effect {
            Effect::Look(_) => area.wider(LEAST),
            _ => effects::needs(area, effect, &node.place),
        });
        let all = |list: List<'a>| {
            let far = halving(list.halved).around(&ALL);
            let all = shows(list, far);
            // What fills the widest frame goes on past it only because numbers
            // round, and no texture has room for that.
            let is_too_long = Block::around(all).size.iter().any(|&side| side > LONGEST);
            if is_too_long { snapped(all) } else { all }
        };
        let there = all(list);
        let room = self.room.pixels;
        let has_room = |block: &Block| fits(block.size.map(f64::from), room);
        let shown = here.shown.area();

        // Little of it is painted again in each window.
        let fine = near(&shown.with(picture), &there, has_room);
        let can = !group.on_part && fine.is_none_or(|fine| self.room.is_much(fine.count()));
        let ahead = (can && (self.room.ahead || fine.is_none()))
            .then(|| ample(&picture, &shown, &there))
            .flatten()
            .map(|fine| self.parts_of(list, &all, fine, (rough, None)))
            .and_then(|parts| self.ahead(list, (at, count), &parts));
        let (fine, coarse) = ahead.unwrap_or_else(|| {
            let least = near(&shown, &there, has_room);
            let least = least.unwrap_or_else(|| around(&shown, LEAST, &there));
            let (fine, much) = match fine.filter(|_| self.room.looks == Finds::Whole) {
                Some(fine) => {
                    let saves = &mut self.plan.saves;
                    saves.studies |= can && !self.room.ahead;
                    saves.looks += fine.count().saturating_sub(least.count());
                    (fine, None)
                }
                // The same for all windows. What it is made of can need more: a
                // plane has four pixels for each that shows it.
                None => (least, Some(room / 4)),
            };
            let Parts { fine, coarse } = self.parts_of(list, &all, fine, (rough, much));
            let mut still = |list, block| {
                let name = Name::new(list, at, Role::after(count - 1));
                Input::Still(self.worked_on(here, name, block))
            };
            let coarse = coarse.map(|(list, block, to)| (still(list, block), to));
            (still(list, fine), coarse)
        });
        Source::Look(Looked {
            look,
            place: node.place,
            back,
            bounds,
            within,
            end,
            fine,
            coarse,
            all: Block::around(there),
            rough,
        })
    }

    /// All that a look reads, if at least this is fine. The rest takes `much`
    /// pixels, or as many as the fine part. `all` tells what there is on an image.
    fn parts_of(
        &self,
        list: List<'a>,
        all: &impl Fn(List<'a>) -> Bounds,
        fine: Block,
        (rough, much): (bool, Option<u64>),
    ) -> Parts<'a> {
        let room = self.room.pixels;
        let has_room = |block: &Block| fits(block.size.map(f64::from), room);
        let there = all(list);
        let whole = Block::around(there);
        let few = fine.count().max(FEW).min(room);
        // Nobody can tell the pixels of a rough image apart, so what is coarser
        // does as well there. And where room is short, less is better.
        let many = if rough || much.is_some() { 1 } else { MANY };
        if fine == whole || whole.count() <= many * few && has_room(&whole) {
            return Parts {
                fine: whole,
                coarse: None,
            };
        }
        let halved = |much| {
            let times = self.halvings(list, [HALVINGS; 2], &there, much);
            let smaller = self.smaller(list, times);
            (times, smaller, Block::around(all(smaller)))
        };
        // It can get a bit larger because its pixels are whole.
        let much = much.unwrap_or(few);
        let (times, smaller, block) = Some(halved(much))
            .filter(|(.., block)| has_room(block))
            .unwrap_or_else(|| halved(much / 2));
        let not_moved = Place::HERE.moved(list.nudge.by().map(|by| -by));
        let to = halving(times).after(&not_moved);
        Parts {
            fine,
            coarse: Some((smaller, block, to)),
        }
    }

    /// Find these parts in studies. `None` if there is no room for them. `step`
    /// tells which group it is, and how many of its steps are done after the
    /// look.
    fn ahead(&mut self, list: List<'a>, step: (usize, usize), parts: &Parts<'a>) -> Option<Inputs> {
        let fine = self.nodes.study(list, step, parts.fine);
        let coarse = parts.coarse.as_ref();
        let coarse = coarse.map(|(list, block, to)| (self.nodes.study(*list, step, *block), to));
        let new = [Some(&fine), coarse.as_ref().map(|(study, _)| study)];
        let new = new.into_iter().flatten();
        let new = new.filter(|study| self.find(study).is_none());
        let takes = |studies: &mut dyn Iterator<Item = &Study<'_>>| -> u64 {
            studies.map(Study::bytes).sum()
        };
        if takes(&mut new.chain(&self.missing)) > self.room.studies {
            return None;
        }
        let mut input = |study| {
            let found = self.find(&study);
            Input::Study(found.unwrap_or_else(|| {
                self.missing.push(study);
                self.studies.len() + self.missing.len() - 1
            }))
        };
        Some((input(fine), coarse.map(|(study, to)| (input(study), *to))))
    }

    /// The number of a study that has all of this one.
    fn find(&self, study: &Study<'_>) -> Option<usize> {
        let mut known = self.studies.iter().chain(&self.missing);
        known.position(|other| other.has(study))
    }
}

/// An area with so many pixels around it, as far as there is something.
fn around(area: &Bounds, by: f64, all: &Bounds) -> Block {
    Block::around(area.wider(by).within(*all))
}

/// So many pixels around it are fine if there is room.
fn wide(area: &Bounds) -> (f64, f64) {
    let [width, height] = [0, 1].map(|axis| area.max[axis] - area.min[axis]);
    let longer = width.max(height);
    (longer, (longer * WIDE).max(WIDER))
}

/// The same with some pixels, or with as few as it needs if there isn't room for
/// more.
fn near(area: &Bounds, all: &Bounds, has_room: impl Fn(&Block) -> bool) -> Option<Block> {
    let tries = [wide(area).1, LEAST].map(|by| around(area, by, all));
    tries.into_iter().find(has_room)
}

/// All that a picture shows, with as many pixels around it as a texture can have
/// at most. That is the same for all windows. `None` if one of them needs more.
fn ample(picture: &Bounds, shown: &Bounds, all: &Bounds) -> Option<Block> {
    let (longer, wide) = wide(picture);
    // Its pixels are whole, and it has a texture of its own.
    let most = (f64::from(LONGEST) - longer) / 2. - 1.;
    let block = around(picture, wide.min(most).max(LEAST), all);
    // Rounding makes hardly more of what is asked for.
    let is_all = block.with(around(shown, LEAST, all)) == block;
    let has_place = block.size.iter().all(|&side| side <= LONGEST);
    (is_all && has_place).then_some(block)
}
