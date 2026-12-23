use crate::{
    Behind, Blend, Bounds, BoxShadow, Clip, Effect, Ink, Mark, Mask, Outline, Picture, Pixels,
    Place, Scene,
};
use std::sync::Arc;

/// What stands in a picture or a group, in painting order: the first is
/// painted first.
///
/// It is one flat list. A group is followed by what paints its mask and then
/// by what stands in it. Scenes nest thousands of groups, and a list can be
/// painted, compared and dropped without going as deep.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Items(Vec<Entry>);

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    item: Item,
    /// How many of the following entries paint the group's mask.
    mask: usize,
    /// How many entries after those stand in the group.
    inside: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Where it stands in the group, plane or scene that holds it.
    pub place: Place,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Drawing(Drawing),
    BoxShadow(BoxShadow),
    /// One frame of a video, one unit to a pixel. Colors blend between pixel
    /// centers.
    Footage(Pixels),
    Bent(Bent),
    Group(Group),
    /// A placed scene.
    Scene(Arc<Scene>),
    /// A placed scene that is painted by itself first and then laid here, so
    /// that nothing in it can soften or blend with what is outside. One of its
    /// scene units is one unit here.
    Picture(Arc<Picture>),
}

/// A shape with ink on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub shape: Shape,
    /// From the lowest coat up. Several coats are laid on each other first,
    /// and then the shape is cut out of them.
    pub inks: Vec<Ink>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// Everything inside an outline.
    Outline(Arc<Outline>),
    /// As much as a brush left.
    Mark(Mark),
}

/// A picture that is stretched and bent over triangles. Between the corners
/// of a triangle it is stretched evenly. Colors blend between pixel centers.
/// Where the sheet folds over itself the last triangle shows, also where it
/// is see-through.
#[derive(Clone, Debug, PartialEq)]
pub struct Bent {
    pub image: Pixels,
    pub grid: Arc<Grid>,
    /// Where each point of the grid is now, in the units of what holds the
    /// picture.
    pub points: Vec<[f64; 2]>,
}

impl Bent {
    /// The box around every point, also those of no triangle.
    pub fn bounds(&self) -> Bounds {
        let mut bounds = Bounds {
            min: [f32::MAX; 2],
            max: [f32::MIN; 2],
        };
        for point in &self.points {
            for (axis, &at) in point.iter().enumerate() {
                bounds.min[axis] = bounds.min[axis].min(at as f32);
                bounds.max[axis] = bounds.max[axis].max(at as f32);
            }
        }
        bounds
    }
}

/// How a picture is cut into triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// Where each point sits in the picture, in its pixels.
    pub rest: Vec<[f64; 2]>,
    /// Three points each, in painting order.
    pub triangles: Vec<[usize; 3]>,
}

/// Things that are faded, masked, softened or blended as one, or that only
/// stand together.
///
/// First the picture below is softened, if `behind` says so. Then what stands
/// in the group is painted: with a `blend` on a picture of its own, which goes
/// through the `effects` and is then laid on what is below, otherwise straight
/// on what is below. In the end the mask, the clip and the opacity, multiplied,
/// say how much of all this shows, instead of what was below before.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub blend: Option<Blend>,
    pub behind: Option<Behind>,
    /// First to last. Only a group with a blend has any.
    pub effects: Vec<Effect>,
    pub clip: Option<Clip>,
    pub mask: Option<Mask>,
    /// From 0 to 1. At 0 nothing of the group shows.
    pub opacity: f32,
}

impl Default for Group {
    /// Things that only stand together.
    fn default() -> Self {
        Self {
            blend: None,
            behind: None,
            effects: Vec::new(),
            clip: None,
            mask: None,
            opacity: 1.,
        }
    }
}

/// A group that is still being filled.
#[must_use]
pub struct OpenGroup(usize);

impl Items {
    /// Add something that holds nothing else.
    pub fn push(&mut self, place: Place, kind: Kind) {
        self.0.push(Entry {
            item: Item { place, kind },
            mask: 0,
            inside: 0,
        });
    }

    /// Start a group. What is added from now on stands in it, until `close`.
    pub fn open(&mut self) -> OpenGroup {
        let group = OpenGroup(self.0.len());
        self.push(Place::HERE, Kind::Group(Group::default()));
        group
    }

