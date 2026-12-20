//! Rasterize the selection outline independently of the film picture. A host
//! draws its own pointer gestures, such as the marquee.
//!
//! The outline is drawn in the pixels of the surface that shows it, so a line
//! keeps its width and stays sharp however far the picture is zoomed.
use super::{LayerGeometry, Outline};
use anyhow::{Context, Result, ensure};
use nothing_editor_hud::primitives::{Emphasis, Outline as HudOutline, Stroke, StrokeRole};
use nothing_editor_hud::{Measurements, SnapGuide};
use serde::{Deserialize, Serialize};
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, ImageInfo, Matrix, Paint, Path, PathBuilder, PathEffect,
    paint, surfaces,
};
use std::sync::Arc;

mod guide;
mod pill;
mod size_meter;

const SELECTION_COLOR: Color = Color::from_rgb(37, 99, 235);
const SECONDARY_COLOR: Color = Color::from_rgb(96, 165, 250);

pub struct HudImage {
    /// Where the tile sits on the surface of its view.
    pub origin: [u32; 2],
    pub size: [u32; 2],
    /// Straight RGBA8 for a host's transparent presentation surface.
    pub rgba: Arc<Vec<u8>>,
}

/// The exact held pose sampled into this HUD response.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Transform {
    pub gesture: u64,
    pub sequence: u64,
    pub matrix: [[f64; 3]; 2],
}

/// Where a host shows the picture on its own surface. The host owns zoom and
/// pan. It reports the result here with each request and the session keeps none of it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    /// Surface pixels for one picture pixel.
    pub scale: f64,
    /// Where the corner of the picture lands on the surface.
    pub origin: [f64; 2],
    /// The surface in pixels. A tile never leaves it.
    pub size: [u32; 2],
    /// Surface pixels for one point of line width: two on a dense display.
    #[serde(default = "View::plain")]
    pub density: f64,
}

impl View {
    /// The longest side of a surface. It bounds the memory of one tile.
    pub const LIMIT: u32 = 16_384;

    fn plain() -> f64 {
        1.
    }

    /// The picture at its own size: one surface pixel for each picture pixel.
    pub fn picture(size: [u32; 2]) -> Self {
        Self {
            scale: 1.,
            origin: [0.; 2],
            size,
            density: 1.,
        }
    }

    pub fn check(&self) -> Result<()> {
        ensure!(
            self.scale.is_finite() && self.scale > 0.,
            "scale is the positive number of surface pixels for one picture pixel"
        );
        ensure!(
            self.origin.iter().all(|v| v.is_finite()),
            "origin is where the picture's corner lands on the surface"
        );
        ensure!(
            self.size
                .iter()
                .all(|&side| (1..=Self::LIMIT).contains(&side)),
            "size is the surface in pixels, at most {} on a side",
            Self::LIMIT
        );
        ensure!(
            self.density.is_finite() && (0.25..=16.).contains(&self.density),
            "density is the number of surface pixels for one point"
        );
        Ok(())
    }

    fn place(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        [
            x * self.scale + self.origin[0],
            y * self.scale + self.origin[1],
        ]
    }

    fn matrix(&self) -> Matrix {
        let (scale, [x, y]) = (self.scale as f32, self.origin);
        Matrix::new_all(scale, 0., x as f32, 0., scale, y as f32, 0., 0., 1.)
    }
}

/// Resolved, decorative picture-space chrome for one editor frame.
#[derive(Default)]
pub(super) struct Extras<'a> {
    pub envelope: Option<&'a [[f64; 2]; 4]>,
    pub alignment: &'a [Option<SnapGuide>],
    pub measurement: Option<Measurements>,
    pub points: PointMarks,
}

#[derive(Default)]
pub(super) struct PointMarks {
    pub pivot: Option<[f64; 2]>,
    pub anchor: Option<[f64; 2]>,
    pub active_pivot: bool,
}

