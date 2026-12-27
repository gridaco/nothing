use super::{View, WHITE};
use crate::render::interface::{InterfaceFont, Text, filled};
use nothing_picture::{Bounds, Color, Items, Outline, Place};
use std::sync::OnceLock;

/// One fixed-size label on the surface. The caller supplies its placement and text.
pub(super) struct Pill {
    center: [f64; 2],
    angle: f64,
    half: [f64; 2],
    radius: f64,
    color: Color,
    text: Text,
}

impl Pill {
    const HEIGHT: f64 = 18.;
    const FONT_SIZE: f64 = 11.;
    const TEXT_PADDING: f64 = 6.;

    pub(super) fn new(label: &str, center: [f64; 2], color: Color, view: &View) -> Option<Self> {
        if !center.iter().all(|position| position.is_finite()) {
            return None;
        }
        static FONT: OnceLock<Option<InterfaceFont>> = OnceLock::new();
        let font = FONT
            .get_or_init(|| InterfaceFont::installed(None))
            .as_ref()?;
        let density = view.density;
        let text = font.text(label, Self::FONT_SIZE * density);
        let half = [
            text.width() / 2. + Self::TEXT_PADDING * density,
            Self::HEIGHT * density / 2.,
        ];
        Some(Self {
            center,
            angle: 0.,
            half,
            radius: 4. * density,
            color,
            text,
        })
    }

    pub(super) fn beyond_edge(mut self, outward: [f64; 2], angle: f64, gap: f64) -> Self {
        let offset = self.half[1] + gap;
        for (position, outward) in self.center.iter_mut().zip(outward) {
            *position += outward * offset;
        }
        self.angle = angle;
        self
    }

    /// Surface-space corners used to include the entire rotated label in the tile.
    pub(super) fn corners(&self) -> [[f64; 2]; 4] {
        let [w, h] = self.half;
        let [cx, cy] = self.center;
        let (sin, cos) = self.angle.sin_cos();
        [[-w, -h], [w, -h], [w, h], [-w, h]]
            .map(|[x, y]| [cx + cos * x - sin * y, cy + sin * x + cos * y])
    }

    pub(super) fn draw(&self, items: &mut Items) {
        let place = Place::turned(self.angle.to_degrees()).moved(self.center);
        let bounds = Bounds {
            min: self.half.map(|half| -half),
            max: self.half,
        };
        let radii = [[self.radius; 2]; 4];
        items.push(place, filled(Outline::Box { bounds, radii }, self.color));
        let [top, bottom] = self.text.rows();
        let start = [-self.text.width() / 2., -(top + bottom) / 2.];
        let place = place.after(&Place::HERE.moved(start));
        self.text.write(items, &place, WHITE);
    }
}
