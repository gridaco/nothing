//! Lower plane-local artwork with the 2D renderer before resolving spatial visibility.
use super::{Context, attachments, filters, needs_destination};
use crate::graphics::attachment::Host;
use crate::sample::Sample;
use crate::xml::UnqualifiedAttributes;
use base64::{Engine, engine::general_purpose::STANDARD};
use kurbo::{Affine, Rect};
use resvg::{tiny_skia, usvg};
use roxmltree::Node;

#[path = "../../../../shared/perspective.rs"]
mod perspective;

#[derive(Clone)]
pub(super) enum Camera<'a, 'i> {
    Planar(String),
    Spatial(Node<'a, 'i>),
}

impl Context<'_> {
    pub(super) fn validate_camera_fields(
        &self,
        camera: Node,
        projection: &str,
    ) -> Result<(), String> {
        let allowed = match projection {
            "2d" => &["center-x", "center-y", "zoom"][..],
            "perspective" => &[
                "position-x",
                "position-y",
                "position-z",
                "rotate-x",
                "rotate-y",
                "clip-near",
                "clip-far",
                "focal-length-mm",
                "sensor-width-mm",
                "f-stop",
                "focus-distance",
            ][..],
            _ => return Err(self.error(camera, "unsupported camera projection")),
        };
        let authored = |name: &str| {
            camera.has_unqualified_attribute(name)
                || camera.children().any(|child| {
                    child.has_tag_name("animate")
                        && child.unqualified_attribute("attributeName") == Some(name)
                })
        };
        for name in [
            "center-x",
            "center-y",
            "zoom",
            "position-x",
            "position-y",
            "position-z",
            "rotate-x",
            "rotate-y",
            "clip-near",
            "clip-far",
            "focal-length-mm",
            "sensor-width-mm",
            "f-stop",
            "focus-distance",
        ] {
            if !allowed.contains(&name) && authored(name) {
                return Err(self.error(
                    camera,
                    &format!("{name} is invalid for a {projection} camera"),
                ));
            }
        }
        Ok(())
    }

    pub(super) fn spatial_camera(
        &self,
        root: Node,
        camera_node: Node,
        sample: &Sample,
    ) -> Result<perspective::Camera, String> {
        let (w, h) = self.viewport;
        let positive = |v| v > 0.0;
        let number = |name, default, valid: fn(f64) -> bool| {
            sample
                .spatial_scalar(camera_node, name, default, valid)
                .map_err(|e| self.error(camera_node, &e))
        };
        let ordinary = |name, default| number(name, default, |_| true);
        let camera = perspective::Camera {
            position: [
                ordinary("position-x", w / 2.0)?,
                ordinary("position-y", h / 2.0)?,
                ordinary("position-z", 1000.0)?,
            ],
            rotation: [
                ordinary("rotate-x", 0.0)?,
                ordinary("rotate-y", 0.0)?,
                ordinary("roll", 0.0)?,
            ],
            focal_length_mm: number("focal-length-mm", 50.0, positive)?,
            sensor_width_mm: number("sensor-width-mm", 36.0, positive)?,
            f_stop: number("f-stop", 0.0, |v| v >= 0.0)?,
            focus_distance: number("focus-distance", 1000.0, positive)?,
            meters_per_unit: sample
                .spatial_scalar(root, "meters-per-unit", 0.001, positive)
                .map_err(|e| self.error(root, &e))?,
            clip_near: number("clip-near", 0.1, positive)?,
            clip_far: number("clip-far", 100000.0, positive)?,
        };
        camera.validate().map_err(|e| self.error(camera_node, &e))?;
        Ok(camera)
    }

    pub(super) fn spatial_scene(
        &mut self,
        root: Node,
        camera_node: Node,
        color: [f64; 4],
    ) -> Result<String, String> {
        if let Some(child) = root.children().find(|&node| attachments::drawable(node)) {
            return Err(self.error(child, "spatial scenes require root drawables to be planes"));
        }
        let camera = self.spatial_camera(root, camera_node, &self.sample)?;
        let (w, h) = self.viewport;
        let width = w.ceil() as usize;
        let height = h.ceil() as usize;
        let size = pixmap_size(width, height).map_err(|e| self.error(root, &e))?;
        let alpha = color[3];
        let background = [
            byte(color[0] * alpha),
            byte(color[1] * alpha),
            byte(color[2] * alpha),
            byte(alpha),
        ];
        let mut planes = Vec::new();
        for node in root.children().filter(|n| n.has_tag_name("plane")) {
            let number = |name| {
                self.sample
                    .spatial_scalar(node, name, 0.0, |_| true)
                    .map_err(|e| self.error(node, &e))
            };
            let pose = perspective::PlanePose {
                translation: [
                    number("translate-x")?,
                    number("translate-y")?,
                    number("translate-z")?,
                ],
                rotation: [number("rotate-x")?, number("rotate-y")?, number("rotate")?],
            };
            if let Some(texture) = self.plane_texture(node)? {
                planes.push(perspective::Plane { pose, texture });
            }
        }
        let image = perspective::render(&camera, [w, h], [width, height], &planes, background)
            .map_err(|e| self.error(root, &e))?;
        let pixmap = tiny_skia::Pixmap::from_vec(image, size)
            .ok_or_else(|| self.error(root, "invalid spatial scene image"))?;
        let png = pixmap
            .encode_png()
            .map_err(|e| self.error(root, &e.to_string()))?;
        let href = STANDARD.encode(png);
        Ok(format!(
            r#"<image width="{w}" height="{h}" preserveAspectRatio="none" href="data:image/png;base64,{href}"/>"#
        ))
    }

    fn plane_texture(&mut self, node: Node) -> Result<Option<perspective::Texture>, String> {
        // A plane has no containing rectangle. Measure the lowered paint, including
        // source-filter overflow, before assigning a raster extent in local space.
        let host = Host::empty();
        let uses_destination = node.descendants().any(needs_destination);
        self.measuring_plane = uses_destination;
        let artwork = self.in_scope(None, |ctx| ctx.children(node, &host));
        self.measuring_plane = false;
        let mut artwork = artwork?;
        let Some(ink) = filters::source_bounds(&artwork).map_err(|e| self.error(node, &e))? else {
            return Ok(None);
        };
        let ink = ink.inflate(2.0, 2.0);
        let bounds = Rect::new(ink.x0.floor(), ink.y0.floor(), ink.x1.ceil(), ink.y1.ceil());
        if !bounds.is_finite() || !bounds.width().is_finite() || !bounds.height().is_finite() {
            return Err(self.error(node, "plane artwork exceeds preview precision"));
        }
        let pixels_per_unit = 2.0_f64
            .min(8192.0 / bounds.width().max(bounds.height()))
            .min((16_000_000.0 / bounds.area()).sqrt());
        let width = (bounds.width() * pixels_per_unit).ceil() as usize;
        let height = (bounds.height() * pixels_per_unit).ceil() as usize;
        let size = pixmap_size(width, height).map_err(|e| self.error(node, &e))?;
        let (x, y) = (bounds.x0, bounds.y0);
        if uses_destination {
            let previous =
                std::mem::replace(&mut self.backdrop_viewport, (width as f64, height as f64));
            let local_to_pixels = Affine::scale(pixels_per_unit) * Affine::translate((-x, -y));
            let result = self.in_scope(Some(local_to_pixels), |ctx| ctx.children(node, &host));
            self.backdrop_viewport = previous;
            artwork = result?;
        }
        let (view_width, view_height) = (
            width as f64 / pixels_per_unit,
            height as f64 / pixels_per_unit,
        );
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{x} {y} {view_width} {view_height}" preserveAspectRatio="none">{artwork}</svg>"#
        );
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default())
            .map_err(|e| self.error(node, &format!("plane raster: {e}")))?;
        let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
            .ok_or_else(|| self.error(node, "invalid plane raster size"))?;
        resvg::render(
            &tree,
            tiny_skia::Transform::identity(),
            &mut pixmap.as_mut(),
        );
        Ok(Some(perspective::Texture {
            origin: [x, y],
            pixels_per_unit,
            width,
            height,
            rgba: pixmap.take(),
        }))
    }
}

fn pixmap_size(width: usize, height: usize) -> Result<tiny_skia::IntSize, String> {
    if width.saturating_mul(height) > 64_000_000 {
        return Err("spatial preview raster exceeds the pixel limit".into());
    }
    let size = u32::try_from(width)
        .ok()
        .zip(u32::try_from(height).ok())
        .and_then(|(width, height)| tiny_skia::IntSize::from_wh(width, height));
    size.ok_or_else(|| "invalid spatial preview raster size".into())
}

fn byte(unit: f64) -> u8 {
    (unit * 255.0).round() as u8
}
