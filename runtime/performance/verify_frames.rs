// Measurement-only example injected into both archives by build_pair.py.
// Each JSON frame header is followed by exactly width * height * 4 bytes.
// Keep readback and hashing out of timed playback.
use anyhow::{Result, ensure};
use clap::Parser;
use serde_json::json;
use std::{
    io::{self, Write},
    path::PathBuf,
    thread::sleep,
    time::Duration,
};
use verification_engine::{Engine, Project, render_policy::RenderPolicy};

#[derive(Parser)]
struct Args {
    project: PathBuf,
    /// Zero-based requests in order. Omit for the complete linear traversal.
    #[arg(long, value_delimiter = ',')]
    frames: Vec<u32>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let project = Project::load(&args.project)?;
    let duration = project.duration()?;
    let size = project.size;
    let rate = project.fps;
    let mut engine = Engine::new_with_policy(project, RenderPolicy::Strict)?;
    let mut allocated = engine.gpu_allocation_probe();
    let mut generation = 0u32;
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{}",
        json!({
            "duration": duration, "size": size, "fps": [rate.0, rate.1],
            "adapter": engine.adapter_name(), "open_bytes": allocated()
        })
    )?;
    let frames = if args.frames.is_empty() {
        (0..duration).collect()
    } else {
        args.frames
    };
    for address in frames {
        ensure!(address < duration, "out of range: {address}");
        let frame = engine.render(address)?;
        // The probe owns a clone of its device. Rebind on a recovery notice
        // so subsequent samples describe the replacement device.
        if frame
            .diagnostics
            .iter()
            .any(|d| d.recovery.as_deref() == Some("device_recreated"))
        {
            generation += 1;
            allocated = engine.gpu_allocation_probe();
        }
        let g = &frame.trace.graphics;
        // The commit that this is built into knows one of these names.
        let counts = serde_json::to_value(g)?;
        let paints = counts.get("ncf_paints").or(counts.get("ncf_gpu_paints"));
        ensure!(paints.is_some(), "no count of painted scenes");
        ensure!(
            frame.trace.request.timeline_frame == address,
            "wrong address"
        );
        ensure!(
            frame.size == size && g.final_target_size == size && g.readback_size == size,
            "unexpected target at {address}"
        );
        ensure!(
            frame.rgba.len() as u64 == u64::from(size[0]) * u64::from(size[1]) * 4,
            "unexpected RGBA length at {address}"
        );
        writeln!(
            out,
            "{}",
            json!({
                "address": address, "pitch": g.readback_row_pitch,
                "render": frame.render, "diagnostics": frame.diagnostics,
                "gpu_paints": paints, "draft": g.path_traced_draft,
                "preview": g.path_traced_preview, "device_bytes": allocated(),
                "generation": generation
            })
        )?;
        out.write_all(&frame.rgba)?;
    }
    sleep(Duration::from_millis(250));
    let idle = allocated();
    drop(engine);
    sleep(Duration::from_millis(250));
    let closed = allocated();
    sleep(Duration::from_millis(750));
    writeln!(
        out,
        "{}",
        json!({
            "idle_250ms": idle, "closed_250ms": closed, "closed_1000ms": allocated()
        })
    )?;
    Ok(())
}
