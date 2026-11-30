//! Rasterize the selection outline independently of the film picture. A host
//! draws its own pointer gestures, such as the marquee.
//!
//! The outline is drawn in the pixels of the surface that shows it, so a line
//! keeps its width and stays sharp however far the picture is zoomed.
use super::{LayerGeometry, Outline};
use anyhow::{Context, Result, ensure};
use n4_editor_hud::primitives::{Emphasis, Outline as HudOutline, Stroke, StrokeRole};
use serde::Deserialize;
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, ImageInfo, Matrix, Paint, Path, PathBuilder, paint,
    surfaces,
};
use std::sync::Arc;

pub struct HudImage {
    /// Where the tile sits on the surface of its view.
    pub origin: [u32; 2],
    pub size: [u32; 2],
    /// Straight RGBA8 for a host's transparent presentation surface.
    pub rgba: Arc<Vec<u8>>,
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

/// A selected layer shows its box and the marks of its kind. A hovered layer
/// shows its marks, or its box where it has none, in a lighter line. `handles`
/// are the centers of the visible corner knobs, as resolved for this view.
pub fn render_selection(
    geometries: &[LayerGeometry],
    hovered: Option<&LayerGeometry>,
    handles: Option<&[[f64; 2]; 4]>,
    view: &View,
) -> Result<Option<HudImage>> {
    view.check()?;
    let selected = geometries
        .iter()
        .filter_map(LayerGeometry::visible_outline)
        .map(Outline::hud);
    let hover = hovered.and_then(LayerGeometry::visible_outline);
    let has_selection = selected.clone().next().is_some();
    let handles = handles.filter(|_| has_selection);
    if !has_selection && hover.is_none() {
        return Ok(None);
    }
    let corners = selected
        .clone()
        .chain(hover.map(Outline::hud))
        .flat_map(|outline| outline.boundary)
        .chain(handles.into_iter().flatten());
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for &corner in corners {
        for (axis, coordinate) in view.place(corner).into_iter().enumerate() {
            ensure!(coordinate.is_finite(), "invalid HUD geometry");
            low[axis] = low[axis].min(coordinate);
            high[axis] = high[axis].max(coordinate);
        }
    }
    let mut origin = [0; 2];
    let mut size = [0; 2];
    // Leave room for the outline and its antialiasing, then clip to the surface.
    let room = (if handles.is_some() { Handles::ROOM } else { 4. } * view.density).ceil();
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
    if let Some(corners) = handles {
        Handles::draw(raster, corners, view);
    }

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

/// A light line over a dark one, so it reads on any picture. Widths are in
/// points, so a line is as wide on the screen at every zoom.
#[derive(Clone, Copy)]
struct Line {
    width: f64,
    /// The dark line shows this far on each side of the light one.
    halo: f64,
    alpha: u8,
    shade: u8,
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
        width: 1.5,
        halo: 0.75,
        alpha: 255,
        shade: 192,
    };
    const MARK: Self = Self {
        width: 1.,
        halo: 0.75,
        alpha: 255,
        shade: 160,
    };
    const HOVER: Self = Self {
        width: 1.,
        halo: 0.75,
        alpha: 192,
        shade: 122,
    };
}

/// A line made ready for one view: whole surface pixels wide, and placed so
/// that a straight edge fills whole pixels.
struct Pen<'a> {
    view: &'a View,
    line: Line,
    width: f32,
    under: f32,
    /// A line an odd number of pixels wide runs through the middle of a pixel.
    nudge: f64,
}

impl<'a> Pen<'a> {
    fn new(line: Line, view: &'a View) -> Self {
        let whole = |points: f64| (points * view.density).round().max(1.);
        let (width, halo) = (whole(line.width), whole(line.halo));
        Self {
            view,
            line,
            width: width as f32,
            under: (width + 2. * halo) as f32,
            nudge: if width % 2. == 1. { 0.5 } else { 0. },
        }
    }

    /// Straight edges, with each corner moved to the nearest pixel.
    fn polygon(&self, raster: &Canvas, points: &[[f64; 2]], closed: bool) {
        let snap = |v: f64| (v - self.nudge).round() + self.nudge;
        let placed: Vec<_> = points
            .iter()
            .map(|&point| self.view.place(point).map(snap))
            .collect();
        self.stroke(raster, &polygon(&placed, closed));
    }

