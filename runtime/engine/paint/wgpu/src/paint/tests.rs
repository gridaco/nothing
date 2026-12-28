//! Paints pictures on a device and compares every pixel with what the rules of
//! the description say.
mod artwork;
mod bent;
mod camera;
mod cost;
mod crisp;
mod crowded;
mod deep;
mod endless;
mod filters;
mod flat;
mod footage;
mod kept;
mod leaning;
mod look;
mod marks;
mod near;
mod past;
mod random;
mod soft;
mod space;
mod split;
mod strips;
mod tree;
mod wide;
mod windows;

use super::*;
use crate::{
    average::shifts,
    plan::Plan,
    testing::{device, device_with, is_software},
};
use nothing_picture::{
    Alpha, Bent, Blend, Bounds, Clip, Color, Content, Drawing, Effect, Fill, Format, Gradient,
    Grid, Group, Ink, Items, Kind, Mask, Merged, Mesh, Outline, Pixels, Place, Ramp, Reading, Rule,
    Sample, Scene, Shade, Shadow, Shape, Shared, Stop, Trace, Verb,
};
use std::sync::Arc;

/// Where the device looks in each pixel, see `passes.wgsl`.
const SAMPLES: [[f64; 2]; 4] = [
    [0.375, 0.125],
    [0.875, 0.375],
    [0.125, 0.625],
    [0.625, 0.875],
];

/// How much farther off a device may be that works in software, of 255. It
/// reads between the pixels of an image and mixes colors in whole bytes.
fn coarse() -> f64 {
    f64::from(u8::from(is_software(&device().0)))
}

/// The same for the driver that Windows brings, and zero for every other. It is
/// farther off, because it reads between two pixels in steps.
fn coarse_on_windows() -> f64 {
    let is_there = device().0.adapter_info().backend == wgpu::Backend::Dx12;
    if is_there { coarse() } else { 0. }
}

fn painter() -> Painter {
    painter_on(device())
}

fn painter_on((device, queue): &(wgpu::Device, wgpu::Queue)) -> Painter {
    Painter::new(device, queue)
}

fn painted(painter: &mut Painter, picture: &Picture, quality: Quality) -> Result<wgpu::Texture> {
    painter.paint(picture, quality, "test")
}

/// Where everything of a finished picture goes.
fn laid_out(painter: &mut Painter, plan: &Plan<'_>, room: Room) -> Layout {
    let looks = &mut painter.tools.workshop.looks;
    let kept = (&mut painter.textures, looks, &mut painter.lists.marks);
    let layout = Layout::new(plan, Quality::Finished, room, kept);
    layout.unwrap().expect("there is room")
}

/// The bytes of every pixel.
fn paint(painter: &mut Painter, picture: &Picture, quality: Quality) -> Vec<[u8; 4]> {
    let bytes = bytes(&painted(painter, picture, quality).unwrap());
    painter.finished().unwrap();
    bytes
}

/// Paint with only so much room.
fn within(
    painter: &mut Painter,
    picture: &Picture,
    quality: Quality,
    room: Room,
) -> Result<wgpu::Texture> {
    painter.paint_within((picture, picture.size), quality, "test", room)
}

/// Paint with room for only so many pixels.
fn squeezed(
    painter: &mut Painter,
    picture: &Picture,
    quality: Quality,
    room: u64,
) -> Result<wgpu::Texture> {
    within(painter, picture, quality, Room::of(room))
}

fn bytes(texture: &wgpu::Texture) -> Vec<[u8; 4]> {
    bytes_on(device(), texture)
}

fn bytes_on(
    (device, queue): &(wgpu::Device, wgpu::Queue),
    texture: &wgpu::Texture,
) -> Vec<[u8; 4]> {
    let (width, height) = (texture.width(), texture.height());
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |mapped| mapped.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap();
    (bytes.chunks(row as usize))
        .flat_map(|row| row[..width as usize * 4].as_chunks::<4>().0.to_vec())
        .collect()
}

/// How far beside an edge the device can look. It rounds corners to a part of
/// a pixel, and curves are cut into straight pieces.
const STRAIGHT: f64 = 0.006;
const ROUND: f64 = 0.022;

/// What a pixel should show: the average of the very points that the device
/// looks at. A point right beside an edge can show either side, so there is a
/// least and a most.
fn expected(picture: &Picture, quality: Quality, pixel: [u32; 2], slack: f64) -> [Shade; 2] {
    let shifts = shifts(quality.passes());
    let pixel = pixel.map(f64::from);
    let steps: &[f64] = if slack > 0. {
        &[0., -1., -0.5, 0.5, 1.]
    } else {
        &[0.]
    };
    let mut ends = [[0.; 4]; 2];
    for shift in &shifts {
        for sample in SAMPLES {
            let at = [0, 1].map(|axis| (sample[axis] - f64::from(shift[axis])).rem_euclid(1.));
            let shade = |across: f64, down: f64| {
                let by = [across * slack, down * slack];
                picture.at(Sample {
                    edges: [0, 1].map(|axis| pixel[axis] + at[axis] + by[axis]),
                    colors: pixel.map(|corner| corner + 0.5),
                    pixel: [[1., 0.], [0., 1.]],
                })
            };
            let here = shade(0., 0.);
            let around = (steps.iter()).flat_map(|&down| steps.iter().map(move |&x| (x, down)));
            let clear = around.skip(1).all(|(x, y)| shade(x, y) == here);
            let range = if clear { [here; 2] } else { [[0.; 4], [1.; 4]] };
            for (end, range) in ends.iter_mut().zip(range) {
                for (sum, part) in end.iter_mut().zip(range) {
                    *sum += part;
                }
            }
        }
    }
    ends.map(|end| end.map(|sum| sum / (shifts.len() * 4) as f64))
}

