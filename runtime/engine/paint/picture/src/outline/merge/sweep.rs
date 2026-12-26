//! Which strands lie on the edge of what is kept, and in which order.
//!
//! The plane is cut upright wherever a strand begins, ends or crosses another
//! one. Between two cuts the strands lie one below the other and never change
//! places. So one look at each slab, from the top to the bottom, tells what is
//! kept there. Then the edges of neighboring slabs are linked where they meet.
//! Whatever a rounding puts in the wrong place, every edge finds its next one.
use super::strand::{Level, Strand};
use std::cmp::Ordering;

/// Goes along a strand from one x to another. If the second one is less, it goes
/// to the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Run {
    pub(super) strand: usize,
    pub(super) from: f64,
    pub(super) to: f64,
}

impl Run {
    pub(super) fn turn(&mut self) {
        std::mem::swap(&mut self.from, &mut self.to);
    }
}

/// What two strands enclose between two cuts, the upper one first.
struct Span {
    slab: usize,
    strands: [usize; 2],
}

/// Where one of the two strands of a span ends: at the cut to the left of it or
/// at the one to the right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Corner {
    span: usize,
    is_lower: bool,
    is_right: bool,
}

/// Where an edge goes on when it meets others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Course {
    /// Along the same curve, so that it stays whole. What is kept can lie to its
    /// right before it crosses another one, and to its left afterwards.
    Straight,
    /// So that what is kept lies to its right all the way.
    Around,
}

pub(super) struct Sweep<'a> {
    strands: &'a [Strand],
    /// The curve that follows each one in its contour.
    next: &'a [usize],
    /// Nothing smaller than this counts.
    tiny: f64,
    cuts: Vec<f64>,
    /// Between which cuts each strand lies.
    slabs: Vec<[usize; 2]>,
    spans: Vec<Span>,
    /// The first span of each slab, and how many there are at the end.
    firsts: Vec<usize>,
}

impl<'a> Sweep<'a> {
    /// `keep` hears of each strand from the top to the bottom and says whether
    /// what lies below it is kept. It hears `None` before each slab.
    pub(super) fn new(
        strands: &'a [Strand],
        next: &'a [usize],
        tiny: f64,
        mut keep: impl FnMut(Option<usize>) -> bool,
    ) -> Self {
        let mut starting: Vec<usize> = (0..strands.len()).collect();
        let start = |strand: usize| strands[strand].ends()[0];
        starting.sort_by(|a, b| start(*a).total_cmp(&start(*b)));
        let cuts = cuts(strands, &starting, tiny);
        let cut = |x: f64| cuts.partition_point(|cut| *cut <= x) - 1;
        let mut sweep = Self {
            strands,
            next,
            tiny,
            slabs: (strands.iter().map(|strand| strand.ends().map(cut))).collect(),
            spans: Vec::new(),
            firsts: vec![0],
            cuts,
        };
        let mut starting = starting.into_iter().peekable();
        let mut open: Vec<(usize, Level)> = Vec::new();
        for slab in 1..sweep.cuts.len() {
            let slab = slab - 1;
            let middle = (sweep.cuts[slab] + sweep.cuts[slab + 1]) / 2.;
            open.retain(|(strand, _)| sweep.slabs[*strand][1] > slab);
            while let Some(strand) = starting.next_if(|strand| sweep.slabs[*strand][0] <= slab) {
                if sweep.slabs[strand][1] > slab {
                    open.push((strand, Level::default()));
                }
            }
            for (strand, level) in &mut open {
                *level = strands[*strand].level(middle);
            }
            open.sort_by(|(_, a), (_, b)| a.height.total_cmp(&b.height));
            // Where some of them touch, one place doesn't tell which is above.
            for near in open.chunk_by_mut(|(_, a), (_, b)| a.gap(b) <= tiny) {
                if near.len() > 1 {
                    near.sort_by(|(a, _), (b, _)| sweep.order(slab, *a, *b));
                }
            }
            sweep.look(slab, &open, &mut keep);
        }
        sweep
    }

    /// Find what is kept in one slab.
    fn look(
        &mut self,
        slab: usize,
        open: &[(usize, Level)],
        keep: &mut impl FnMut(Option<usize>) -> bool,
    ) {
        // Where the edges of what is kept lie, from the top to the bottom. Two
        // that nothing can be told between enclose nothing.
        let mut edges: Vec<usize> = Vec::new();
        let mut is_kept = keep(None);
        for (place, (strand, _)) in open.iter().enumerate() {
            let was_kept = std::mem::replace(&mut is_kept, keep(Some(*strand)));
            if is_kept == was_kept {
                continue;
            }
            match edges.last() {
                Some(&last) if self.is_hair(slab, &open[last], &open[place]) => {
                    edges.pop();
                }
                _ => edges.push(place),
            }
        }
        for ends in edges.as_chunks::<2>().0 {
            let strands = ends.map(|place| self.first_along(slab, open, place));
            self.spans.push(Span { slab, strands });
        }
        self.firsts.push(self.spans.len());
    }

