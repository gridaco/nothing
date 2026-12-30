//! Measure frame renders without an encoder or a presentation clock.
//! Ordinary requests can show a Draft while a spatial Final is missing.
use anyhow::{Result, ensure};
use clap::Parser;
use nothing_engine::{Engine, Project, graphics::PaintStats};
use serde_json::json;
use std::{path::PathBuf, time::Instant};

#[derive(Parser)]
struct Args {
    project: PathBuf,
    /// Render these frames in order on one engine, retaining repeated requests.
    #[arg(long, value_delimiter = ',')]
    frames: Vec<u32>,
    /// Render drafts, as hosts do while something moves.
    #[arg(long)]
    draft: bool,
    /// Require and time a completed Final, including all missing spatial groups.
    #[arg(long, conflicts_with = "draft", requires = "frames")]
    trace_final: bool,
    /// Use an explicit NOTHING_FINAL_STORE for cold and reopened measurements.
    #[arg(long, requires = "frames")]
    persist_finals: bool,
    /// Sample native GPU allocation bytes at 1 ms intervals during the requested frames.
    #[arg(long, requires = "frames")]
    gpu_memory: bool,
    /// Let the shaders of the project run.
    #[arg(long)]
    allow_shaders: bool,
}

/// How long a frame took, and what the picture itself says of its work.
fn render_us(
    engine: &mut Engine,
    frame: u32,
    draft: bool,
    trace_final: bool,
) -> Result<(u64, PaintStats, u32)> {
    let start = Instant::now();
    let (picture, traced) = if trace_final {
        engine.render_final(frame)?
    } else if draft {
        (engine.render_draft(frame)?, 0)
    } else {
        (engine.render(frame)?, 0)
    };
    let micros = start.elapsed().as_micros() as u64;
    Ok((micros, picture.trace.graphics, traced))
}

fn main() -> Result<()> {
    let args = Args::parse();
    let opened = Instant::now();
    let mut project = Project::load(&args.project)?;
    project.allow_shaders = args.allow_shaders;
    let parse_us = opened.elapsed().as_micros() as u64;
    let duration = project.duration()?;
    for &frame in &args.frames {
        ensure!(frame < duration, "frame {frame} is outside [0,{duration})");
    }
    let start = Instant::now();
    let mut engine = Engine::new(project.clone())?;
    if args.persist_finals {
        ensure!(
            std::env::var_os("NOTHING_FINAL_STORE").is_some(),
            "set a private NOTHING_FINAL_STORE"
        );
        engine.persist_finals_in_user_cache()?;
    }
    let prepare_us = start.elapsed().as_micros() as u64;
    if !args.frames.is_empty() {
        let (stop, signal) = std::sync::mpsc::channel::<()>();
        let probe = engine.gpu_allocation_probe();
        let monitor = args.gpu_memory.then(|| {
            std::thread::spawn(move || {
                let mut peak = probe();
                while signal.recv_timeout(std::time::Duration::from_millis(1))
                    == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                {
                    peak = peak.max(probe());
                }
                peak.max(probe())
            })
        });
        let mut samples = Vec::with_capacity(args.frames.len());
        let settled = engine.gpu_allocation_probe();
        for frame in args.frames {
            let (render_us, stats, traced) =
                render_us(&mut engine, frame, args.draft, args.trace_final)?;
            samples.push(json!({"frame": frame, "render_us": render_us,
                "settled_gpu_bytes": args.gpu_memory.then(&settled),
                "newly_traced": traced, "n3_live": stats.n3_live,
                "n3_warmup": stats.n3_warmup, "n3_final": stats.n3_final,
                "drafts": stats.path_traced_draft, "finals": stats.path_traced_final,
                "raster": stats.final_target_size,
                "submit_and_readback_us": stats.submit_and_readback_us,
                "longest_pass_us": stats.longest_pass_us}));
        }
        drop(stop);
        let peak = monitor.and_then(|t| t.join().expect("allocation sampler panicked"));
        println!(
            "{}",
            json!({"adapter": engine.adapter_name(), "size": project.size,
                   "fps": project.fps, "frames": samples, "parse_us":parse_us, "engine_prepare_us":prepare_us, "peak_sampled_gpu_bytes":peak})
        );
        return Ok(());
    }
    let mut shots = Vec::new();
    let mut start = 0;
    for shot in &project.shots {
        let end = start + shot.duration;
        let mut samples = Vec::new();
        for frame in start..end {
            samples.push(render_us(&mut engine, frame, args.draft, false)?.0);
        }
        shots.push(json!({"start":start, "end":end, "render_us":samples}));
        start = end;
    }
    println!(
        "{}",
        json!({"adapter":engine.adapter_name(), "size":project.size,
        "fps":project.fps, "shots":shots})
    );
    Ok(())
}
