//! Paint the selection outline independently of the film picture. A host draws
//! its own pointer gestures, such as the marquee.
//!
//! The outline is drawn in the pixels of the surface that shows it, so a line
//! keeps its width and stays sharp however far the picture is zoomed.
use super::{LayerGeometry, Outline};
use crate::render::{
    interface::{InterfacePainter, filled, rgb},
    ncf::path_data,
};
use anyhow::{Result, ensure};
use nothing_editor_hud::primitives::{Emphasis, Outline as HudOutline, Stroke, StrokeRole};
use nothing_editor_hud::{Measurements, SnapGuide};
use nothing_picture::{
    self as picture, Bounds, Cap, Color, Group, Items, Join, Mask, Place, Rule, Shared,
    vector::minus,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

mod guide;
mod pill;
mod size_meter;

const SELECTION_COLOR: Color = rgb(37, 99, 235);
const SECONDARY_COLOR: Color = rgb(96, 165, 250);
const WHITE: Color = rgb(255, 255, 255);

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

    /// The same for everything at once.
    fn picture_place(&self) -> Place {
        Place::scaled([self.scale; 2]).moved(self.origin)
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

    fn draw(&self, items: &mut Items, view: &View) {
        let density = view.density;
        if let Some(point) = self.pivot {
            let place = Place::HERE.moved(view.place(point));
            let r = (if self.active_pivot { 7. } else { 5. }) * density;
            let mut pen = picture::Pen::default();
            for [from, to] in [[[-r, 0.], [r, 0.]], [[0., -r], [0., r]]] {
                pen.start(from);
                pen.line(to);
            }
            let cross = picture::Outline::Trace(pen.finish(Rule::NonZero));
            let circle = picture::Outline::Ellipse(square(r));
            for (color, width) in [(WHITE, 3.), (SELECTION_COLOR, 1.25)] {
                let stroke = smooth(width * density);
                items.push(place, filled(cross.stroked(&stroke), color));
                if self.active_pivot {
                    items.push(place, filled(circle.stroked(&stroke), color));
                }
            }
        }
        if let Some(point) = self.anchor {
            let place = Place::HERE.moved(view.place(point));
            let r = 5. * density;
            let diamond = polygon([[-r, 0.], [0., -r], [r, 0.], [0., r]]);
            items.push(place, filled(diamond.stroked(&smooth(2. * density)), WHITE));
            items.push(place, filled(diamond, rgb(169, 82, 0)));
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
    painter: &mut InterfacePainter,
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
    let mut items = Items::default();
    if let Some(outline) = hover {
        draw_outline(&mut items, view, outline.hud(), Emphasis::Hover);
    }
    for outline in selected {
        draw_outline(&mut items, view, outline, Emphasis::Selection);
    }
    if let Some(envelope) = extras.envelope {
        Pen::new(Line::SELECTED, view).polygon(&mut items, envelope);
    }
    guide::draw_alignment(&mut items, view, extras.alignment);
    if let Some(spacing) = spacing {
        spacing.draw(&mut items, view);
    }
    if let Some(corners) = handles {
        Handles::draw(&mut items, corners, view);
    }
    guide::draw_anchors(&mut items, view, extras.alignment);
    if let Some(meter) = meter {
        meter.draw(&mut items);
    }
    points.draw(&mut items, view);
    let rgba = painter.paint(&items, origin, size)?;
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
    items: &mut Items,
    view: &View,
    outline: HudOutline<'a, impl ExactSizeIterator<Item = Stroke<'a, &'a str>>>,
    emphasis: Emphasis,
) {
    let style = outline.style(emphasis);
    let pen = |role| Pen::new(Line::for_role(role), view);
    if let Some(role) = style.boundary {
        pen(role).draw(items, Stroke::ClosedPolygon(outline.boundary));
    }
    if let Some(role) = style.details {
        let group = items.open();
        let pen = pen(role);
        for stroke in outline.details {
            pen.draw(items, stroke);
        }
        let window = outline.detail_clip.iter().map(|&corner| view.place(corner));
        let mask = Mask::Outline {
            place: Place::HERE,
            outline: Shared::new(polygon(window)),
        };
        let about = Group {
            mask: Some(mask),
            ..Group::default()
        };
        items.close(group, Place::HERE, about);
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
    width: f64,
    /// A line an odd number of pixels wide runs through the middle of a pixel.
    nudge: f64,
}

impl<'a> Pen<'a> {
    fn new(line: Line, view: &'a View) -> Self {
        let width = (line.width * view.density).round().max(1.);
        Self {
            view,
            line,
            width,
            nudge: if width % 2. == 1. { 0.5 } else { 0. },
        }
    }

    fn place(&self, point: [f64; 2]) -> [f64; 2] {
        self.view
            .place(point)
            .map(|v| (v - self.nudge).round() + self.nudge)
    }

    /// Straight edges, with each corner moved to the nearest pixel.
    fn polygon(&self, items: &mut Items, corners: &[[f64; 2]]) {
        let placed: Vec<_> = corners.iter().map(|&corner| self.place(corner)).collect();
        let next = placed.iter().cycle().skip(1);
        let edges = || placed.iter().zip(next.clone());
        if edges().any(|(from, to)| from[0] != to[0] && from[1] != to[1]) {
            return self.stroke(items, &polygon(placed), smooth(self.width));
        }
        // Each edge fills the pixels of its corners as well. One without a
        // length shows nothing.
        let mut pen = picture::Pen::default();
        for (from, to) in edges().filter(|(from, to)| from != to) {
            pen.start(*from);
            pen.line(*to);
        }
        let edges = picture::Outline::Trace(pen.finish(Rule::NonZero));
        let stroke = picture::Stroke {
            cap: Cap::Square,
            ..smooth(self.width)
        };
        self.stroke(items, &edges, stroke);
    }

    /// Where a line begins and where it ends. One that is upright or level
    /// fills whole pixels, from its left or upper end up to the pixel in which
    /// it ends.
    fn ends(&self, segment: [[f64; 2]; 2]) -> [[f64; 2]; 2] {
        let mut ends = segment.map(|point| self.place(point));
        for axis in [0, 1] {
            if ends[0][1 - axis] == ends[1][1 - axis] {
                for end in &mut ends {
                    end[axis] -= self.nudge;
                }
            }
        }
        ends
    }

    fn segment(&self, items: &mut Items, segment: [[f64; 2]; 2]) {
        let [from, to] = self.ends(segment);
        let mut pen = picture::Pen::default();
        pen.start(from);
        pen.line(to);
        let line = picture::Outline::Trace(pen.finish(Rule::NonZero));
        self.stroke(items, &line, smooth(self.width));
    }

    /// A secondary guide uses fixed-length dashes at every preview scale. It is
    /// upright or level, and each dash fills whole pixels.
    fn dashed(&self, items: &mut Items, segment: [[f64; 2]; 2]) {
        let [from, to] = self.ends(segment);
        let axis = usize::from(from[0] == to[0]);
        let far = minus(to, from)[axis];
        let [dash, step] = [3., 5.].map(|points| points * self.view.density);
        // Zoomed in far it can have millions of them, and few are in view.
        let edges = [0., f64::from(self.view.size[axis])];
        let seen = edges.map(|edge| (edge - from[axis]) * far.signum());
        let first = (seen[0].min(seen[1]) / step).floor().max(0.);
        let end = seen[0].max(seen[1]).min(far.abs());
        let mut pen = picture::Pen::default();
        let mut start = first * step;
        while start < end {
            for (is_end, along) in [(false, start), (true, start + dash)] {
                let mut at = from;
                at[axis] += (along.min(far.abs()) * far.signum()).round();
                if is_end { pen.line(at) } else { pen.start(at) }
            }
            start += step;
        }
        let dashes = picture::Outline::Trace(pen.finish(Rule::NonZero));
        self.stroke(items, &dashes, smooth(self.width));
    }

    fn draw(&self, items: &mut Items, stroke: Stroke<'_, &str>) {
        match stroke {
            Stroke::Segment(points) => self.segment(items, points),
            Stroke::ClosedPolygon(points) => self.polygon(items, points),
            Stroke::Path(data) => {
                if let Ok(path) = path_data::draw(data, Rule::NonZero) {
                    let path = path.outline.placed(&self.view.picture_place());
                    self.stroke(items, &path, smooth(self.width));
                }
            }
        }
    }

    fn stroke(&self, items: &mut Items, path: &picture::Outline, stroke: picture::Stroke) {
        items.push(Place::HERE, filled(path.stroked(&stroke), self.line.color));
    }
}

/// White square grips edged in selection blue. The hit regions are separate.
struct Handles;

impl Handles {
    /// The side of a square, in points.
    const SIDE: f64 = 8.;
    /// Room a square needs beyond its corner, in points.
    const ROOM: f64 = 6.;

    fn draw(items: &mut Items, corners: &[[f64; 2]; 4], view: &View) {
        let side = (Self::SIDE * view.density).round().max(3.);
        let border = view.density.round().max(1.);
        let phase = (side % 2.) / 2.;
        let [first, next, ..] = *corners;
        let angle = (next[1] - first[1]).atan2(next[0] - first[0]).to_degrees() % 90.;
        let turned = Place::turned(if angle.abs() > 1e-8 { angle } else { 0. });
        for &corner in corners {
            let at = view.place(corner).map(|at| (at - phase).round() + phase);
            let place = turned.moved(at);
            for (half, color) in [(side / 2., SELECTION_COLOR), (side / 2. - border, WHITE)] {
                items.push(place, filled(picture::Outline::from(square(half)), color));
            }
        }
    }
}

/// A square around the zero point.
fn square(half: f64) -> Bounds {
    Bounds {
        min: [-half; 2],
        max: [half; 2],
    }
}

fn polygon(corners: impl IntoIterator<Item = [f64; 2]>) -> picture::Outline {
    let mut pen = picture::Pen::default();
    pen.polygon(corners);
    picture::Outline::Trace(pen.finish(Rule::NonZero))
}

/// A line so many pixels wide, with round corners.
fn smooth(width: f64) -> picture::Stroke {
    picture::Stroke {
        width,
        cap: Cap::Butt,
        join: Join::Round,
        limit: 4.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{LayerRef, Mark, Visibility};

    /// The same with a painter of its own.
    fn render_selection(
        geometries: &[LayerGeometry],
        hovered: Option<&LayerGeometry>,
        handles: Option<&[[f64; 2]; 4]>,
        extras: Extras<'_>,
        view: &View,
    ) -> Result<Option<HudImage>> {
        let mut painter = InterfacePainter::default();
        super::render_selection(geometries, hovered, handles, extras, view, &mut painter)
    }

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
        let tiny = boxed(
            [[10., 5.], [10.2, 5.], [10.2, 5.1], [10., 5.1]],
            Vec::new(),
            [0., 0., 32., 24.],
        );
        let image = render_selection(
            &[tiny],
            None,
            None,
            Extras::default(),
            &View::picture([32, 24]),
        )?
        .unwrap();
        assert!(image.rgba.iter().all(|byte| *byte == 0));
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

    /// How much of a pixel lies on a line of this width through these points.
    /// Both of its ends are flat. What is right of `edge` doesn't count.
    fn covered(points: &[[f64; 2]], width: f64, edge: f64, pixel: [u32; 2]) -> f64 {
        let last = points.len() - 2;
        // How far a point is from a part of the line, and whether it is past an
        // end.
        let away = |part: usize, [x, y]: [f64; 2]| {
            let [from, to] = [points[part], points[part + 1]];
            let (along, way) = (
                [to[0] - from[0], to[1] - from[1]],
                [x - from[0], y - from[1]],
            );
            let share = (way[0] * along[0] + way[1] * along[1])
                / (along[0] * along[0] + along[1] * along[1]);
            let is_past = part == 0 && share < 0. || part == last && share > 1.;
            let share = share.clamp(0., 1.);
            let far = (way[0] - share * along[0]).hypot(way[1] - share * along[1]);
            (far, is_past)
        };
        let at = |sample: [f64; 2]| [0, 1].map(|axis| f64::from(pixel[axis]) + sample[axis]);
        let is_near = |part: &usize| away(*part, at([0.5; 2])).0 < width / 2. + 1.;
        let near: Vec<_> = (0..=last).filter(is_near).collect();
        let samples = (0..64).map(|sample| [sample % 8, sample / 8]);
        let covered = samples.filter(|&sample| {
            let at = at(sample.map(|step| (f64::from(step) + 0.5) / 8.));
            let mut parts = near.iter().map(|&part| away(part, at));
            at[0] < edge && parts.any(|(far, is_past)| !is_past && far <= width / 2.)
        });
        covered.count() as f64 / 64.
    }

    #[test]
    fn a_curved_contour_and_a_slanted_baseline_cover_what_their_lines_cross() -> Result<()> {
        let bend = [[12., 30.], [20., 2.], [60., 50.], [70., 10.]];
        let contour = Mark::Contour {
            d: "M12 30C20 2 60 50 70 10".into(),
        };
        let slanted = [[10.5, 44.5], [80.5, 36.5]];
        let baseline = Mark::Baseline {
            from: slanted[0],
            to: slanted[1],
        };
        let curve = (0..=60).map(|step| {
            let share = f64::from(step) / 60.;
            let mut points = bend.to_vec();
            while points.len() > 1 {
                let between = |ends: &[[f64; 2]]| {
                    [0, 1].map(|axis| ends[0][axis] + (ends[1][axis] - ends[0][axis]) * share)
                };
                points = points.windows(2).map(between).collect();
            }
            points[0]
        });
        let curve: Vec<_> = curve.collect();
        let marks = vec![contour, baseline];
        for density in [1., 2.] {
            let view = View {
                scale: density,
                density,
                ..View::picture([96, 56].map(|side| side * density as u32))
            };
            // The second window ends in the middle of both.
            for edge in [96., 52.25] {
                let window = [0., 0., edge, 56.];
                let geometry = boxed(box_corners([2., 2., 92., 52.]), marks.clone(), window);
                let geometry = [geometry];
                let show = |selected, hovered| {
                    let image =
                        render_selection(selected, hovered, None, Extras::default(), &view)?;
                    anyhow::Ok(image.unwrap())
                };
                let selected = show(&geometry, None)?;
                let hovered = show(&[], Some(&geometry[0]))?;
                for (image, width) in [(selected, density), (hovered, 2. * density)] {
                    // A straight line goes from one pixel's middle to another's, or
                    // from corner to corner if its width is even.
                    let nudge = width % 2. / 2.;
                    let on_pixel = |at: f64| (at - nudge).round() + nudge;
                    let curve = curve.iter().map(|point| point.map(|at| at * density));
                    let slanted = slanted.map(|end| end.map(|at| on_pixel(at * density)));
                    let lines = [curve.collect(), slanted.to_vec()];
                    let inside = [4, 4, 90, 50].map(|at| at * density as u32);
                    for y in inside[1]..inside[3] {
                        for x in inside[0]..inside[2] {
                            let edge = edge * density;
                            let share = |line: &Vec<_>| covered(line, width, edge, [x, y]);
                            let expected = share(&lines[0]).max(share(&lines[1]));
                            let [red, green, blue, alpha] = surface_pixel(&image, x, y);
                            let far = (f64::from(alpha) / 255. - expected).abs();
                            assert!(far < 0.1, "{alpha} at {x}, {y}, not {expected}");
                            if alpha == 255 {
                                assert_eq!([red, green, blue], [96, 165, 250]);
                            }
                        }
                    }
                }
            }
        }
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

    /// The same, and clear where the tile has ended.
    fn pixel_or_clear(image: &HudImage, x: u32, y: u32) -> [u8; 4] {
        let is_on = |axis: usize, at: u32| {
            let start = image.origin[axis];
            (start..start + image.size[axis]).contains(&at)
        };
        if is_on(0, x) && is_on(1, y) {
            surface_pixel(image, x, y)
        } else {
            [0; 4]
        }
    }

    #[test]
    fn grips_are_white_squares_with_blue_edges_that_turn_with_the_box() -> Result<()> {
        for (density, degrees) in [(1., 0.), (1., 30.), (2., 30.)] {
            let (sin, cos) = f64::to_radians(degrees).sin_cos();
            // So far along the box and down it, from its middle.
            let at = |[along, down]: [f64; 2]| {
                [
                    60. + along * cos - down * sin,
                    50. + along * sin + down * cos,
                ]
            };
            let quad = box_corners([-30., -18., 30., 18.]).map(at);
            let view = View {
                scale: density,
                density,
                ..View::picture([120, 100].map(|side| side * density as u32))
            };
            let geometry = boxed(quad, Vec::new(), [0., 0., 120., 100.]);
            let image = render_selection(&[geometry], None, Some(&quad), Extras::default(), &view)?
                .unwrap();
            let inward = [[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]];
            for (corner, inward) in quad.into_iter().zip(inward) {
                let center = corner.map(|at| (at * density).round());
                // A line as long as it is wide is a square.
                let square = |points: f64, pixel| {
                    let half = points / 2. * density;
                    let end = |far: f64| [center[0] + far * cos, center[1] + far * sin];
                    covered(&[end(-half), end(half)], 2. * half, f64::INFINITY, pixel)
                };
                let reach = 6 * density as u32;
                let [across, down] = center.map(|at| at as u32 - reach..at as u32 + reach);
                for pixel in down.flat_map(|y| across.clone().map(move |x| [x, y])) {
                    let [edge, middle] = [8., 6.].map(|points| square(points, pixel));
                    // The lines of the box begin here and lie under the grip.
                    let [x, y] = [0, 1].map(|axis| f64::from(pixel[axis]) + 0.5 - center[axis]);
                    let along = (x * cos + y * sin) * inward[0];
                    let down = (y * cos - x * sin) * inward[1];
                    let is_line = |to: f64, side: f64| to > 0. && side.abs() < 2. * density;
                    if edge < 1. && (is_line(along, down) || is_line(down, along)) {
                        continue;
                    }
                    let [red, .., alpha] = surface_pixel(&image, pixel[0], pixel[1]);
                    let shown = f64::from(alpha) / 255.;
                    let light = f64::from(red) / 255. * shown;
                    let expected = middle + (1. - middle) * edge * 37. / 255.;
                    assert!(
                        (shown - edge).abs() < 0.1 && (light - expected).abs() < 0.1,
                        "{alpha} and {red} at {pixel:?}, not {edge} and {expected}"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn the_size_is_white_on_blue_below_the_box_and_as_large_at_every_scale() -> Result<()> {
        let quad = box_corners([60., 10., 100., 30.]);
        let geometry = LayerGeometry {
            composition_quad: Some(quad),
            ..boxed(quad, Vec::new(), [0., 0., 160., 80.])
        };
        // What lies below the middle of the box, on a dense display.
        let label = |scale: f64| {
            let view = View {
                scale,
                density: 2.,
                ..View::picture([160, 80].map(|side| side * scale as u32))
            };
            let geometry = std::slice::from_ref(&geometry);
            let image = render_selection(geometry, None, None, Extras::default(), &view)?.unwrap();
            let [middle, edge] = [80., 30.].map(|at| (at * scale) as u32);
            let row = |down| {
                let across = middle - 70..middle + 70;
                let pixels = across.map(|x| pixel_or_clear(&image, x, edge + down));
                pixels.collect::<Vec<_>>()
            };
            anyhow::Ok((2..50).map(row).collect::<Vec<_>>())
        };
        let rows = label(1.)?;
        assert_eq!(rows, label(3.)?);
        // Six points below the edge it is eighteen high.
        let has = |color: [u8; 4]| {
            let rows = rows.iter().zip(2..).filter(|(row, _)| row.contains(&color));
            rows.map(|(_, at)| at).collect::<Vec<u32>>()
        };
        assert_eq!(has([37, 99, 235, 255]), (12..48).collect::<Vec<_>>());
        assert!(rows[..10].iter().flatten().all(|&pixel| pixel == [0; 4]));
        let letters = has([255; 4]);
        assert!(letters.len() > 10 && letters[0] > 16 && letters[letters.len() - 1] < 44);
        Ok(())
    }

    #[test]
    fn a_selection_out_of_view_has_no_tile() -> Result<()> {
        // The surface shows 5 to 55 across and -3 to 37 down of the picture.
        let view = View {
            scale: 2.,
            origin: [-10., 6.],
            ..View::picture([100, 80])
        };
        let is_shown = |[left, top]: [f64; 2]| {
            let quad = box_corners([left, top, left + 10., top + 10.]);
            let geometry = LayerGeometry {
                composition_quad: Some(quad),
                ..boxed(quad, Vec::new(), [-100., -100., 200., 200.])
            };
            let image = render_selection(&[geometry], None, Some(&quad), Extras::default(), &view)?;
            anyhow::Ok(image.is_some())
        };
        assert!(is_shown([20., 15.])?);
        // The size below the last one would still reach into view.
        for out in [
            [-20., 10.],
            [70., 10.],
            [20., 50.],
            [20., -30.],
            [20., -18.],
        ] {
            assert!(!is_shown(out)?, "{out:?}");
        }
        Ok(())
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
        let draw = |density| {
            let extras = Extras {
                measurement: Measurements::between(selection, target),
                ..Extras::default()
            };
            let view = View {
                density,
                ..View::picture([180, 110])
            };
            render_selection(std::slice::from_ref(&a), Some(&b), None, extras, &view)
        };
        let image = draw(1.)?.unwrap();
        let red = [239, 68, 68, 255];
        assert_eq!(surface_pixel(&image, 22, 15), [37, 99, 235, 255]);
        assert_eq!(surface_pixel(&image, 98, 29), red);
        assert_eq!(surface_pixel(&image, 125, 30), red);
        assert_eq!(surface_pixel(&image, 125, 33), [0; 4]);
        assert_eq!(surface_pixel(&image, 154, 70), red);
        assert_eq!(surface_pixel(&image, 88, 45), red);

        // A dash of 3.75 pixels fills three or four of them, one every 6.25.
        let image = draw(1.25)?.unwrap();
        let line: Vec<_> = (30..52).map(|y| surface_pixel(&image, 125, y)).collect();
        assert!(line.iter().all(|&pixel| pixel == red || pixel == [0; 4]));
        let lengths = line.chunk_by(|a, b| a == b).map(<[_]>::len);
        assert_eq!(lengths.collect::<Vec<_>>(), [3, 2, 4, 3, 3, 3, 4]);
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
