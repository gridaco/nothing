//! What an author's shader reads.
//!
//! It can ask for any point, and nobody knows which ones before it runs. So it
//! gets all that there is. Around what the picture shows, that is as fine as the
//! picture. What lies farther away can be coarser.
use super::{
    Looks, Source, fits,
    nodes::{HALVINGS, List, What},
    sources::Here,
    stills::{Name, Planner, Role},
};
use crate::{
    effects,
    look::Looked,
    pixels::{Area, Block, ToPixels},
};
use nothing_picture::{Effect, Look};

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

impl<'a> Planner<'a, '_> {
    /// Ask an author's shader, which is one of the steps of a group. `count` of
    /// them are done then, and `shows` tells what an area shows of all that the
    /// ones before it can leave.
    pub(super) fn looked(
        &mut self,
        here: &Here<'a>,
        (look, count): (&'a Look, usize),
        shows: impl Fn(List<'a>, Area) -> Area,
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
        let within = match &end {
            Some(end) => Some(end.area),
            None => look.within().map(Area::from),
        };
        let (Some(within), Some(back)) = (within, node.place.back()) else {
            // There is no place for it, or only a line.
            return Source::Painted(self.painted(here, at, |_| Vec::new()));
        };

        // Another shader that follows has a fine part of its own, and that is
        // what it asks for here.
        let later = group.effects[count..].iter();
        let picture = later.fold(group.shows, |area, effect| match effect {
            Effect::Look(_) => area,
            _ => effects::needs(area, effect, &node.place),
        });
        let all = |list: List<'a>| {
            let far = ToPixels::halving(list.halved).area_of(&Area::ALL);
            shows(list, far)
        };
        let there = all(list);
        let whole = Block::around(there);
        let room = self.room.pixels;
        let has_room = |block: &Block| fits(block.size.map(f64::from), room);
        let shown = here.shown.area();
        let least = near(&[shown], &there, has_room);
        let (fine, much) = match self.room.looks {
            Looks::Whole => {
                let fine = near(&[shown.with(picture), shown], &there, has_room);
                self.plan.saves.looks |= fine.count() > least.count();
                (fine, 0)
            }
            // The same for all windows.
            Looks::Near => (least, room / 4),
        };
        let few = fine.count().max(FEW).min(room);
        // Nobody can tell the pixels of a rough image apart, so what is coarser
        // does as well there.
        let many = if rough { 1 } else { MANY };
        let is_all = whole.count() <= many * few && has_room(&whole);
        let much = few.max(much);

        let input = Role::after(count - 1);
        let coarse = (!is_all).then(|| {
            let halved = |much| {
                let times = self.halvings(list, [HALVINGS; 2], &there, much);
                let smaller = self.smaller(list, times);
                (times, smaller, Block::around(all(smaller)))
            };
            // Smaller windows don't make this one smaller, and it can get a bit
            // larger because its pixels are whole.
            let (times, smaller, block) = Some(halved(much))
                .filter(|(.., block)| has_room(block))
                .unwrap_or_else(|| halved(much / 2));
            let still = self.worked_on(here, Name::new(smaller, at, input), block);
            let not_moved = ToPixels::scaled([1.; 2]).moved(list.nudge.by().map(|by| -by));
            (still, ToPixels::halving(times).after(&not_moved))
        });
        let fine = if is_all { whole } else { fine };
        Source::Look(Looked {
            look,
            place: node.place,
            back,
            within,
            end,
            fine: self.worked_on(here, Name::new(list, at, input), fine),
            coarse,
            all: whole,
            rough,
        })
    }
}

/// The first of some areas that has room, with some pixels around it, and with as
/// few as it needs if there isn't room for more.
fn near(areas: &[Area], all: &Area, has_room: impl Fn(&Block) -> bool) -> Block {
    let with = |area: &Area, by: f64| Block::around(area.wider(by).within(*all));
    let tries = areas.iter().flat_map(|area| {
        let [width, height] = [0, 1].map(|axis| area.max[axis] - area.min[axis]);
        let wide = width.max(height) * WIDE;
        [wide.max(WIDER), LEAST].map(|by| with(area, by))
    });
    let tries: Vec<_> = tries.collect();
    let smallest = *tries.last().expect("there is an area");
    tries.into_iter().find(has_room).unwrap_or(smallest)
}
