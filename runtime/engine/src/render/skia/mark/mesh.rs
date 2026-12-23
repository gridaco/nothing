//! The strips of a mark, cut into triangles.
use nothing_picture::{Piece, Pixels, Ribbon};
use skia_safe::{Point, vertices};

/// Pixels that the triangles reach past the artwork, so that their own edge,
/// which is hard, never shows.
pub(super) const MARGIN: f32 = 1.5;

/// The triangles that lay one artwork.
pub(super) struct Pass<'a> {
    pub(super) artwork: &'a Pixels,
    pub(super) body: Mesh,
    /// Past the artwork, where it repeats what is at its edge.
    pub(super) fringe: Option<Mesh>,
}

impl<'a> Pass<'a> {
    /// `pixel` is the length of one pixel in the shape's units.
    pub(super) fn new(ribbon: &'a Ribbon, pixel: f32) -> Option<Self> {
        let scale = ribbon.strips.scale;
        let [_, height] = ribbon.artwork.size().map(|side| side as f32);
        let margin = MARGIN * pixel / scale;
        let (mut body, mut fringe) = (Mesh::default(), Mesh::default());
        for piece in &ribbon.strips.pieces {
            lay(&mut body, &mut fringe, piece, height, margin);
        }
        Some(Self {
            artwork: &ribbon.artwork,
            body: body.finish(scale)?,
            fringe: fringe.finish(scale),
        })
    }
}

#[derive(Default)]
pub(super) struct Mesh {
    pub(super) positions: Vec<Point>,
    pub(super) texs: Vec<Point>,
}

impl Mesh {
    fn finish(mut self, scale: f32) -> Option<Self> {
        if scale != 1. {
            for point in &mut self.positions {
                *point *= scale;
            }
        }
        (!self.positions.is_empty()).then_some(self)
    }

    pub(super) fn vertices(&self) -> vertices::Vertices {
        let mut builder = vertices::Builder::new(
            vertices::VertexMode::Triangles,
            self.positions.len(),
            0,
            vertices::BuilderFlags::HAS_TEX_COORDS,
        );
        builder.positions().copy_from_slice(&self.positions);
        builder
            .tex_coords()
            .expect("texture coordinates were requested")
            .copy_from_slice(&self.texs);
        builder.detach()
    }
}

/// Triangles between the columns of one contour, in the units of its strips.
/// They run `margin` past the artwork across the stroke and past its ends,
/// where the texture holds its edge values.
fn lay(body: &mut Mesh, fringe: &mut Mesh, piece: &Piece, height: f32, margin: f32) {
    let rows = piece.rows;
    let point = |[x, y]: [f32; 2]| Point::new(x, y);
    let place = |at: Point, along: Point, offset: f32| {
        Point::new(at.x - along.y * offset, at.y + along.x * offset)
    };
    // The two outer rows lie `margin` beyond the box.
    let column = |at: Point, along: Point, x: f32, width: f32| -> Vec<(Point, Point)> {
        let half = width / 2.;
        let mut column = Vec::with_capacity(rows + 3);
        column.push((place(at, along, -half - margin), Point::new(x, 0.)));
        column.extend((0..=rows).map(|row| {
            let y = height * row as f32 / rows as f32;
            (
                place(at, along, (y - height / 2.) * width / height),
                Point::new(x, y),
            )
        }));
        column.push((place(at, along, half + margin), Point::new(x, height)));
        column
    };
    let mut band = |near: &[(Point, Point)], far: &[(Point, Point)], beyond_end: bool| {
        for row in 0..near.len() - 1 {
            let corners = [
                near[row],
                near[row + 1],
                far[row],
                far[row],
                near[row + 1],
                far[row + 1],
            ];
            let mesh = if beyond_end || row == 0 || row == rows + 1 {
                &mut *fringe
            } else {
                &mut *body
            };
            mesh.positions
                .extend(corners.iter().map(|(position, _)| *position));
            mesh.texs.extend(corners.iter().map(|(_, tex)| *tex));
        }
    };

    for run in &piece.runs {
        let mut previous: Option<Vec<_>> = None;
        let (columns, ends) = (run.columns(), run.ends());
        let last = columns.len() - 1;
        for (index, here) in columns.iter().enumerate() {
            let (at, along) = (point(here.at), point(here.along));
            let current = column(at, along, here.x, here.width);
            if index == 0 && ends[0] {
                let before = column(at - along * margin, along, here.x, here.width);
                band(&before, &current, true);
            }
            if let Some(previous) = previous {
                band(&previous, &current, false);
            }
            if index == last && ends[1] {
                let after = column(at + along * margin, along, here.x, here.width);
                band(&current, &after, true);
            }
            previous = Some(current);
        }
    }
    for turn in &piece.turns {
        let steps = turn.steps(margin);
        let at = point(turn.at);
        let [before, after] = turn.along.map(point);
        let normal = Point::new(-before.y, before.x);
        let mut columns: Vec<_> = (0..=steps)
            .map(|step| {
                // The first and last columns are the runs' own.
                let along = if step == 0 {
                    before
                } else if step == steps {
                    after
                } else {
                    let (sin, cos) = (turn.angle * step as f32 / steps as f32).sin_cos();
                    let turned = Point::new(
                        normal.x * cos - normal.y * sin,
                        normal.x * sin + normal.y * cos,
                    );
                    // The direction whose normal is `turned`.
                    Point::new(turned.y, -turned.x)
                };
                column(at, along, 0., turn.width)
            })
            .collect();
        for &x in &turn.columns {
            for (_, tex) in columns.iter_mut().flatten() {
                tex.x = x;
            }
            for pair in columns.windows(2) {
                band(&pair[0], &pair[1], false);
            }
        }
    }
}
