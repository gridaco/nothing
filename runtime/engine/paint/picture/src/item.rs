use crate::{
    Behind, Blend, Bounds, BoxShadow, Clip, Effect, ImageSource, Ink, Mark, Mask, Outline, Pixels,
    Place, Reading, Scene, Shared, extent,
};

/// What stands in a picture or a group, in painting order: the first is
/// painted first.
///
/// It is one flat list. A group is followed by what stands in it and then by
/// what paints its mask. Scenes nest thousands of groups, and a list can be
/// painted, compared and dropped without going as deep.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Items {
    entries: Vec<Entry>,
    /// Where the groups are that aren't closed yet, the outermost first.
    open: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    item: Item,
    /// How many of the following entries stand in the group.
    inside: usize,
    /// How many entries after those paint its mask.
    mask: usize,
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
    /// One frame of a video, one unit to a pixel. It ends at its edge. Where it
    /// shrinks, each pixel shows the average of all pixels of the frame that
    /// fall together on it.
    Footage(Pixels),
    Bent(Bent),
    Group(Group),
    /// Another scene that is placed here. One of its scene units is one unit
    /// here. What stands in it is put together first, like in a merged group,
    /// so nothing in it blends with what is outside or softens it.
    Scene(Shared<Scene>),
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
    Outline(Shared<Outline>),
    /// A pixel belongs to the shape if its center lies inside the outline.
    /// The sampling of the ink and any surrounding masks stays the same.
    Crisp(Shared<Outline>),
    /// As much as a brush left.
    Mark(Mark),
}

/// An image that is stretched and bent over triangles. Between the corners of
/// a triangle it is stretched evenly. Its outermost colors go on past its
/// edge. Where the sheet folds over itself the last triangle shows, also where
/// it is see-through.
#[derive(Clone, Debug, PartialEq)]
pub struct Bent {
    pub image: ImageSource,
    /// In the units of what holds the image.
    pub mesh: Mesh,
}

/// A grid and where its points are now.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    grid: Shared<Grid>,
    points: Shared<Vec<[f64; 2]>>,
}

impl Mesh {
    /// `None` unless there is a place for each point of the grid.
    pub fn new(grid: Shared<Grid>, points: Vec<[f64; 2]>) -> Option<Self> {
        (grid.rest.len() == points.len()).then(|| Self {
            grid,
            points: Shared::new(points),
        })
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// One for each point of the grid.
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// The box around every point, also those of no triangle.
    pub fn bounds(&self) -> Bounds {
        let mut bounds = Bounds::NOTHING;
        for &point in self.points() {
            bounds.meet(point);
        }
        bounds
    }
}

/// How an image is cut into triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    rest: Vec<[f64; 2]>,
    triangles: Vec<[usize; 3]>,
}

impl Grid {
    /// `None` when a triangle names a point that isn't there.
    pub fn new(rest: Vec<[f64; 2]>, triangles: Vec<[usize; 3]>) -> Option<Self> {
        let known = |&point: &usize| point < rest.len();
        triangles
            .as_flattened()
            .iter()
            .all(known)
            .then_some(Self { rest, triangles })
    }

    /// Where each point sits in the image, in its pixels.
    pub fn rest(&self) -> &[[f64; 2]] {
        &self.rest
    }

    /// Three points each, in painting order.
    pub fn triangles(&self) -> &[[usize; 3]] {
        &self.triangles
    }
}

/// Things that are faded, masked, softened or blended as one, or that only
/// stand together.
///
/// First what is below is softened, if `behind` says so. Then what stands in
/// the group is painted straight on it, or on an image of its own if the group
/// is `merged`. In the end the mask, the clip and the opacity, multiplied, say
/// how much of all this shows, instead of what was below before.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub behind: Option<Behind>,
    pub merged: Option<Merged>,
    pub clip: Option<Clip>,
    pub mask: Option<Mask>,
    /// From 0 to 1. At 0 nothing of the group shows.
    pub opacity: f32,
}

