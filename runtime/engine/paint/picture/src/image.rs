//! A picture can serve as a texture, just like a photograph. Its pixel grid
//! and crop belong to the source and are independent of where it is shown.

use crate::{
    Blend, Bounds, Content, Fill, Group, Kind, Merged, Outline, Picture, Pixels, Place, Shape,
    Shared, filter::Graph,
};

#[derive(Clone, Debug, PartialEq)]
pub enum ImageSource {
    Pixels(Pixels),
    Artwork(Shared<Artwork>),
}

impl From<Pixels> for ImageSource {
    fn from(pixels: Pixels) -> Self {
        Self::Pixels(pixels)
    }
}

impl From<Picture> for ImageSource {
    fn from(picture: Picture) -> Self {
        if let Some(source) = picture.same_grid() {
            return Self::Artwork(source.clone());
        }
        Self::Artwork(Shared::new(Artwork {
            picture,
            filters: Graph::default(),
        }))
    }
}

impl Picture {
    /// A single coat on transparency can be sampled without walking a
    /// scene for each point. Plain isolation groups have no further effect.
    pub(crate) fn single_coat(&self) -> Option<(&Place, &Outline, &Fill)> {
        let scene = &self.scene;
        let Content::Flat { view, items } = &scene.content else {
            return None;
        };
        if self.scale != [1.; 2]
            || scene.extent != self.size.map(f64::from)
            || scene.background.is_some()
            || !scene.effects.is_empty()
            || *view != Place::HERE
        {
            return None;
        }
        let isolated = Group {
            merged: Some(Merged::new(Blend::Normal)),
            ..Group::default()
        };
        let mut entries = items.iter();
        loop {
            let entry = entries.next()?;
            if entries.next().is_some() {
                return None;
            }
            match &entry.item.kind {
                Kind::Group(group) if *group == isolated && entry.item.place == Place::HERE => {
                    entries = entry.inside
                }
                Kind::Drawing(drawing) => {
                    let Shape::Outline(outline) = &drawing.shape else {
                        return None;
                    };
                    let [ink] = &drawing.inks[..] else {
                        return None;
                    };
                    return (ink.blend == Blend::Normal).then_some((
                        &entry.item.place,
                        outline,
                        &ink.fill,
                    ));
                }
                _ => return None,
            }
        }
    }

    /// An exact copy already has its sampled result. The inner grid keeps
    /// its own transparent backdrop, filters, quantization and cache key.
    /// Mitchell reconstruction mixes neighbors even at a pixel center.
    fn same_grid(&self) -> Option<&Shared<Artwork>> {
        let (place, outline, fill) = self.single_coat()?;
        let Fill::Image(paint) = fill else {
            return None;
        };
        let ImageSource::Artwork(source) = &paint.source else {
            return None;
        };
        (*place == Place::HERE
            && *outline == Outline::from(Bounds::of(self.scene.extent))
            && source.picture.size == self.size
            && paint.place == Place::HERE
            && paint.opacity == 1.
            && paint.edge == Edge::Clamp
            && matches!(paint.sampling, Sampling::Nearest | Sampling::Bilinear))
        .then_some(source)
    }
}

impl ImageSource {
    pub fn size(&self) -> [u32; 2] {
        match self {
            Self::Pixels(pixels) => pixels.size(),
            Self::Artwork(art) => art.picture.size,
        }
    }
}

/// Finish the picture once on transparency, before sampling it. In particular
/// its blends see nothing of what lies behind the coat or mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Artwork {
    pub picture: Picture,
    /// Evaluated on the complete grid before it is placed or sampled.
    pub filters: Graph,
}

/// A pixel's center lies half a unit from its corner in each direction.
#[derive(Clone, Debug, PartialEq)]
pub struct ImagePaint {
    pub source: ImageSource,
    /// From pixels of the source to the units of the shape.
    pub place: Place,
    pub sampling: Sampling,
    pub edge: Edge,
    pub opacity: f32,
}

impl ImagePaint {
    pub fn new(source: impl Into<ImageSource>, place: Place) -> Self {
        Self {
            source: source.into(),
            place,
            sampling: Sampling::Bilinear,
            edge: Edge::Clamp,
            opacity: 1.,
        }
    }
}

/// How to reconstruct colors between centers, in premultiplied sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampling {
    Nearest,
    Bilinear,
    /// Mitchell–Netravali with B = C = 1/3.
    Bicubic,
}

/// What each individual tap outside the image reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Clamp,
    Repeat,
    Transparent,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Drawing, Ink, Items,
        filter::{Operation, Region},
    };
    use std::sync::Arc;

    #[test]
    fn only_an_exact_copy_reuses_a_filtered_grid() {
        let size = [13, 11];
        let mut filters = Graph::default();
        filters
            .push(Region::grid(size), Operation::Flood([0.5, 0., 0., 0.5]))
            .unwrap();
        let grid = Shared::new(Artwork {
            picture: Picture::of(size, Items::default()),
            filters,
        });
        let fill = ImagePaint::new(ImageSource::Artwork(grid.clone()), Place::HERE);
        let group = Group {
            merged: Some(Merged::new(Blend::Normal)),
            ..Group::default()
        };
        let picture = |fill: ImagePaint, group: Group, place, extent| {
            let mut items = Items::default();
            let open = items.open();
            items.push(
                place,
                Kind::Drawing(Drawing {
                    shape: Shape::Outline(Outline::from(Bounds::of(extent)).into()),
                    inks: vec![Ink {
                        blend: Blend::Normal,
                        fill: Fill::Image(fill),
                    }],
                }),
            );
            items.close(open, Place::HERE, group);
            Picture::of(size, items)
        };
        let exact = size.map(f64::from);
        let one = |fill: ImagePaint| picture(fill, group.clone(), Place::HERE, exact);
        for sampling in [Sampling::Nearest, Sampling::Bilinear] {
            let layer = one(ImagePaint {
                sampling,
                ..fill.clone()
            });
            let ImageSource::Artwork(copy) = ImageSource::from(layer) else {
                unreachable!()
            };
            assert!(Arc::ptr_eq(copy.arc(), grid.arc()));
        }
        let moved = Place::HERE.moved([0., 0.125]);
        let mut scaled = one(fill.clone());
        scaled.scale[0] = 0.95;
        for other in [
            scaled,
            one(ImagePaint {
                sampling: Sampling::Bicubic,
                ..fill.clone()
            }),
            one(ImagePaint {
                place: moved,
                ..fill.clone()
            }),
            one(ImagePaint {
                opacity: 0.99,
                ..fill.clone()
            }),
            one(ImagePaint {
                edge: Edge::Repeat,
                ..fill.clone()
            }),
            picture(fill.clone(), group.clone(), moved, exact),
            picture(fill.clone(), group.clone(), Place::HERE, [12.5, 11.]),
            picture(
                fill,
                Group {
                    opacity: 0.5,
                    ..group
                },
                Place::HERE,
                exact,
            ),
        ] {
            assert!(other.same_grid().is_none());
        }
    }
}
