//! Review a standalone animated NCF scene through the same exact requests as
//! the CLI. Timings go to stderr. With --png, stdout is an image2pipe stream.
use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use nothing_engine::{
    AuthoringDocument, Frame, Project,
    render_policy::RenderPolicy,
    render_runtime::{
        RenderBackend, RenderInstance, RenderOutcome, RenderPainter, RenderSize, RenderSource,
        SampleTime,
    },
};
use serde_json::json;
use std::{num::NonZeroU32, path::PathBuf, time::Instant};

#[derive(Parser)]
struct Args {
    /// A standalone .nothing scene on its authored frame grid.
    scene: PathBuf,
    /// Render these frames in order, including revisits.
    #[arg(long, value_delimiter = ',', required = true)]
    frames: Vec<u32>,
    /// Run the entire frame list this many times on one warm engine.
    #[arg(long, default_value = "1")]
    repeat: NonZeroU32,
    /// Fit the native scene at paint time, preserving aspect ratio.
    #[arg(long, value_parser = fit, value_name = "WIDTHxHEIGHT")]
    fit: Option<RenderSize>,
    /// Choose the Skia artwork painter. Both use the Metal compositor.
    #[arg(long, default_value = "gpu", value_parser = ["cpu", "gpu"])]
    painter: String,
    /// Supply a morph input, e.g. --set turn=0@0f,1@20f. Repeat for more inputs.
    #[arg(long = "set", value_name = "ID=TRACK")]
    sets: Vec<String>,
    /// Write one PNG per request to stdout, after timing the completed RGBA.
    #[arg(long)]
    png: bool,
    /// Sample the default Metal device's allocated bytes every millisecond.
    #[cfg(target_os = "macos")]
    #[arg(long)]
    gpu_memory: bool,
}

fn fit(text: &str) -> Result<RenderSize> {
    let (w, h) = text.split_once('x').context("expected WIDTHxHEIGHT")?;
    Ok(RenderSize::Fit([w.parse()?, h.parse()?]))
}

fn png(frame: &Frame) -> Result<()> {
    let out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut encoder = png::Encoder::new(out, frame.size[0], frame.size[1]);
    // This is a review stream. Keep encoding latency low when piping to an encoder.
    encoder.set_compression(png::Compression::Fastest);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&frame.rgba)?;
    writer.finish()?;
    Ok(())
}

fn load(args: &Args, last: u32) -> Result<Project> {
    let mut document = AuthoringDocument::load(&args.scene, None)?;
    let id = args
        .scene
        .file_name()
        .context("expected a scene")?
        .to_string_lossy();
    let scene = document
        .ncf_source(&id)
        .context("expected a standalone .nothing scene")?;
    // Host inputs may continue beyond the last authored key. Extend only the
    // in-memory review window of a scene without an explicit sequence end.
    if !args.sets.is_empty() && last >= document.project.duration()? && scene.duration()?.is_none()
    {
        let [shot] = document.project.shots.as_mut_slice() else {
            bail!("expected one standalone shot");
        };
        shot.duration = last.checked_add(1).context("frame range overflow")?;
    }
    let mut project = document.project;
    if !args.sets.is_empty() {
        project.set_rig_inputs(&args.sets)?;
    }
    Ok(project)
}

#[cfg(target_os = "macos")]
fn sample_memory(stop: std::sync::mpsc::Receiver<()>) -> Option<usize> {
    use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};
    use std::{sync::mpsc::RecvTimeoutError, time::Duration};
    let device = MTLCreateSystemDefaultDevice()?;
    let mut peak = device.currentAllocatedSize();
    while stop.recv_timeout(Duration::from_millis(1)) == Err(RecvTimeoutError::Timeout) {
        peak = peak.max(device.currentAllocatedSize());
    }
    Some(peak.max(device.currentAllocatedSize()))
}