impl Default for Group {
    /// Things that only stand together.
    fn default() -> Self {
        Self {
            behind: None,
            merged: None,
            clip: None,
            mask: None,
            opacity: 1.,
        }
    }
}

/// What stands in a group is painted on an image of its own, which is
/// see-through at first. The effects change that image, first to last. Then it
/// is laid on what is below.
#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    pub effects: Vec<Effect>,
    pub blend: Blend,
}

impl Merged {
    /// Without effects.
    pub fn new(blend: Blend) -> Self {
        Self {
            effects: Vec::new(),
            blend,
        }
    }
}

/// A group that is still being filled.
#[must_use]
pub struct OpenGroup(usize);

impl Items {
    /// Make room for so many more things, also those in groups.
    pub fn reserve(&mut self, count: usize) {
        self.entries.reserve(count);
    }

    /// Add something that holds nothing else.
    pub fn push(&mut self, place: Place, kind: Kind) {
        self.entries.push(Entry {
            item: Item { place, kind },
            inside: 0,
            mask: 0,
        });
    }

    /// Add something from another list, with everything that stands in it.
    pub fn copy(&mut self, standing: &Standing<'_>) {
        let (inside, mask) = (standing.inside.0, standing.mask.0);
        self.entries.push(Entry {
            item: standing.item.clone(),
            inside: inside.len(),
            mask: mask.len(),
        });
        self.entries.extend_from_slice(inside);
        self.entries.extend_from_slice(mask);
    }

    /// Start a group. What is added from now on stands in it, until it is
    /// closed.
    pub fn open(&mut self) -> OpenGroup {
        let at = self.entries.len();
        self.push(Place::HERE, Kind::Group(Group::default()));
        self.open.push(at);
        OpenGroup(at)
    }

    /// Finish the group that was opened last. Now it is known where each
    /// [`Look`](crate::Look) in it paints.
    pub fn close(&mut self, group: OpenGroup, place: Place, about: Group) {
        self.finish(group, place, about, Self::default());
    }

    /// Finish the group that was opened last. It shows only where `mask`
    /// paints something, in the group's units.
    pub fn close_masked(
        &mut self,
        group: OpenGroup,
        place: Place,
        about: Group,
        mask: Self,
        reading: Reading,
    ) {
        assert!(about.mask.is_none(), "a group has one mask");
        let about = Group {
            mask: Some(Mask::Painted { reading }),
            ..about
        };
        self.finish(group, place, about, mask);
    }

    fn finish(&mut self, OpenGroup(at): OpenGroup, place: Place, mut about: Group, mask: Self) {
        assert_eq!(
            self.open.pop(),
            Some(at),
            "groups close from the inside out"
        );
        assert!(mask.open.is_empty(), "a mask closes its own groups");
        if let Some(merged) = &mut about.merged {
            extent::limit(&mut merged.effects, Iter(&self.entries[at + 1..]));
        }
        self.entries[at] = Entry {
            item: Item {
                place,
                kind: Kind::Group(about),
            },
            inside: self.entries.len() - at - 1,
            mask: mask.entries.len(),
        };
        self.entries.extend(mask.entries);
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Everything that stands here itself. What stands in a group is read
    /// from the group.
    pub fn iter(&self) -> Iter<'_> {
        debug_assert!(self.open.is_empty(), "a group is read when it is closed");
        Iter(&self.entries)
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
    /// What stands in a group.
    pub inside: Iter<'a>,
    /// What paints a group's [`Mask::Painted`].
    pub mask: Iter<'a>,
}

#[derive(Clone, Debug)]
pub struct Iter<'a>(&'a [Entry]);

impl<'a> Iter<'a> {
    /// Everything that is left, with what stands in groups and what paints
    /// their masks.
    pub fn deep(&self) -> impl ExactSizeIterator<Item = &'a Item> + use<'a> {
        self.0.iter().map(|entry| &entry.item)
    }
}

impl<'a> Iterator for Iter<'a> {
    type Item = Standing<'a>;