    /// Whether what lies between two strands is no wider than a rounding.
    fn is_hair(&self, slab: usize, upper: &(usize, Level), lower: &(usize, Level)) -> bool {
        // The middle says it for nearly all.
        upper.1.gap(&lower.1) <= self.tiny && self.is_along(slab, [upper.0, lower.0])
    }

    /// Where a strand is at some places of a slab.
    fn levels(&self, slab: usize, strand: usize) -> [Level; 5] {
        let [from, to] = [self.cuts[slab], self.cuts[slab + 1]];
        [0., 0.25, 0.5, 0.75, 1.]
            .map(|share| self.strands[strand].level(from + (to - from) * share))
    }

    /// Which of two strands is above in a slab, on the whole.
    fn order(&self, slab: usize, a: usize, b: usize) -> Ordering {
        let [a, b] = [a, b].map(|strand| {
            let heights = self.levels(slab, strand).map(|level| level.height);
            heights.iter().sum::<f64>()
        });
        a.total_cmp(&b)
    }

    /// Whether two strands can't be told apart in a slab.
    fn is_along(&self, slab: usize, strands: [usize; 2]) -> bool {
        let [a, b] = strands.map(|strand| self.levels(slab, strand));
        a.iter().zip(&b).all(|(a, b)| a.gap(b) <= self.tiny)
    }

    /// Of all strands that run along one, the one that was drawn first. So the
    /// edge doesn't jump from one shape to another where they share it.
    fn first_along(&self, slab: usize, open: &[(usize, Level)], place: usize) -> usize {
        let (above, below) = open.split_at(place);
        let here = &below[0];
        let is_along = |other: &&(usize, Level)| self.is_hair(slab, here, other);
        let above = above.iter().rev().take_while(is_along);
        let along = above.chain(below[1..].iter().take_while(is_along));
        along.map(|(strand, _)| *strand).fold(here.0, usize::min)
    }

    fn strand(&self, corner: Corner) -> usize {
        self.spans[corner.span].strands[usize::from(corner.is_lower)]
    }

    fn cut(&self, corner: Corner) -> usize {
        self.spans[corner.span].slab + usize::from(corner.is_right)
    }

    /// Whether one curve runs through two corners at a cut, or one curve and the
    /// next one of its contour.
    fn goes_on(&self, a: Corner, b: Corner) -> bool {
        if self.strand(a) == self.strand(b) {
            return a.is_right != b.is_right;
        }
        // Which curve ends there, and at which share. Others only pass.
        let ends = [a, b].map(|corner| {
            let side = usize::from(corner.is_right);
            let strand = self.strand(corner);
            let is_end = self.slabs[strand][side] == self.cut(corner);
            is_end.then(|| (self.strands[strand].of, self.strands[strand].shares[side]))
        });
        let [Some(a), Some(b)] = ends else {
            return false;
        };
        let follows =
            |a: (usize, f64), b: (usize, f64)| a.1 == 1. && b.1 == 0. && self.next[a.0] == b.0;
        a == b || follows(a, b) || follows(b, a)
    }

    /// The corner to which the edge runs on from each one, at the same cut.
    fn links(&self, course: Course) -> Vec<usize> {
        // What is kept stays on the same side of an edge if it leaves from one
        // corner and arrives at the other.
        let is_even =
            |a: &Corner, b: &Corner| course == Course::Straight || a.is_arrival() != b.is_arrival();
        let mut links = vec![usize::MAX; self.spans.len() * CORNERS];
        for cut in 0..self.cuts.len() {
            let mut corners: Vec<(f64, Corner)> = Vec::new();
            for (slab, is_right) in [(cut.checked_sub(1), true), (Some(cut), false)] {
                let ends =
                    slab.and_then(|slab| Some(self.firsts[slab]..*self.firsts.get(slab + 1)?));
                for span in ends.unwrap_or_default() {
                    for is_lower in [false, true] {
                        let corner = Corner {
                            span,
                            is_lower,
                            is_right,
                        };
                        let strand = &self.strands[self.strand(corner)];
                        corners.push((strand.level(self.cuts[cut]).height, corner));
                    }
                }
            }
            corners.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut link = |a: Corner, b: Corner| {
                links[a.number()] = b.number();
                links[b.number()] = a.number();
            };
            // On one side of the cut what lies between two corners is kept, and
            // on the other one it isn't. So the edge runs along the cut there.
            let mut waiting: Vec<Corner> = Vec::new();
            for point in corners.chunk_by(|a, b| b.0 - a.0 <= self.tiny) {
                let mut here: Vec<Corner> = point.iter().map(|(_, corner)| *corner).collect();
                // If it can, it goes straight on.
                let mut at = 0;
                while at < here.len() {
                    let next = (at + 1..here.len()).find(|next| {
                        is_even(&here[at], &here[*next]) && self.goes_on(here[at], here[*next])
                    });
                    if let Some(next) = next {
                        link(here.remove(next), here.remove(at));
                    } else {
                        at += 1;
                    }
                }
                waiting.retain(|start| {
                    let mut ends = (0..here.len()).filter(|end| is_even(start, &here[*end]));
                    let first = ends.next();
                    let same_side = first
                        .into_iter()
                        .chain(ends)
                        .find(|end| here[*end].is_right == start.is_right);
                    let end = same_side.or(first);
                    if let Some(end) = end {
                        link(*start, here.remove(end));
                    }
                    end.is_none()
                });
                while !here.is_empty() {
                    let start = here.remove(0);
                    match here.iter().position(|end| is_even(&start, end)) {
                        Some(end) => link(start, here.remove(end)),
                        None => waiting.push(start),
                    }
                }
            }
            // Only a rounding leaves any.
            for pair in waiting.as_chunks::<2>().0 {
                link(pair[0], pair[1]);
            }
        }
        links
    }