/// Paint a picture and look for the pixel that is farthest from what it should
/// show, if it is off by more than `allowed` of 255. Every layer rounds once,
/// because sheets hold bytes.
fn differs(
    painter: &mut Painter,
    picture: &Picture,
    quality: Quality,
    slack: f64,
    allowed: f64,
) -> Option<String> {
    let [width, _] = picture.size;
    let painted = paint(painter, picture, quality);
    let mut worst = (allowed, None);
    for (at, bytes) in (0..).zip(&painted) {
        let pixel = [at % width, at / width];
        let off = |slack| {
            let [least, most] =
                expected(picture, quality, pixel, slack).map(|shade| shade.map(|part| part * 255.));
            let off = (0..4).map(|part| {
                let painted = f64::from(bytes[part]);
                (least[part] - painted).max(painted - most[part])
            });
            (off.fold(0., f64::max), least, most)
        };
        // Points beside an edge take longer to look at.
        if off(0.).0 > worst.0 {
            let (off, least, most) = off(slack);
            if off > worst.0 {
                let text = format!("{pixel:?} is {bytes:?} instead of {least:.1?} to {most:.1?}");
                worst = (off, Some(text));
            }
        }
    }
    worst.1
}

fn color(red: f32, green: f32, blue: f32, alpha: f32) -> Color {
    Color {
        red,
        green,
        blue,
        alpha,
    }
}

fn plain(color: Color) -> Vec<Ink> {
    vec![Ink {
        fill: Fill::Color(color),
        blend: Blend::Normal,
    }]
}

fn rect<N: Into<f64>>(min: [N; 2], max: [N; 2]) -> Shared<Outline> {
    let [min, max] = [min, max].map(|corner| corner.map(Into::into));
    Shared::new(Outline::Box {
        bounds: Bounds { min, max },
        radii: [[0.; 2]; 4],
    })
}

fn drawing(outline: Shared<Outline>, inks: Vec<Ink>) -> Kind {
    Kind::Drawing(Drawing {
        shape: Shape::Outline(outline),
        inks,
    })
}

fn effects(effects: Vec<Effect>) -> Group {
    Group {
        merged: Some(Merged {
            effects,
            blend: Blend::Normal,
        }),
        ..Group::default()
    }
}

/// How many pixels are off by more than one, and how far the worst one is.
fn apart(one: &[[u8; 4]], other: &[[u8; 4]]) -> (usize, u8) {
    let off = one.iter().zip(other).map(|(one, other)| {
        let parts = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
        parts.max().unwrap_or(0)
    });
    let off: Vec<_> = off.filter(|&off| off > 1).collect();
    (off.len(), off.into_iter().max().unwrap_or(0))
}

fn light(stored: f64) -> f64 {
    if stored <= 0.04045 {
        stored / 12.92
    } else {
        ((stored + 0.055) / 1.055).powf(2.4)
    }
}

fn stored(light: f64) -> f64 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    }
}

/// Change the color of a premultiplied shade.
fn change([red, green, blue, alpha]: Shade, by: fn(f64) -> f64) -> Shade {
    if alpha <= 0. {
        return [0.; 4];
    }
    let color = [red, green, blue].map(|part| by((part / alpha).max(0.)) * alpha);
    [color[0], color[1], color[2], alpha]
}

#[test]
fn a_box_on_the_edges_of_pixels_fills_them_exactly() {
    let mut items = Items::default();
    let blue = plain(color(0., 0.2, 0.8, 1.));
    items.push(Place::HERE, drawing(rect([2., 1.], [5., 4.]), blue));
    let picture = Picture::of([7, 6], items);
    for quality in [Quality::Draft, Quality::Finished, Quality::Exact] {
        let painted = paint(&mut painter(), &picture, quality);
        for (at, bytes) in painted.into_iter().enumerate() {
            let inside = (2..5).contains(&(at % 7)) && (1..4).contains(&(at / 7));
            assert_eq!(bytes, if inside { [0, 51, 204, 255] } else { [0; 4] });
        }
    }
}

/// Whatever was painted before.
#[test]
fn a_picture_always_gets_the_same_pixels() {
    let picture = |seed| random::Random(seed).picture(true).picture();
    let pictures: Vec<_> = (0..12).map(picture).collect();
    let mut one = painter();
    let mut paint = |picture| self::paint(&mut one, picture, Quality::Draft);
    let first: Vec<_> = pictures.iter().map(&mut paint).collect();
    for (picture, first) in pictures.iter().zip(&first).rev() {
        assert!(paint(picture) == *first);
        assert!(self::paint(&mut painter(), picture, Quality::Draft) == *first);
    }
}
