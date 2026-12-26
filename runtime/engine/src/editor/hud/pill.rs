use super::View;
use crate::render::text::open_installed;
use nothing_installed_fonts::InstalledFonts;
use skia_safe::{Canvas, Color, Font, Paint, Rect, Typeface};
use std::sync::OnceLock;

/// One fixed-size label on the surface. The caller supplies its placement and text.
pub(super) struct Pill {
    center: [f64; 2],
    angle: f64,
    half: [f64; 2],
    radius: f32,
    color: Color,
    font: Font,
    label: String,
    text_origin: (f32, f32),
}

impl Pill {
    const HEIGHT: f64 = 18.;
    const FONT_SIZE: f64 = 11.;
    const TEXT_PADDING: f64 = 6.;

    pub(super) fn new(label: String, center: [f64; 2], color: Color, view: &View) -> Option<Self> {
        if !center.iter().all(|position| position.is_finite()) {
            return None;
        }
        static FACE: OnceLock<Option<Typeface>> = OnceLock::new();
        let face = FACE.get_or_init(|| open_installed(InstalledFonts::new().ok()?.defaults(400)));
        let density = view.density;
        let font = Font::new(face.as_ref()?.clone(), (Self::FONT_SIZE * density) as f32);
        let (width, bounds) = font.measure_str(&label, None);
        let half = [
            f64::from(width) / 2. + Self::TEXT_PADDING * density,
            Self::HEIGHT * density / 2.,
        ];
        Some(Self {
            center,
            angle: 0.,
            half,
            radius: (4. * density) as f32,
            color,
            font,
            label,
            text_origin: (-width / 2., -(bounds.top + bounds.bottom) / 2.),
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

    pub(super) fn draw(&self, raster: &Canvas) {
        let [x, y] = self.center.map(|v| v as f32);
        let [w, h] = self.half.map(|v| v as f32);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(self.color);
        raster.save();
        raster.translate((x, y));
        raster.rotate(self.angle.to_degrees() as f32, None);
        raster.draw_round_rect(Rect::new(-w, -h, w, h), self.radius, self.radius, &paint);
        paint.set_color(Color::WHITE);
        raster.draw_str(&self.label, self.text_origin, &self.font, &paint);
        raster.restore();
    }
}