    /// The edges of what is kept. Each comes back to where it begins.
    pub(super) fn rings(&self, course: Course) -> Vec<Vec<Run>> {
        let links = self.links(course);
        let mut is_done = vec![false; links.len()];
        let mut rings = Vec::new();
        // One end of each strand is no arrival, so none is left out.
        let starts = (0..links.len())
            .filter(|corner| course == Course::Straight || !Corner::numbered(*corner).is_arrival());
        for first in starts {
            let mut ring: Vec<Run> = Vec::new();
            let mut leaves = first;
            while !is_done[leaves] {
                let from = Corner::numbered(leaves);
                let to = from.other_end();
                is_done[leaves] = true;
                is_done[to.number()] = true;
                go_on(
                    &mut ring,
                    Run {
                        strand: self.strand(from),
                        from: self.cuts[self.cut(from)],
                        to: self.cuts[self.cut(to)],
                    },
                );
                leaves = links[to.number()];
            }
            // It may begin in the middle of a run.
            if ring.len() > 1
                && let Some(last) = ring.pop()
                && !join(&last, &mut ring[0])
            {
                ring.push(last);
            }
            if !ring.is_empty() {
                rings.push(ring);
            }
        }
        rings
    }
}

/// How many corners a span has.
const CORNERS: usize = 4;

impl Corner {
    fn number(self) -> usize {
        self.span * CORNERS + usize::from(self.is_lower) * 2 + usize::from(self.is_right)
    }

    fn numbered(number: usize) -> Self {
        Self {
            span: number / CORNERS,
            is_lower: number % CORNERS >= 2,
            is_right: number % 2 == 1,
        }
    }

    /// Whether an edge gets there along the strand if it has what is kept to
    /// its right. The upper one runs to the right then, and the lower one back.
    fn is_arrival(self) -> bool {
        self.is_lower != self.is_right
    }

    /// The other end of the same strand.
    fn other_end(self) -> Self {
        Self {
            is_right: !self.is_right,
            ..self
        }
    }
}

fn go_on(ring: &mut Vec<Run>, next: Run) {
    if let Some(last) = ring.last_mut() {
        let mut both = next;
        if join(last, &mut both) {
            *last = both;
            return;
        }
    }
    ring.push(next);
}

/// Let a run begin where the one before it does, if that is on the same strand.
fn join(before: &Run, run: &mut Run) -> bool {
    let is_same = before.strand == run.strand
        && before.to == run.from
        && (before.from < before.to) == (run.from < run.to);
    if is_same {
        run.from = before.from;
    }
    is_same
}

/// Where the plane is cut, from left to right.
fn cuts(strands: &[Strand], starting: &[usize], tiny: f64) -> Vec<f64> {
    let mut cuts: Vec<f64> = strands.iter().flat_map(Strand::ends).collect();
    let mut open: Vec<&Strand> = Vec::new();
    for &number in starting {
        let strand = &strands[number];
        open.retain(|open| open.ends()[1] > strand.ends()[0]);
        for other in &open {
            other.crossings(strand, tiny, &mut cuts);
        }
        open.push(strand);
    }
    cuts.sort_by(f64::total_cmp);
    let mut last = f64::NEG_INFINITY;
    cuts.retain(|&cut| {
        let is_apart = cut - last > tiny;
        if is_apart {
            last = cut;
        }
        is_apart
    });
    cuts
}
