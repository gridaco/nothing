//! Lays one texture over the picture.
use super::Gpu;
use crate::render::affine::SampledTransform;
use nothing_picture::{Alpha, Format};
use std::array;
use wgpu::util::DeviceExt;

/// What a texel means once the graphics card has read it. `layer.wgsl` knows
/// these numbers. The card itself takes a movie's frame out of sRGB. Of a
/// painted scene it hands out the bytes as they are.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum TexelColor {
    LinearPremultiplied = 0,
    SrgbPremultiplied = 1,
    LinearStraight = 2,
}

impl From<Format> for TexelColor {
    fn from(of_a_movie: Format) -> Self {
        match of_a_movie {
            Format::Color(Alpha::Straight) => Self::LinearStraight,
            Format::Color(Alpha::Opaque | Alpha::Premultiplied)
            | Format::Coverage
            | Format::Video => Self::LinearPremultiplied,
        }
    }
}

/// A texture, and how it lies in the picture.
pub(super) struct Layer<'a> {
    pub(super) texture: &'a wgpu::Texture,
    pub(super) color: TexelColor,
    /// Texels to each pixel of the layer. The layer begins in the upper left
    /// corner of the picture.
    pub(super) scale: [f32; 2],
    /// Where its pixels go from there.
    pub(super) transform: Option<SampledTransform>,
    /// Let the outermost texels go on around it.
    pub(super) clamp_edges: bool,
}

impl Gpu {
    pub(super) fn lay(
        &self,
        commands: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        layer: &Layer<'_>,
    ) {
        let texels = [layer.texture.width(), layer.texture.height()];
        let picture = [target.width(), target.height()];
        let Some([left, top, width, height]) = reach(texels, layer.scale, layer.transform, picture)
        else {
            return;
        };
        let exact = layer.transform.is_none() && layer.scale == [1.; 2];
        let transform = layer.transform.unwrap_or(SampledTransform::IDENTITY);
        let [inverse_x, inverse_y] = transform.inverse_rows();
        let numbers = [inverse_x, inverse_y, transform.map_point([0.; 2])];
        let numbers = numbers.as_flattened().iter().map(|&number| number as f32);
        let words: Vec<u8> = numbers
            .chain(layer.scale)
            .map(f32::to_bits)
            .chain([
                layer.color as u32,
                layer.clamp_edges.into(),
                exact.into(),
                0,
            ])
            .flat_map(u32::to_le_bytes)
            .collect();
        let uniform = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("how a layer lies"),
                contents: &words,
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a layer"),
            layout: &self.layer_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &layer.texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: uniform.as_entire_binding(),
                },
            ],
        });
        let view = target.create_view(&Default::default());
        let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lay a layer"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_scissor_rect(left, top, width, height);
        pass.set_pipeline(&self.layer_pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The pixels of a picture that a layer can reach: left, top, width, height.
fn reach(
    texels: [u32; 2],
    scale: [f32; 2],
    transform: Option<SampledTransform>,
    picture: [u32; 2],
) -> Option<[u32; 4]> {
    let mut min = [0.; 2];
    let mut max: [f64; 2] =
        array::from_fn(|axis| (f64::from(texels[axis]) / f64::from(scale[axis])).ceil());
    if let Some(transform) = transform {
        // Its colors mix with nothing up to half a pixel outside of it.
        let ([left, top], [right, bottom]) = ([-0.5; 2], max.map(|side| side + 0.5));
        let corners = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let corners = corners.map(|corner| transform.map_point(corner));
        min = array::from_fn(|axis| corners.iter().fold(f64::INFINITY, |n, c| n.min(c[axis])));
        max = array::from_fn(|axis| {
            corners
                .iter()
                .fold(f64::NEG_INFINITY, |n, c| n.max(c[axis]))
        });
    }
    let inside = |edge: f64, axis: usize| edge.clamp(0., picture[axis].into()) as u32;
    let [left, top] = array::from_fn(|axis| inside(min[axis].floor(), axis));
    let [right, bottom] = array::from_fn(|axis| inside(max[axis].ceil(), axis));
    (left < right && top < bottom).then(|| [left, top, right - left, bottom - top])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_reaches_the_pixels_that_its_colors_mix_into() {
        let picture = [100, 60];
        let still = |texels, scale| reach(texels, scale, None, picture);
        assert_eq!(still([30, 20], [1.; 2]), Some([0, 0, 30, 20]));
        // Two texels to a pixel, and no more than there is of the picture.
        assert_eq!(still([31, 200], [2.; 2]), Some([0, 0, 16, 60]));
        let moved = |by| {
            let transform = SampledTransform::around([0.; 2], 0., 1., by);
            reach([30, 20], [1.; 2], transform, picture)
        };
        assert_eq!(moved([10.25, 5.]), Some([9, 4, 32, 22]));
        assert_eq!(moved([-20., 50.]), Some([0, 49, 11, 11]));
        assert_eq!(moved([-31., 0.]), None);
        assert_eq!(moved([1e25, -1e25]), None);
        let turned = SampledTransform::around([0.; 2], 90., 1., [40., 10.]);
        let reached = reach([30, 20], [1.; 2], turned, picture);
        assert_eq!(reached, Some([19, 9, 22, 32]));
    }
}
