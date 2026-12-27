use super::{Line, Pen, View, intersects_view, pill::Pill, rgb, smooth};
use nothing_editor_hud::{Measurements, SnapGuide, primitives::Point};
use nothing_picture::{self as picture, Color, Items, Rule};

const SPACING_COLOR: Color = rgb(239, 68, 68);
const GUIDE: Line = Line {
    width: 1.,
    color: SPACING_COLOR,
};

pub(super) fn draw_alignment(items: &mut Items, view: &View, guides: &[Option<SnapGuide>]) {
    let pen = Pen::new(GUIDE, view);
    for guide in guides.iter().flatten() {
        pen.segment(items, [guide.from, guide.to]);
    }
}

pub(super) fn draw_anchors(items: &mut Items, view: &View, guides: &[Option<SnapGuide>]) {
    if guides.iter().all(Option::is_none) {
        return;
    }
    let pen = Pen::new(GUIDE, view);
    // The diagonal cross spans four logical screen pixels at any zoom.
    let half = 2. * view.density;
    let mut crosses = picture::Pen::default();
    for anchor in guides.iter().flatten().flat_map(SnapGuide::anchors) {
        let [x, y] = pen.place(anchor);
        for way in [half, -half] {
            crosses.start([x - way, y - half]);
            crosses.line([x + way, y + half]);
        }
    }
    let crosses = picture::Outline::Trace(crosses.finish(Rule::NonZero));
    pen.stroke(items, &crosses, smooth(pen.width));
}

pub(super) struct Spacing {
    geometry: Measurements,
    labels: [Option<Pill>; 4],
}

impl Spacing {
    /// Move the pill off its line by this many logical screen pixels.
    const LABEL_OFFSET: f64 = 16.;

    pub(super) fn new(geometry: Measurements, view: &View) -> Self {
        let mut sides = geometry.sides();
        let labels = std::array::from_fn(|_| {
            let side = sides.next()?;
            let [from, to] = side.segment;
            let mut center = view.place([from[0].midpoint(to[0]), from[1].midpoint(to[1])]);
            let perpendicular_axis = usize::from(from[1] == to[1]);
            center[perpendicular_axis] += Self::LABEL_OFFSET * view.density;
            let mut distance = format!("{:.1}", side.distance);
            if distance.ends_with(".0") {
                distance.truncate(distance.len() - 2);
            }
            Pill::new(&distance, center, SPACING_COLOR, view)
                .filter(|pill| intersects_view(pill.corners(), view))
        });
        Self { geometry, labels }
    }

    pub(super) fn picture_points(&self) -> impl Iterator<Item = Point> + '_ {
        self.geometry
            .target()
            .into_iter()
            .chain(self.geometry.sides().flat_map(|side| {
                side.segment
                    .into_iter()
                    .chain(side.extension.into_iter().flatten())
            }))
    }

    pub(super) fn label_points(&self) -> impl Iterator<Item = Point> + '_ {
        self.labels.iter().flatten().flat_map(Pill::corners)
    }

    pub(super) fn draw(&self, items: &mut Items, view: &View) {
        let pen = Pen::new(GUIDE, view);
        pen.polygon(items, &self.geometry.target());
        for side in self.geometry.sides() {
            pen.segment(items, side.segment);
            if let Some(extension) = side.extension {
                pen.dashed(items, extension);
            }
        }
        for pill in self.labels.iter().flatten() {
            pill.draw(items);
        }
    }
}
