#![cfg(all(feature = "cycles", feature = "host-audio"))]

use anyhow::{Context, Result, bail, ensure};
use nothing_engine::{Engine, Frame, Project, host::Controller, transport::Transport};
use std::{
    path::Path,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

fn presented(controller: &mut Controller, expected: u32) -> Result<Frame> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(180) {
        if let Some(frame) = controller.poll()? {
            let actual = frame.trace.request.timeline_frame;
            assert_eq!(actual, expected, "a stale frame reached the viewer");
            controller.receiving(actual);
            return Ok(frame);
        }
        thread::sleep(Duration::from_millis(10));
    }
    bail!("no picture arrived for frame {expected}")
}

fn cached_finals(directory: &Path) -> Result<usize> {
    Ok(std::fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .filter(|file| {
            file.path()
                .extension()
                .is_some_and(|ext| ext == "nothing-final")
        })
        .count())
}

#[test]
#[ignore = "requires OpenUSD, a Cycles bundle, Metal, and an empty NOTHING_FINAL_STORE"]
fn recorder_viewer_follows_steps_and_caches_only_completed_finals() -> Result<()> {
    ensure!(
        Engine::path_trace_unavailable().is_none(),
        "Cycles bundle required"
    );
    let directory =
        std::env::var_os("NOTHING_FINAL_STORE").context("supply a fresh NOTHING_FINAL_STORE")?;
    let directory = Path::new(&directory);
    let scene =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/recorder/studio/main.nothing");
    let project = Project::load(&scene)?;
    let duration = project.duration()?;
    assert_eq!(duration, 120);
    let mut controller = Controller::new(duration, project.fps);
    controller.attach_transport(Transport::open(project)?)?;
    let cache = controller.frame_cache().context("viewer cache")?;
    assert_eq!(cached_finals(directory)?, 0);

    let draft = presented(&mut controller, 0)?;
    assert_eq!(draft.trace.graphics.path_traced_draft, 1);
    let first_preview = presented(&mut controller, 0)?;
    assert_eq!(first_preview.trace.graphics.path_traced_preview, 1);
    assert_eq!(first_preview.trace.graphics.path_traced_final, 0);
    assert_ne!(draft.rgba, first_preview.rgba);
    assert_eq!(cache.stats().entries, 0);
    assert_eq!(cached_finals(directory)?, 0);

    // Step while frame 0 is still sampling. Its queued or late updates may not reach the viewer.
    let stepped = Instant::now();
    controller.step(1)?;
    let changed_draft = presented(&mut controller, 1)?;
    println!(
        "Recorder step to the next Draft: {:.3}s",
        stepped.elapsed().as_secs_f64()
    );
    assert_eq!(changed_draft.trace.graphics.path_traced_draft, 1);
    assert_eq!(cached_finals(directory)?, 0);
    let mut previews = 0;
    let mut first: Option<Arc<Vec<u8>>> = None;
    let mut changed = false;
    let final_frame = loop {
        let picture = presented(&mut controller, 1)?;
        if picture.trace.graphics.path_traced_final > 0 {
            assert_eq!(picture.trace.graphics.path_traced_preview, 0);
            break picture;
        }
        assert_eq!(picture.trace.graphics.path_traced_preview, 1);
        if let Some(previous) = &first {
            changed |= &picture.rgba != previous;
        } else {
            first = Some(picture.rgba);
        }
        previews += 1;
    };
    assert!(
        previews >= 2,
        "expected a visible sequence of Cycles snapshots"
    );
    assert!(
        changed,
        "the Cycles preview pixels should change as samples accumulate"
    );
    assert_eq!(cache.stats().entries, 1);
    assert_eq!(cached_finals(directory)?, 1);

    controller.step(-1)?;
    let retried = presented(&mut controller, 0)?;
    assert_eq!(retried.trace.graphics.path_traced_draft, 1);
    controller.step(1)?;
    let reused = presented(&mut controller, 1)?;
    assert_eq!(reused.trace.graphics.path_traced_final, 1);
    assert!(reused.trace.reused_composite);
    assert_eq!(reused.rgba, final_frame.rgba);
    assert_eq!(cached_finals(directory)?, 1);
    // A new transport has no composited frames. It must read the completed
    // picture on disk directly, without scheduling another sampling pass.
    drop(cache);
    drop(controller);
    let project = Project::load(&scene)?;
    let mut reopened = Controller::new(duration, project.fps);
    reopened.attach_transport(Transport::open(project)?)?;
    reopened.step(1)?;
    let restored = presented(&mut reopened, 1)?;
    assert_eq!(restored.trace.graphics.path_traced_final, 1);
    assert_eq!(restored.rgba, final_frame.rgba);
    assert_eq!(cached_finals(directory)?, 1);
    println!("Recorder frame 1 presented {previews} progressive pictures before its Final");
    Ok(())
}