impl PointMarks {
    const ROOM: f64 = 10.;

    fn visible(&self, view: &View) -> Self {
        let visible = |point: &[f64; 2]| {
            let room = Self::ROOM * view.density;
            view.place(*point)
                .into_iter()
                .zip(view.size)
                .all(|(v, size)| v >= -room && v <= f64::from(size) + room)
        };
        let pivot = self.pivot.filter(visible);
        let anchor = self.anchor.filter(visible).filter(|point| {
            pivot.is_none_or(|pivot| {
                (pivot[0] - point[0]).hypot(pivot[1] - point[1]) * view.scale > 0.5
            })
        });
        Self {
            pivot,
            anchor,
            active_pivot: self.active_pivot,
        }
    }

    fn draw(&self, raster: &Canvas, view: &View) {
        let density = view.density as f32;
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        if let Some(point) = self.pivot {
            let [x, y] = view.place(point).map(|n| n as f32);
            let r = (if self.active_pivot { 7. } else { 5. }) * density;
            paint.set_style(paint::Style::Stroke);
            for (color, width) in [(Color::WHITE, 3.), (SELECTION_COLOR, 1.25)] {
                paint.set_color(color);
                paint.set_stroke_width(width * density);
                raster.draw_line((x - r, y), (x + r, y), &paint);
                raster.draw_line((x, y - r), (x, y + r), &paint);
                if self.active_pivot {
                    raster.draw_circle((x, y), r, &paint);
                }
            }
        }
        if let Some(point) = self.anchor {
            let [x, y] = view.place(point);
            let r = 5. * view.density;
            let diamond = polygon(&[[x - r, y], [x, y - r], [x + r, y], [x, y + r]], true);
            paint.set_style(paint::Style::Stroke);
            paint.set_stroke_width(2. * density);
            paint.set_color(Color::WHITE);
            raster.draw_path(&diamond, &paint);
            paint.set_style(paint::Style::Fill);
            paint.set_color(Color::from_rgb(169, 82, 0));
            raster.draw_path(&diamond, &paint);
        }
    }
}

