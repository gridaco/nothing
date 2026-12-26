use super::{LayerGeometry, SELECTION_COLOR, View, intersects_view, pill::Pill};
use nothing_editor_hud::SizeMeter;

pub(super) fn for_selection(
    geometries: &[LayerGeometry],
    envelope: Option<&[[f64; 2]; 4]>,
    view: &View,
) -> Option<Pill> {
    let meter = if let Some(&quad) = envelope {
        if !intersects_view(quad.map(|point| view.place(point)), view) {
            return None;
        }
        SizeMeter::from_quad(quad)?
    } else {
        let mut visible_in_view = false;
        let quads = geometries.iter().filter_map(|geometry| {
            let outline = geometry.visible_outline()?;
            visible_in_view |=
                intersects_view(outline.showing.iter().map(|&point| view.place(point)), view);
            geometry.composition_quad
        });
        let meter = SizeMeter::for_selection(quads)?;
        if !visible_in_view {
            return None;
        }
        meter
    };
    let pill = Pill::new(
        &meter.label(),
        view.place(meter.anchor),
        SELECTION_COLOR,
        view,
    )?
    .beyond_edge(meter.outward, meter.angle, 6. * view.density);
    intersects_view(pill.corners(), view).then_some(pill)
}
