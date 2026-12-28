//! Batch adapter for tools/check-svg.py. The process owns one device and
//! painter. Only the final, uncomposited output of each case comes back.
use anyhow::{Context, Result, ensure};
use ncf_image::{Format, Still, decode, svg::Svg};
use nothing_paint_wgpu::{Painter, Quality};
use nothing_picture::{Alpha, Picture, Pixels};
use nothing_svg::Document;
use serde_json::json;
use std::{
    env, fs,
    io::{self, BufRead, Write},
    sync::Arc,
};

struct Replay {
    painter: Painter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    quality: Quality,
    repeat: bool,
}

impl Replay {
    fn new() -> Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let painter = Painter::new(&device, &queue);
        let quality = if env::args().any(|s| s == "--draft") {
            Quality::Draft
        } else {
            Quality::Finished
        };
        let repeat = env::args().any(|s| s == "--repeat");
        let info = device.adapter_info();
        eprintln!("{} ({:?}) {quality:?}", info.name, info.backend);
        Ok(Self {
            painter,
            device,
            queue,
            quality,
            repeat,
        })
    }

    fn render(&mut self, path: &str, picture: &Picture) -> Result<Vec<u8>> {
        let output = self.painter.paint(picture, self.quality, path)?;
        let [width, height] = picture.size;
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("comparison pixels"),
            size: u64::from(stride) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut commands = self.device.create_command_encoder(&Default::default());
        commands.copy_texture_to_buffer(
            output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            output.size(),
        );
        self.queue.submit([commands.finish()]);
        let slice = buffer.slice(..);
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        receive.recv()??;
        self.painter.finished()?;
        Ok(slice
            .get_mapped_range()?
            .chunks_exact(stride as usize)
            .flat_map(|row| row[..(width * 4) as usize].iter().copied())
            .collect())
    }

    fn run(&mut self, path: &str, size: [u32; 2]) -> Result<(serde_json::Value, Vec<u8>)> {
        let svg = match decode(Format::Svg, &fs::read(path)?) {
            Ok(Still::Svg(doc)) => doc,
            Ok(Still::Raster(_)) => unreachable!(),
            Err(e) => return Ok((json!({"refusal":format!("{e:#}")}), Vec::new())),
        };
        let picture = compile(&svg, size)?;
        let data = self.render(path, &picture)?;
        if self.repeat {
            ensure!(self.render(path, &picture)? == data, "non-repeatable image");
            self.painter.clear();
            ensure!(
                self.render(path, &picture)? == data,
                "image changed after clearing the cache"
            );
        }
        Ok((
            json!({"intrinsic":svg.intrinsic(),"viewport":picture.size}),
            data,
        ))
    }
}

fn compile(svg: &Svg, size: [u32; 2]) -> Result<Picture> {
    let fit = svg.texture_fit(size)?;
    let mut document = Document::new(svg.tree(fit.bounds)?);
    document.picture(size, fit.transform, &mut |data| {
        let Still::Raster(png) = decode(Format::Png, data)? else {
            unreachable!()
        };
        let format = nothing_picture::Format::Color(Alpha::Premultiplied);
        Pixels::new(png.size, format, Arc::new(ncf_image::premultiply(png.rgba)))
            .context("embedded pixels")
    })
}

#[cfg(test)]
#[path = "svg_replay/tests.rs"]
mod tests;

fn main() -> Result<()> {
    let mut replay = Replay::new()?;
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let (path, size): (String, [u32; 2]) = serde_json::from_str(&line?)?;
        let (result, data) = replay
            .run(&path, size)
            .unwrap_or_else(|e| (json!({"error":format!("{e:#}")}), Vec::new()));
        writeln!(out, "{result}")?;
        out.write_all(&data)?;
        out.flush()?;
    }
    Ok(())
}