/// A selected layer shows its box and the marks of its kind. A hovered layer
/// shows its marks, or its box where it has none, in a lighter line. `handles`
/// are the centers of the visible corner knobs, as resolved for this view.
pub(super) fn render_selection(
    geometries: &[LayerGeometry],
    hovered: Option<&LayerGeometry>,
    handles: Option<&[[f64; 2]; 4]>,
    extras: Extras<'_>,
    view: &View,
) -> Result<Option<HudImage>> {
    view.check()?;
    let selected = geometries
        .iter()
        .filter_map(LayerGeometry::visible_outline)
        .map(Outline::hud);
    let hover = hovered
        .filter(|_| extras.measurement.is_none())
        .and_then(LayerGeometry::visible_outline);
    let handles = handles.filter(|_| selected.clone().next().is_some());
    let points = extras.points.visible(view);
    let meter = size_meter::for_selection(geometries, extras.envelope, view);
    let spacing = extras
        .measurement
        .map(|value| guide::Spacing::new(value, view));
    let corners = selected
        .clone()
        .chain(hover.map(Outline::hud))
        .flat_map(|outline| outline.boundary)
        .chain(extras.envelope.into_iter().flatten())
        .chain(handles.into_iter().flatten())
        .copied()
        .chain(points.pivot)
        .chain(points.anchor)
        .chain(
            extras
                .alignment
                .iter()
                .flatten()
                .flat_map(|guide| [guide.from, guide.to].into_iter().chain(guide.anchors())),
        )
        .chain(spacing.iter().flat_map(guide::Spacing::picture_points))
        .map(|point| view.place(point))
        .chain(meter.iter().flat_map(pill::Pill::corners))
        .chain(spacing.iter().flat_map(guide::Spacing::label_points));
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for point in corners {
        for (axis, coordinate) in point.into_iter().enumerate() {
            ensure!(coordinate.is_finite(), "invalid HUD geometry");
            low[axis] = low[axis].min(coordinate);
            high[axis] = high[axis].max(coordinate);
        }
    }
    let mut origin = [0; 2];
    let mut size = [0; 2];
    // Leave room for the outline and its antialiasing, then clip to the surface.
    let room = (if points.pivot.is_some() || points.anchor.is_some() {
        PointMarks::ROOM
    } else if handles.is_some() {
        Handles::ROOM
    } else {
        4.
    } * view.density)
        .ceil();
    for axis in 0..2 {
        let limit = f64::from(view.size[axis]);
        let start = (low[axis].floor() - room).clamp(0., limit) as u32;
        let end = (high[axis].ceil() + room).clamp(0., limit) as u32;
        if end <= start {
            return Ok(None);
        }
        origin[axis] = start;
        size[axis] = end - start;
    }
    let dimensions = (size[0] as i32, size[1] as i32);
    let info = ImageInfo::new(dimensions, ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).context("allocate selection outline")?;
    let raster = surface.canvas();
    raster.clear(Color::TRANSPARENT);
    raster.translate((-(origin[0] as f32), -(origin[1] as f32)));
    if let Some(outline) = hover {
        draw_outline(raster, view, outline.hud(), Emphasis::Hover);
    }
    for outline in selected {
        draw_outline(raster, view, outline, Emphasis::Selection);
    }
    if let Some(envelope) = extras.envelope {
        Pen::new(Line::SELECTED, view).polygon(raster, envelope, true);
    }
    guide::draw_alignment(raster, view, extras.alignment);
    if let Some(spacing) = spacing {
        spacing.draw(raster, view);
    }
    if let Some(corners) = handles {
        Handles::draw(raster, corners, view);
    }
    guide::draw_anchors(raster, view, extras.alignment);
    if let Some(meter) = meter {
        meter.draw(raster);
    }
    points.draw(raster, view);

    let row_bytes = size[0] as usize * 4;
    let mut rgba = vec![0; row_bytes * size[1] as usize];
    let straight = ImageInfo::new(dimensions, ColorType::RGBA8888, AlphaType::Unpremul, None);
    ensure!(
        surface.read_pixels(&straight, &mut rgba, row_bytes, (0, 0)),
        "read editor HUD"
    );
    Ok(Some(HudImage {
        origin,
        size,
        rgba: Arc::new(rgba),
    }))
}

fn intersects_view(points: impl IntoIterator<Item = [f64; 2]>, view: &View) -> bool {
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for point in points {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    (0..2).all(|axis| low[axis] < f64::from(view.size[axis]) && high[axis] >= 0.)
}

fn draw_outline<'a>(
    raster: &Canvas,
    view: &View,
    outline: HudOutline<'a, impl ExactSizeIterator<Item = Stroke<'a, &'a str>>>,
    emphasis: Emphasis,
) {
    let style = outline.style(emphasis);
    let pen = |role| Pen::new(Line::for_role(role), view);
    if let Some(role) = style.boundary {
        pen(role).draw(raster, Stroke::ClosedPolygon(outline.boundary));
    }
    if let Some(role) = style.details {
        let window: Vec<_> = outline
            .detail_clip
            .iter()
            .map(|&corner| view.place(corner))
            .collect();
        raster.save();
        raster.clip_path(&polygon(&window, true), None, true);
        let pen = pen(role);
        for stroke in outline.details {
            pen.draw(raster, stroke);
        }
        raster.restore();
    }
}

/// A single stroke in logical screen points.
#[derive(Clone, Copy)]
struct Line {
    width: f64,
    color: Color,
}

impl Line {
    fn for_role(role: StrokeRole) -> Self {
        match role {
            StrokeRole::SelectionBoundary => Self::SELECTED,
            StrokeRole::Detail => Self::MARK,
            StrokeRole::Hover => Self::HOVER,
        }
    }