    fn next(&mut self) -> Option<Standing<'a>> {
        let (entry, rest) = self.0.split_first()?;
        let (inside, rest) = rest.split_at(entry.inside);
        let (mask, rest) = rest.split_at(entry.mask);
        self.0 = rest;
        Some(Standing {
            item: &entry.item,
            inside: Iter(inside),
            mask: Iter(mask),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, Fill};

    fn drawing(red: f32) -> Kind {
        let edge = Bounds {
            min: [0.; 2],
            max: [1.; 2],
        };
        Kind::Drawing(Drawing {
            shape: Shape::Outline(Shared::new(Outline::Ellipse(edge))),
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

    /// Reads a list as nested text: a number for a drawing, `(inside)` for a
    /// group and `(inside|mask)` for one with a painted mask.
    fn read(items: Iter<'_>) -> String {
        items
            .map(|thing| match &thing.item.kind {
                Kind::Drawing(drawing) => match &drawing.inks[0].fill {
                    Fill::Color(color) => color.red.to_string(),
                    _ => unreachable!("only colors are used here"),
                },
                Kind::Group(group) if group.mask.is_some() => {
                    format!("({}|{})", read(thing.inside), read(thing.mask))
                }
                _ => format!("({})", read(thing.inside)),
            })
            .collect()
    }

    fn one(red: f32) -> Items {
        let mut items = Items::default();
        items.push(Place::HERE, drawing(red));
        items
    }

    fn close_masked(items: &mut Items, group: OpenGroup, mask: Items) {
        items.close_masked(group, Place::HERE, Group::default(), mask, Reading::Alpha);
    }

    #[test]
    fn a_group_is_read_with_its_mask_and_what_stands_in_it() {
        let mut items = one(1.);
        let outer = items.open();
        items.push(Place::HERE, drawing(2.));
        let inner = items.open();
        items.push(Place::HERE, drawing(3.));
        // A mask can hold a group that has a mask itself.
        let mut mask = Items::default();
        let masked = mask.open();
        mask.push(Place::HERE, drawing(4.));
        close_masked(&mut mask, masked, one(5.));
        close_masked(&mut items, inner, mask);
        items.push(Place::HERE, drawing(6.));
        close_masked(&mut items, outer, one(7.));
        items.push(Place::HERE, drawing(8.));
        assert_eq!(read(items.iter()), "1(2(3|(4|5))6|7)8");
        assert_eq!(items.iter().deep().count(), 11);
        // Each thing goes into another list as a whole.
        let mut copied = one(0.);
        let group = copied.open();
        for thing in items.iter().skip(1) {
            copied.copy(&thing);
        }
        copied.close(group, Place::HERE, Group::default());
        assert_eq!(read(copied.iter()), "0((2(3|(4|5))6|7)8)");
    }

    #[test]
    fn deep_groups_need_no_deep_stack_and_no_long_time() {
        const DEPTH: usize = 200_000;
        let nest = || {
            let mut items = Items::default();
            let open: Vec<_> = (0..DEPTH).map(|_| items.open()).collect();
            items.push(Place::HERE, drawing(1.));
            for group in open.into_iter().rev() {
                close_masked(&mut items, group, one(2.));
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

    #[test]
    #[should_panic(expected = "groups close from the inside out")]
    fn a_group_closes_after_what_stands_in_it() {
        let mut items = Items::default();
        let outer = items.open();
        let _inner = items.open();
        items.close(outer, Place::HERE, Group::default());
    }

    #[test]
    fn a_mesh_has_a_place_for_every_point_its_triangles_name() {
        let rest = vec![[0., 0.], [4., 0.], [0., 4.]];
        let grid = |last| Grid::new(rest.clone(), vec![[0, 1, last]]).map(Shared::new);
        assert!(grid(3).is_none());
        let grid = grid(2).unwrap();
        assert!(Mesh::new(grid.clone(), rest[..2].to_vec()).is_none());
        let mesh = Mesh::new(grid, vec![[1., 1.], [5., 1.], [1., 9.]]).unwrap();
        assert_eq!(mesh.bounds().max, [5., 9.]);
    }
}