    fn draw(&self, raster: &Canvas, stroke: Stroke<'_, &str>) {
        match stroke {
            Stroke::Segment(points) => self.polygon(raster, &points, false),
            Stroke::ClosedPolygon(points) => self.polygon(raster, points, true),
            Stroke::Path(data) => {
                if let Some(path) = Path::from_svg(data) {
                    self.stroke(raster, &path.with_transform(&self.view.matrix()));
                }
            }
        }
    }

    fn stroke(&self, raster: &Canvas, path: &Path) {
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_style(paint::Style::Stroke);
        paint.set_stroke_join(paint::Join::Round);
        paint.set_stroke_width(self.under);
        paint.set_color(Color::from_argb(self.line.shade, 14, 26, 43));
        raster.draw_path(path, &paint);
        paint.set_stroke_width(self.width);
        paint.set_color(Color::from_argb(self.line.alpha, 170, 210, 245));
        raster.draw_path(path, &paint);
    }
}

/// A small square on each corner of the box, as Figma draws them. The sides of
/// the box are held along their whole length and need no mark of their own.
struct Handles;

impl Handles {
    /// The side of a square, in points.
    const SIDE: f64 = 7.;
    /// Room a square needs beyond its corner, in points.
    const ROOM: f64 = 6.;

    fn draw(raster: &Canvas, corners: &[[f64; 2]; 4], view: &View) {
        // A whole and odd number of pixels, so a square sits on its corner.
        let side = ((Self::SIDE * view.density / 2.).floor() * 2. + 1.) as f32;
        let border = (view.density.round().max(1.)) as f32;
        for &corner in corners {
            let [x, y] = view.place(corner).map(|v| v.floor() as f32 + 0.5);
            let half = side / 2.;
            let square = skia_safe::Rect::from_ltrb(x - half, y - half, x + half, y + half);
            let mut paint = Paint::default();
            paint.set_anti_alias(false);
            paint.set_style(paint::Style::Fill);
            paint.set_color(Color::from_argb(255, 14, 26, 43));
            raster.draw_rect(square, &paint);
            paint.set_color(Color::from_argb(255, 235, 244, 252));
            raster.draw_rect(square.with_inset((border, border)), &paint);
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
            composition_quad: Some(quad),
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
            &View::picture([32, 24]),
        )?
        .unwrap();
        assert_eq!(image.origin, [6, 1]);
        assert_eq!(image.size, [26, 23]);
        assert_eq!(pixel(&image, 14, 4), [170, 210, 245, 255]);
        assert_eq!(pixel(&image, 14, 12), [0, 0, 0, 0]);
        geometry.visibility = Visibility::Disabled;
        assert!(render_selection(&[geometry], None, None, &View::picture([32, 24]))?.is_none());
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
        let image = render_selection(std::slice::from_ref(&geometry), None, None, &view)?.unwrap();
        // The box lands on x -30..70 and y 32..107. The surface cuts three of its sides.
        assert_eq!(image.origin, [0, 24]);
        assert_eq!(image.size, [60, 66]);
        // Its top edge is three pixels of line with two dark ones on each side.
        let rows = |keep: fn([u8; 4]) -> bool| -> Vec<u32> {
            (0..image.size[1])
                .filter(|&y| keep(pixel(&image, 20, y as usize)))
                .map(|y| y + image.origin[1])
                .collect()
        };
        assert_eq!(rows(|pixel| pixel == [170, 210, 245, 255]), [31, 32, 33]);
        assert_eq!(rows(|pixel| pixel[3] != 0), [29, 30, 31, 32, 33, 34, 35]);
        // The same box in picture pixels has a line two pixels wide.
        let plain = render_selection(&[geometry], None, None, &View::picture([32, 24]))?.unwrap();
        let light = (0..plain.size[1] as usize)
            .filter(|&y| pixel(&plain, 14, y) == [170, 210, 245, 255])
            .count();
        assert_eq!(light, 4);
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
            assert!(render_selection(&[], None, None, &broken).is_err());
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
        let hovered =
            render_selection(&[], Some(&geometry), None, &View::picture([64, 32]))?.unwrap();
        assert!(lit(&hovered, 20, 20) && lit(&hovered, 20, 10));
        assert!(!lit(&hovered, 44, 4) && !lit(&hovered, 4, 16));
        Ok(())
    }
}