    const SELECTED: Self = Self {
        width: 1.,
        color: SELECTION_COLOR,
    };
    const MARK: Self = Self {
        width: 1.,
        color: SECONDARY_COLOR,
    };
    const HOVER: Self = Self {
        width: 2.,
        color: SECONDARY_COLOR,
    };
}

/// A line made ready for one view: whole surface pixels wide, and placed so
/// that a straight edge fills whole pixels.
struct Pen<'a> {
    view: &'a View,
    line: Line,
    width: f32,
    /// A line an odd number of pixels wide runs through the middle of a pixel.
    nudge: f64,
}

impl<'a> Pen<'a> {
    fn new(line: Line, view: &'a View) -> Self {
        let width = (line.width * view.density).round().max(1.);
        Self {
            view,
            line,
            width: width as f32,
            nudge: if width % 2. == 1. { 0.5 } else { 0. },
        }
    }

    /// Straight edges, with each corner moved to the nearest pixel.
    fn polygon(&self, raster: &Canvas, points: &[[f64; 2]], closed: bool) {
        let placed: Vec<_> = points.iter().map(|&point| self.place(point)).collect();
        let diagonal = |a: &[f64; 2], b: &[f64; 2]| a[0] != b[0] && a[1] != b[1];
        let antialias = placed.windows(2).any(|edge| diagonal(&edge[0], &edge[1]))
            || closed
                && placed
                    .first()
                    .zip(placed.last())
                    .is_some_and(|(a, b)| diagonal(a, b));
        self.stroke(raster, &polygon(&placed, closed), antialias);
    }

    fn place(&self, point: [f64; 2]) -> [f64; 2] {
        self.view
            .place(point)
            .map(|v| (v - self.nudge).round() + self.nudge)
    }

    /// A secondary guide uses fixed-length dashes at every preview scale.
    fn dashed(&self, raster: &Canvas, segment: [[f64; 2]; 2]) {
        let [from, to] = segment.map(|point| self.place(point));
        let mut paint = self.paint(false);
        let unit = self.view.density as f32;
        paint.set_path_effect(PathEffect::dash(&[3. * unit, 2. * unit], 0.));
        raster.draw_line(
            (from[0] as f32, from[1] as f32),
            (to[0] as f32, to[1] as f32),
            &paint,
        );
    }

    fn draw(&self, raster: &Canvas, stroke: Stroke<'_, &str>) {
        match stroke {
            Stroke::Segment(points) => self.polygon(raster, &points, false),
            Stroke::ClosedPolygon(points) => self.polygon(raster, points, true),
            Stroke::Path(data) => {
                if let Some(path) = Path::from_svg(data) {
                    self.stroke(raster, &path.with_transform(&self.view.matrix()), true);
                }
            }
        }
    }

    fn stroke(&self, raster: &Canvas, path: &Path, antialias: bool) {
        raster.draw_path(path, &self.paint(antialias));
    }

    fn paint(&self, antialias: bool) -> Paint {
        let mut paint = Paint::default();
        paint.set_anti_alias(antialias);
        paint.set_style(paint::Style::Stroke);
        paint.set_stroke_join(paint::Join::Round);
        paint.set_stroke_width(self.width);
        paint.set_color(self.line.color);
        paint
    }
}

/// White square grips edged in selection blue. The hit regions are separate.
struct Handles;

impl Handles {
    /// The side of a square, in points.
    const SIDE: f64 = 8.;
    /// Room a square needs beyond its corner, in points.
    const ROOM: f64 = 6.;