    /// Finish a group. `mask` paints its [`Mask::Painted`] and is empty for
    /// any other group.
    pub fn close(&mut self, OpenGroup(at): OpenGroup, place: Place, group: Group, mask: Self) {
        self.0[at] = Entry {
            item: Item {
                place,
                kind: Kind::Group(group),
            },
            mask: mask.0.len(),
            inside: self.0.len() - at - 1,
        };
        self.0.splice(at + 1..at + 1, mask.0);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Everything that stands here itself. What stands in a group is read
    /// from the group.
    pub fn iter(&self) -> Iter<'_> {
        Iter(&self.0)
    }
}

impl<'a> IntoIterator for &'a Items {
    type Item = Standing<'a>;
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

/// One thing in a list, with what stands in it.
#[derive(Clone, Debug)]
pub struct Standing<'a> {
    pub item: &'a Item,
    /// What paints a group's mask.
    pub mask: Iter<'a>,
    /// What stands in a group.
    pub inside: Iter<'a>,
}

#[derive(Clone, Debug)]
pub struct Iter<'a>(&'a [Entry]);

impl<'a> Iter<'a> {
    /// Everything that is left, with what stands in groups and what paints
    /// their masks.
    pub fn deep(&self) -> impl Iterator<Item = &'a Item> + use<'a> {
        self.0.iter().map(|entry| &entry.item)
    }
}

impl<'a> Iterator for Iter<'a> {
    type Item = Standing<'a>;

    fn next(&mut self) -> Option<Standing<'a>> {
        let (entry, rest) = self.0.split_first()?;
        let (mask, rest) = rest.split_at(entry.mask);
        let (inside, rest) = rest.split_at(entry.inside);
        self.0 = rest;
        Some(Standing {
            item: &entry.item,
            mask: Iter(mask),
            inside: Iter(inside),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, Fill, Reading};

    fn drawing(red: f32) -> Kind {
        let edge = Bounds {
            min: [0.; 2],
            max: [1.; 2],
        };
        Kind::Drawing(Drawing {
            shape: Shape::Outline(Arc::new(Outline::Ellipse(edge))),
            inks: vec![Ink {
                fill: Fill::Color(Color {
                    red,
                    green: 0.,
                    blue: 0.,
                    alpha: 1.,
                }),
                blend: Blend::Normal,
            }],
        })
    }

    /// Reads a list as nested text: a number for a drawing, `(mask|inside)`
    /// for a group.
    fn read(items: Iter<'_>) -> String {
        items
            .map(|thing| match &thing.item.kind {
                Kind::Drawing(drawing) => match &drawing.inks[0].fill {
                    Fill::Color(color) => color.red.to_string(),
                    _ => unreachable!("only colors are used here"),
                },
                _ => format!("({}|{})", read(thing.mask), read(thing.inside)),
            })
            .collect()
    }

    fn one(red: f32) -> Items {
        let mut items = Items::default();
        items.push(Place::HERE, drawing(red));
        items
    }

    #[test]
    fn a_group_is_read_with_its_mask_and_what_stands_in_it() {
        let painted = Group {
            mask: Some(Mask::Painted(Reading::Alpha)),
            ..Group::default()
        };
        let mut items = one(1.);
        let outer = items.open();
        items.push(Place::HERE, drawing(2.));
        let inner = items.open();
        items.push(Place::HERE, drawing(3.));
        // A mask can hold a group that has a mask itself.
        let mut mask = Items::default();
        let masked = mask.open();
        mask.push(Place::HERE, drawing(4.));
        mask.close(masked, Place::HERE, painted.clone(), one(5.));
        items.close(inner, Place::HERE, painted.clone(), mask);
        items.push(Place::HERE, drawing(6.));
        items.close(outer, Place::HERE, painted, one(7.));
        items.push(Place::HERE, drawing(8.));
        assert_eq!(read(items.iter()), "1(7|2((5|4)|3)6)8");
        let mut rest = items.iter();
        rest.next();
        assert_eq!(rest.deep().count(), 10);
    }

    #[test]
    fn deep_groups_need_no_deep_stack() {
        const DEPTH: usize = 200_000;
        let nest = || {
            let mut items = Items::default();
            let open: Vec<_> = (0..DEPTH).map(|_| items.open()).collect();
            items.push(Place::HERE, drawing(1.));
            for group in open.into_iter().rev() {
                items.close(group, Place::HERE, Group::default(), Items::default());
            }
            items
        };
        let items = nest();
        assert_eq!(items, nest());
        let mut depth = 0;
        let mut here = items.iter();
        while let Some(thing) = here.next() {
            if matches!(thing.item.kind, Kind::Group(_)) {
                depth += 1;
                here = thing.inside;
            }
        }
        assert_eq!(depth, DEPTH);
    }
}