fn main() -> Result<()> {
    let args = Args::parse();
    let painter = if args.painter == "gpu" {
        RenderPainter::Gpu
    } else {
        RenderPainter::Cpu
    };
    let size = args.fit.unwrap_or(RenderSize::Native);
    let last = *args.frames.iter().max().context("no frames requested")?;
    let opened = Instant::now();
    let project = load(&args, last)?;
    let load_us = opened.elapsed().as_micros();
    let preparing = Instant::now();
    let instance =
        RenderInstance::new_with_policy(RenderBackend::Metal, painter, 1, RenderPolicy::Strict)?;
    let session = instance.open_session()?;
    let snapshot = session.snapshot(&project, 0, RenderSource::Project)?;
    let duration = snapshot.frame_count()?;
    ensure!(last < duration, "frame {last} is outside [0,{duration})");
    let snapshot_us = preparing.elapsed().as_micros();
    #[cfg(target_os = "macos")]
    let monitor = args.gpu_memory.then(|| {
        let (stop, signal) = std::sync::mpsc::channel();
        (stop, std::thread::spawn(move || sample_memory(signal)))
    });
    let mut warm = Vec::new();
    for pass in 0..args.repeat.get() {
        for (index, &number) in args.frames.iter().enumerate() {
            let cold = pass == 0 && index == 0;
            let start = Instant::now();
            let completion = session
                .submit(&snapshot, SampleTime::Frame(number), size)?
                .wait();
            let finished = Instant::now();
            let request_us = (finished - start).as_micros();
            let frame = match completion.outcome {
                RenderOutcome::Picture(frame) => frame,
                RenderOutcome::Failed(error) => {
                    return Err(error.context(format!("render frame {number}")));
                }
                RenderOutcome::Cancelled => bail!("frame {number} cancelled"),
            };
            let stats = &frame.trace.graphics;
            ensure!(
                frame.render.painter == Some(painter),
                "unexpected artwork painter"
            );
            ensure!(
                stats.ncf_artwork_extent == frame.size
                    && stats.final_target_size == frame.size
                    && stats.readback_size == frame.size,
                "frame {number} has inconsistent artwork, target or readback dimensions"
            );
            if cold {
                eprintln!(
                    "{}",
                    json!({
                        "adapter": completion.adapter,
                        "debug_assertions": cfg!(debug_assertions),
                        "fps": project.fps,
                        "native": project.size,
                        "load_us": load_us,
                        "snapshot_us": snapshot_us,
                        "open_to_rgba_us": (finished - opened).as_micros(),
                    })
                );
            }
            // Exact requests bypass the host's composite cache. Exclude even
            // partial NCF picture reuse from the repaint distribution.
            let cached =
                frame.trace.reused_composite || stats.raster_hits > 0 || stats.raster_paints == 0;
            ensure!(
                cached || stats.ncf_gpu_paints == u32::from(painter == RenderPainter::Gpu),
                "unexpected NCF painter at frame {number}"
            );
            if !cold && !cached {
                warm.push((request_us, number));
            }
            let png_us = if args.png {
                let start = Instant::now();
                png(&frame)?;
                Some(start.elapsed().as_micros())
            } else {
                None
            };
            // compose_us includes submission, GPU completion and readback.
            eprintln!(
                "{}",
                json!({
                    "frame": number, "pass": pass + 1, "cold": cold, "cached": cached,
                    "request_us": request_us,
                    "setup_us": frame.trace.setup_us,
                    "compose_us": frame.trace.compose_us,
                    "submit_and_readback_us": stats.submit_and_readback_us,
                    "png_and_write_us": png_us,
                    "painter": frame.render.painter,
                    "size": frame.size,
                    "raster_hits": stats.raster_hits,
                    "raster_paints": stats.raster_paints,
                    "ncf_gpu_paints": stats.ncf_gpu_paints,
                    "diagnostics": frame.diagnostics,
                })
            );
        }
    }
    #[cfg(target_os = "macos")]
    if let Some((stop, thread)) = monitor {
        drop(stop);
        let peak = thread
            .join()
            .ok()
            .flatten()
            .context("sample Metal allocation")?;
        eprintln!("{}", json!({"peak_sampled_metal_bytes": peak}));
    }
    warm.sort_unstable();
    let n = warm.len();
    if n > 0 {
        eprintln!(
            "{}",
            json!({
                "warm_paints": n,
                "median_us": (warm[(n - 1) / 2].0 + warm[n / 2].0) as f64 / 2.,
                "p95_us": warm[(n * 95).div_ceil(100) - 1].0,
                "worst_us": warm[n - 1].0,
                "worst_frame": warm[n - 1].1,
            })
        );
    }
    Ok(())
}
