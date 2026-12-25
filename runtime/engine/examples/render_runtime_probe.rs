//! Measure render sizing or interactive contention on Metal.
#[cfg(target_os = "macos")]
use std::{collections::VecDeque, path::Path, time::Instant};

#[cfg(target_os = "macos")]
use nothing_engine::render_runtime::{
    RenderBackend, RenderCompletion, RenderInstance, RenderOutcome, RenderSize, RenderSource,
    SampleTime,
};
#[cfg(target_os = "macos")]
use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};

#[cfg(target_os = "macos")]
fn picture(result: RenderCompletion) -> anyhow::Result<nothing_engine::Frame> {
    match result.outcome {
        RenderOutcome::Picture(frame) => Ok(frame),
        RenderOutcome::Failed(error) => Err(error),
        RenderOutcome::Cancelled => anyhow::bail!("render cancelled"),
    }
}

#[cfg(target_os = "macos")]
fn report(label: &str, latencies: &mut [u128]) {
    latencies.sort_unstable();
    let percentile = |p: usize| latencies[(latencies.len() * p).div_ceil(100) - 1];
    println!(
        "{label}: samples={} p50_us={} p95_us={}",
        latencies.len(),
        percentile(50),
        percentile(95)
    );
}

#[cfg(target_os = "macos")]
fn sizes(device_name: &str, gpu_bytes: impl Fn() -> usize, examples: &Path) -> anyhow::Result<()> {
    use anyhow::ensure;
    const REQUESTS_PER_SIZE: usize = 100;
    println!(
        "mode=sizes device={:?} profile={} metal_baseline_bytes={}",
        device_name,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        gpu_bytes()
    );

    #[derive(Default)]
    struct Samples {
        request: Vec<u128>,
        compose: Vec<u128>,
        readback: Vec<u128>,
        artwork_hits: u32,
        artwork_paints: u32,
    }

    let instance = RenderInstance::new(RenderBackend::Metal, 2)?;
    for (film, native, moving) in [
        ("route-card", [800, 450], 24),
        ("night-glass", [960, 540], 36),
    ] {
        for (source_name, source) in [
            ("project", RenderSource::Project),
            ("cover", RenderSource::Scene("thumbnail.nothing".into())),
        ] {
            let candidates = [
                ("native", RenderSize::Native),
                ("half", RenderSize::Fit(native.map(|side| side / 2))),
                ("320", RenderSize::Fit([320, 180])),
            ];
            let mut cold_sizes = Vec::with_capacity(candidates.len());
            for (label, size) in candidates {
                let began = Instant::now();
                let session = instance.open_session()?;
                let snapshot =
                    session.open_snapshot(&examples.join(film), 1, source.clone(), false)?;
                let opened = began.elapsed().as_micros();
                let completion = session
                    .submit(&snapshot, SampleTime::Frame(0), size)?
                    .wait();
                let adapter = completion.adapter.clone();
                let frame = picture(completion)?;
                let graphics = &frame.trace.graphics;
                println!(
                    "film={film} source={source_name} size={label} adapter={adapter:?} \
                    cold_open_us={opened} cold_open_to_picture_us={} compose_us={} readback_us={} \
                    target={:?} readback={:?} row_pitch={} rgba_bytes={} metal_bytes={}",
                    began.elapsed().as_micros(),
                    frame.trace.compose_us,
                    graphics.submit_and_readback_us,
                    graphics.final_target_size,
                    graphics.readback_size,
                    graphics.readback_row_pitch,
                    frame.rgba.len(),
                    gpu_bytes()
                );
                ensure!(graphics.final_target_size == frame.size);
                ensure!(graphics.readback_size == frame.size);
                cold_sizes.push(frame.size);
                session.close();
            }

            let session = instance.open_session()?;
            let snapshot = session.open_snapshot(&examples.join(film), 1, source, false)?;
            let count = snapshot.frame_count()?;
            let mut warm: [Samples; 3] = std::array::from_fn(|_| Samples::default());
            for (i, (_, size)) in candidates.iter().enumerate() {
                let frame = picture(
                    session
                        .submit(&snapshot, SampleTime::Frame(moving.min(count - 1)), *size)?
                        .wait(),
                )?;
                let graphics = &frame.trace.graphics;
                println!(
                    "film={film} source={source_name} size={} moving_frame={} compose_us={} readback_us={}",
                    candidates[i].0,
                    moving.min(count - 1),
                    frame.trace.compose_us,
                    graphics.submit_and_readback_us
                );
            }
            for index in 0..REQUESTS_PER_SIZE {
                let time = SampleTime::Frame((index as u32 * 17) % count);
                for offset in 0..candidates.len() {
                    let i = (index + offset) % candidates.len();
                    let began = Instant::now();
                    let frame = picture(
                        session
                            .submit(&snapshot, time.clone(), candidates[i].1)?
                            .wait(),
                    )?;
                    let elapsed = began.elapsed().as_micros();
                    let graphics = &frame.trace.graphics;
                    ensure!(graphics.final_target_size == cold_sizes[i]);
                    ensure!(graphics.readback_size == cold_sizes[i]);
                    let sample = &mut warm[i];
                    sample.request.push(elapsed);
                    sample.compose.push(u128::from(frame.trace.compose_us));
                    sample
                        .readback
                        .push(u128::from(graphics.submit_and_readback_us));
                    sample.artwork_hits += graphics.raster_hits;
                    sample.artwork_paints += graphics.raster_paints;
                }
            }
            for ((label, _), sample) in candidates.into_iter().zip(&mut warm) {
                let scope = format!("film={film} source={source_name} size={label}");
                report(&format!("{scope} warm_request"), &mut sample.request);
                report(&format!("{scope} warm_compose"), &mut sample.compose);
                report(
                    &format!("{scope} warm_submit_readback"),
                    &mut sample.readback,
                );
                println!(
                    "{scope} raster_hits={} raster_paints={} metal_bytes={}",
                    sample.artwork_hits,
                    sample.artwork_paints,
                    gpu_bytes()
                );
            }
            session.close();
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn main() -> anyhow::Result<()> {
    use anyhow::{Context, ensure};

    let mode = std::env::args()
        .nth(1)
        .context("specify sizes, shared or separate")?;
    ensure!(
        matches!(mode.as_str(), "sizes" | "shared" | "separate"),
        "specify sizes, shared or separate"
    );
    let device = MTLCreateSystemDefaultDevice().context("Metal device unavailable")?;
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let gpu_bytes = || device.currentAllocatedSize();
    if mode == "sizes" {
        return sizes(&device.name().to_string(), gpu_bytes, &examples);
    }
    println!("metal_baseline_bytes={}", gpu_bytes());
    let instance = RenderInstance::new(RenderBackend::Metal, 8)?;
    let other = (mode == "separate")
        .then(|| RenderInstance::new(RenderBackend::Metal, 8))
        .transpose()?;
    let route_card = examples.join("route-card");
    let batch = other.as_ref().unwrap_or(&instance).open_session()?;
    let batch_snapshot = batch.open_snapshot(
        &examples.join("ui-assembly"),
        1,
        RenderSource::Project,
        false,
    )?;
    let viewer = instance.open_session()?;
    let viewer_snapshot = viewer.open_snapshot(&route_card, 1, RenderSource::Project, false)?;
    let viewer_stream = viewer.open_stream()?;
    let bounds = [800, 450];
    let draw = |frame| viewer_stream.submit(&viewer_snapshot, SampleTime::Frame(frame), bounds);
    let exact = |frame| batch.submit(&batch_snapshot, SampleTime::Frame(frame), [1920, 1080]);

    let begin = Instant::now();
    let completion = draw(8)?.wait();
    println!(
        "mode={mode} adapter={:?} cold_viewer_us={}",
        completion.adapter,
        begin.elapsed().as_micros()
    );
    let first_picture = picture(completion)?;
    let mut latencies = Vec::new();
    for index in 0..32 {
        let begin = Instant::now();
        picture(draw((index * 13) % 96)?.wait())?;
        latencies.push(begin.elapsed().as_micros());
    }
    report("viewer idle", &mut latencies);
    println!("metal_viewer_warm_bytes={}", gpu_bytes());

    let begin = Instant::now();
    picture(exact(0)?.wait())?;
    println!("batch cold_us={}", begin.elapsed().as_micros());
    latencies.clear();
    let mut gpu_max = gpu_bytes();
    let began = Instant::now();
    let mut batch_queue = VecDeque::new();
    for index in 0..5 {
        batch_queue.push_back(exact(index)?);
    }
    for index in 0..32 {
        let begin = Instant::now();
        let frame = picture(draw((index * 17) % 96)?.wait())?;
        ensure!(
            frame.size == bounds,
            "viewer returned unexpected dimensions"
        );
        latencies.push(begin.elapsed().as_micros());
        picture(batch_queue.pop_front().unwrap().wait())?;
        batch_queue.push_back(exact(index + 5)?);
        gpu_max = gpu_max.max(gpu_bytes());
    }
    for request in batch_queue {
        picture(request.wait())?;
    }
    report("viewer during batch", &mut latencies);
    println!(
        "contention_total_us={} metal_contention_max_sampled_bytes={gpu_max}",
        began.elapsed().as_micros()
    );

    let mut switches = Vec::new();
    for index in 0..8 {
        let begin = Instant::now();
        picture(exact(index)?.wait())?;
        let picture = picture(draw(8)?.wait())?;
        switches.push(begin.elapsed().as_micros());
        ensure!(
            picture.rgba == first_picture.rgba,
            "viewer pixels changed after project switch"
        );
    }
    report("round trip batch to viewer", &mut switches);

    let mut open_close = Vec::new();
    for _ in 0..8 {
        let begin = Instant::now();
        let temporary = instance.open_session()?;
        let snapshot = temporary.open_snapshot(&route_card, 1, RenderSource::Project, false)?;
        let picture = picture(
            temporary
                .submit(&snapshot, SampleTime::Frame(8), bounds)?
                .wait(),
        )?;
        temporary.close();
        open_close.push(begin.elapsed().as_micros());
        ensure!(
            picture.rgba == first_picture.rgba,
            "viewer pixels changed after reopen"
        );
    }
    report("session open to first picture and close", &mut open_close);
    instance.close();
    if let Some(other) = other {
        other.close();
    }
    println!("metal_after_close_bytes={}", gpu_bytes());
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("the render runtime contention probe requires Metal on macOS")
}