    fn draw(raster: &Canvas, corners: &[[f64; 2]; 4], view: &View) {
        let side = (Self::SIDE * view.density).round().max(3.);
        let border = view.density.round().max(1.) as f32;
        let phase = (side % 2.) / 2.;
        let half = (side / 2.) as f32;
        let [first, next, ..] = *corners;
        let angle = (next[1] - first[1]).atan2(next[0] - first[0]).to_degrees() % 90.;
        let mut paint = Paint::default();
        paint.set_anti_alias(angle.abs() > 1e-8);
        let square = skia_safe::Rect::from_ltrb(-half, -half, half, half);
        for &corner in corners {
            let [x, y] = view
                .place(corner)
                .map(|at| ((at - phase).round() + phase) as f32);
            raster.save();
            raster.translate((x, y));
            raster.rotate(angle as f32, None);
            paint.set_color(SELECTION_COLOR);
            raster.draw_rect(square, &paint);
            paint.set_color(Color::WHITE);
            raster.draw_rect(square.with_inset((border, border)), &paint);
            raster.restore();
        }
    }
}

fn polygon(points: &[[f64; 2]], closed: bool) -> Path {
    let mut path = PathBuilder::new();
    for (index, &[x, y]) in points.iter().enumerate() {
        if index == 0 {
            path.move_to((x as f32, y as f32));
        } else {
            path.line_to((x as f32, y as f32));
        }
    }
    if closed {
        path.close();
    }
    path.detach()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{LayerRef, Mark, Visibility};

    fn boxed(quad: [[f64; 2]; 4], marks: Vec<Mark>, window: [f64; 4]) -> LayerGeometry {
        let [l, t, r, b] = window;
        LayerGeometry {
            target: LayerRef {
                occurrence: "V2:card@0".into(),
                layers: vec![0],
            },
            visibility: Visibility::Visible,
            local_frame: Some(0),
            local_bounds: None,
            local_to_composition: None,
            composition_quad: None,
            clips: Vec::new(),
            outline: Some(Outline {
                showing: quad.to_vec(),
                marks,
                window: vec![[l, t], [r, t], [r, b], [l, b]],
            }),
        }
    }

    fn pixel(image: &HudImage, x: usize, y: usize) -> [u8; 4] {
        let offset = (y * image.size[0] as usize + x) * 4;
        image.rgba[offset..offset + 4].try_into().unwrap()
    }

    #[test]
    fn selection_outline_is_tight_and_has_a_transparent_interior() -> Result<()> {
        let quad = [[10., 5.], [30., 5.], [30., 20.], [10., 20.]];
        let mut geometry = boxed(quad, Vec::new(), [0., 0., 32., 24.]);
        let image = render_selection(
            std::slice::from_ref(&geometry),
            None,
            None,
            Extras::default(),
            &View::picture([32, 24]),
        )?
        .unwrap();
        assert_eq!(image.origin, [6, 1]);
        assert_eq!(image.size, [26, 23]);
        assert_eq!(pixel(&image, 14, 4), [37, 99, 235, 255]);
        assert_eq!(pixel(&image, 14, 3), [0, 0, 0, 0]);
        assert_eq!(pixel(&image, 14, 5), [0, 0, 0, 0]);
        assert_eq!(pixel(&image, 14, 12), [0, 0, 0, 0]);
        geometry.visibility = Visibility::Disabled;
        assert!(
            render_selection(
                &[geometry],
                None,
                None,
                Extras::default(),
                &View::picture([32, 24])
            )?
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn a_zoomed_view_keeps_the_line_as_wide_and_the_tile_on_the_surface() -> Result<()> {
        let quad = [[10., 5.], [30., 5.], [30., 20.], [10., 20.]];
        let geometry = boxed(quad, Vec::new(), [0., 0., 32., 24.]);
        // A dense display shows the picture at five times its size, pushed left.
        let view = View {
            scale: 5.,
            origin: [-80., 7.],
            size: [60, 90],
            density: 2.,
        };
        let image = render_selection(
            std::slice::from_ref(&geometry),
            None,
            None,
            Extras::default(),
            &view,
        )?
        .unwrap();
        // The box lands on x -30..70 and y 32..107. The surface cuts three of its sides.
        assert_eq!(image.origin, [0, 24]);
        assert_eq!(image.size, [60, 66]);
        // Its top edge is one logical pixel, with transparent neighbors.
        let rows = |keep: fn([u8; 4]) -> bool| -> Vec<u32> {
            (0..image.size[1])
                .filter(|&y| keep(pixel(&image, 20, y as usize)))
                .map(|y| y + image.origin[1])
                .collect()
        };
        assert_eq!(rows(|pixel| pixel == [37, 99, 235, 255]), [31, 32]);
        assert_eq!(rows(|pixel| pixel[3] != 0), [31, 32]);
        // The same box in picture pixels has a line one pixel wide.
        let plain = render_selection(
            &[geometry],
            None,
            None,
            Extras::default(),
            &View::picture([32, 24]),
        )?
        .unwrap();
        let light = (0..plain.size[1] as usize)
            .filter(|&y| pixel(&plain, 14, y) == [37, 99, 235, 255])
            .count();
        assert_eq!(light, 2);
        for broken in [
            View { scale: 0., ..view },
            View {
                size: [0, 90],
                ..view
            },
            View {
                size: [View::LIMIT + 1, 90],
                ..view
            },
            View {
                origin: [f64::NAN, 0.],
                ..view
            },
            View {
                density: 0.,
                ..view
            },
        ] {
            assert!(render_selection(&[], None, None, Extras::default(), &broken).is_err());
        }
        Ok(())
    }

    #[test]
    fn marks_say_what_a_layer_is_and_stop_where_it_stops_showing() -> Result<()> {
        let quad = [[4., 4.], [60., 4.], [60., 28.], [4., 28.]];
        let line = Mark::Baseline {
            from: [8., 20.],
            to: [56., 20.],
        };
        let curve = Mark::Contour {
            d: "M8 10L56 10".into(),
        };
        // Its ancestors show the left half of the picture only.
        let geometry = boxed(quad, vec![line, curve], [0., 0., 32., 32.]);
        let lit = |image: &HudImage, x: usize, y: usize| pixel(image, x, y)[3] != 0;
        let selected = render_selection(
            std::slice::from_ref(&geometry),
            None,
            None,
            Extras::default(),
            &View::picture([64, 32]),
        )?
        .unwrap();
        assert_eq!(selected.origin, [0, 0]);
        // The baseline and the contour are drawn inside the box, up to the window's edge.
        assert!(lit(&selected, 20, 20) && lit(&selected, 20, 10));
        assert!(!lit(&selected, 44, 20) && !lit(&selected, 44, 10));
        assert!(!lit(&selected, 20, 15));
        // The box itself is drawn in full: `showing` is already what is left of it.
        assert!(lit(&selected, 44, 4));
        // A hovered layer with marks shows them without its box.
        let hovered = render_selection(
            &[],
            Some(&geometry),
            None,
            Extras::default(),
            &View::picture([64, 32]),
        )?
        .unwrap();
        assert!(lit(&hovered, 20, 20) && lit(&hovered, 20, 10));
        assert!(!lit(&hovered, 44, 4) && !lit(&hovered, 4, 16));
        Ok(())
    }

    fn box_corners([l, t, r, b]: [f64; 4]) -> [[f64; 2]; 4] {
        [[l, t], [r, t], [r, b], [l, b]]
    }

    fn surface_pixel(image: &HudImage, x: u32, y: u32) -> [u8; 4] {
        pixel(
            image,
            (x - image.origin[0]) as usize,
            (y - image.origin[1]) as usize,
        )
    }

    #[test]
    fn shared_controls_and_alignment_keep_the_member_outlines() -> Result<()> {
        let window = [0., 0., 150., 100.];
        let a = boxed(box_corners([20., 20., 45., 40.]), Vec::new(), window);
        let b = boxed(box_corners([90., 50., 120., 70.]), Vec::new(), window);
        let envelope = box_corners([20., 20., 120., 70.]);
        let alignment = nothing_editor_hud::SnapTargets::new([0., 2., 140., 85.], [])
            .translate([20., 20., 120., 70.], [0.; 2], [true, false], 1.)
            .guides;
        let image = render_selection(
            &[a, b],
            None,
            Some(&envelope),
            Extras {
                envelope: Some(&envelope),
                alignment: &alignment,
                ..Extras::default()
            },
            &View::picture([150, 100]),
        )?
        .unwrap();
        let blue = [37, 99, 235, 255];
        let red = [239, 68, 68, 255];
        assert_eq!(surface_pixel(&image, 35, 40), blue);
        assert_eq!(surface_pixel(&image, 90, 62), blue);
        assert_eq!(surface_pixel(&image, 80, 20), blue);
        assert_eq!(surface_pixel(&image, 80, 19), [0; 4]);
        assert_eq!(surface_pixel(&image, 120, 20), [255; 4]);
        assert_eq!(surface_pixel(&image, 70, 4), red);
        assert_eq!(surface_pixel(&image, 70, 62), red);
        assert!(surface_pixel(&image, 71, 3)[3] > 0);
        assert_eq!(surface_pixel(&image, 71, 8), [0; 4]);

        let zoomed = render_selection(
            &[],
            None,
            None,
            Extras {
                alignment: &alignment,
                ..Extras::default()
            },
            &View {
                scale: 2.,
                ..View::picture([300, 200])
            },
        )?
        .unwrap();
        assert_eq!(
            surface_pixel(&zoomed, 141, 5)[3],
            surface_pixel(&image, 71, 3)[3]
        );
        assert_eq!(surface_pixel(&zoomed, 143, 5), [0; 4]);
        Ok(())
    }

    #[test]
    fn spacing_reaches_the_target_and_label_and_keeps_the_primary_outline() -> Result<()> {
        let window = [0., 0., 180., 110.];
        let selection = [13., 15., 68., 43.];
        let target = [125., 53., 154., 83.];
        let a = boxed(box_corners(selection), Vec::new(), window);
        let b = boxed(box_corners(target), Vec::new(), window);
        let image = render_selection(
            &[a],
            Some(&b),
            None,
            Extras {
                measurement: Measurements::between(selection, target),
                ..Extras::default()
            },
            &View::picture([180, 110]),
        )?
        .unwrap();
        let red = [239, 68, 68, 255];
        assert_eq!(surface_pixel(&image, 22, 15), [37, 99, 235, 255]);
        assert_eq!(surface_pixel(&image, 98, 29), red);
        assert_eq!(surface_pixel(&image, 125, 30), red);
        assert_eq!(surface_pixel(&image, 125, 33), [0; 4]);
        assert_eq!(surface_pixel(&image, 154, 70), red);
        assert_eq!(surface_pixel(&image, 88, 45), red);
        Ok(())
    }

    #[test]
    fn point_marks_keep_their_screen_size_and_merge_when_coincident() -> Result<()> {
        let mark = [24., 24.];
        let render = |scale, anchor| {
            render_selection(
                &[],
                None,
                None,
                Extras {
                    points: PointMarks {
                        pivot: Some(mark),
                        anchor,
                        active_pivot: false,
                    },
                    ..Extras::default()
                },
                &View {
                    scale,
                    ..View::picture([120, 120])
                },
            )
        };
        let plain = render(1., None)?.unwrap();
        let zoomed = render(3., None)?.unwrap();
        let coincident = render(3., Some(mark))?.unwrap();
        assert_eq!(plain.size, zoomed.size);
        assert_eq!(plain.rgba, zoomed.rgba);
        assert_eq!(coincident.rgba, zoomed.rgba);
        let separate = render(3., Some([29., 24.]))?.unwrap();
        assert_eq!(surface_pixel(&separate, 87, 72), [169, 82, 0, 255]);
        Ok(())
    }
}
