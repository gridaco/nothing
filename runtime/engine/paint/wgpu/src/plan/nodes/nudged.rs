//! Groups that are painted once more, moved by a part of a pixel.
//!
//! A shadow without any blur can fall between two pixels. If each of its pixels
//! took some of both, its edge would be softer than that of what casts it. So
//! that is painted again where the shadow falls, and all that is left to do is
//! to move it by whole pixels.
use super::{Change, Node, Nodes, Size, What, measured};
use std::{cell::OnceCell, iter::successors};

/// A group isn't painted in more ways than this. Shadows of shadows in many
/// groups that hold each other could ask for any number of them.
const WAYS: usize = 16;

/// A part of a pixel to the right and one down, in 256ths. The device places no
/// corner more exactly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Nudge([u8; 2]);

impl Nudge {
    const PARTS: f64 = 256.;

    /// The whole pixels of a move, and what is left of it.
    fn split(by: [f64; 2]) -> ([f64; 2], Self) {
        let parts = by.map(|by| (by * Self::PARTS).round());
        let whole = parts.map(|parts| parts.div_euclid(Self::PARTS));
        (
            whole,
            Self(parts.map(|parts| parts.rem_euclid(Self::PARTS) as u8)),
        )
    }

    /// In pixels.
    pub(crate) fn by(self) -> [f64; 2] {
        self.0.map(|parts| f64::from(parts) / Self::PARTS)
    }
}

/// The nodes of a group, nudged in one way.
pub(super) struct Way<'p> {
    nudge: Nudge,
    nodes: Vec<Node<'p>>,
    next: Ways<'p>,
}

/// All ways that somebody asked for, one after another.
pub(super) type Ways<'p> = OnceCell<Box<Way<'p>>>;

impl<'p> Nodes<'p> {
    /// A group as it has to be painted, so that it only has to be moved by
    /// whole pixels to be moved by so much on an image of this size. With the
    /// whole pixels. `None` if it is painted in too many ways already.
    pub(crate) fn nudged(
        &self,
        size: Size<'_>,
        group: usize,
        by: [f64; 2],
    ) -> Option<(Size<'_>, [f64; 2])> {
        let before = size.nudge.by();
        let (whole, nudge) = Nudge::split([0, 1].map(|axis| before[axis] + by[axis]));
        if nudge == Nudge::default() {
            return Some((self.whole(), whole));
        }
        let first = &self.nudged[group];
        let mut ways = successors(first.get(), |way| way.next.get());
        let found = ways.clone().find(|way| way.nudge == nudge);
        let way = match found {
            Some(way) => way,
            // It has one more, as it stands in the picture.
            None if ways.clone().count() + 1 >= WAYS => return None,
            None => {
                let end = ways.by_ref().last().map_or(first, |way| &way.next);
                end.get_or_init(|| Box::new(self.nudge(group, nudge)))
            }
        };
        let size = Size {
            halved: [0; 2],
            nudge,
            first: group,
            nodes: &way.nodes,
        };
        Some((size, whole))
    }

    fn nudge(&self, group: usize, nudge: Nudge) -> Way<'p> {
        let whole = self.sizes[0].get().map_or(&[][..], |nodes| nodes);
        let mut nodes = Vec::new();
        // The parts of planes have pixels of their own.
        let mut parts = 0..0;
        for (at, node) in whole.iter().enumerate().take(whole[group].next).skip(group) {
            let by = if parts.contains(&at) {
                [0.; 2]
            } else {
                nudge.by()
            };
            if let What::Space(..) = node.what
                && parts.is_empty()
            {
                parts = at + 1..node.next;
            }
            nodes.push(node.changed(Change::Moved(by)));
        }
        Way {
            nudge,
            nodes: measured(nodes, group),
            next: OnceCell::new(),
        }
    }
}
