use crate::{Engine, Project, render_policy, render_runtime};
use anyhow::{Context, Result};
use serde_json::json;
use std::sync::{Arc, atomic::AtomicBool};

/// The tests of the engine's recovery use failures that no other program
/// notices. This one is the real thing: a filter that takes far too long, on a
/// few pixels. Save everything before you run it, from `runtime/`:
///
/// ```sh
/// cargo test --locked -p nothing-engine --lib -- a_pass_that_takes_too_long_is_noticed --ignored
/// ```
#[test]
#[ignore = "it restarts the graphics card for every open program, so run it by hand and only once"]
fn a_pass_that_takes_too_long_is_noticed() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let shader = directory.path().join("slow.wgsl");
    std::fs::write(
        &shader,
        "fn effect(p: vec2<i32>, color: vec4<f32>, amount: f32) -> vec4<f32> {
            var x = f32(p.x) * 0.001 + f32(p.y) * 0.002;
            for (var i = 0u; i < 50000000u; i++) {
                x = fract(sin(x * 12.9898 + f32(i & 255u)) * 43758.5453);
            }
            return vec4(x, color.gba);
        }",
    )?;
    let project: Project = serde_json::from_value(json!({
        "size":[40,32], "fps":[30,1],
        "shots":[{"duration":1,"background":{"color":[0,0,0]},"graphics":[{
            "filter":{"shader":shader,"amount":100},
            "content":{"type":"path","d":"M0 0H8V8H0Z","fill":[255,100,50,255]}
        }]}]
    }))?;
    let mut engine = Engine::new(project)?;
    // Once is enough, so it isn't tried again on a fresh device.
    let cancelled = Arc::new(AtomicBool::new(true));
    let result = render_runtime::with_retry_cancelled(cancelled, || engine.render(0));
    let error = result.err().context("a broken picture was handed out")?;
    let diagnostic = &render_policy::diagnostics(&error)[0];
    assert_eq!(diagnostic.code, "render_device_lost");
    let gave_up = "the graphics card gave up on \"composite layer\"";
    assert!(
        diagnostic.message.starts_with(gave_up),
        "{}",
        diagnostic.message
    );
    Ok(())
}
