//! Native bridge checks. The default build can run without a bundle. Enable `require-sdk` to
//! require a provisioned renderer. `CYCLES_RS_TEST_DEVICE=METAL` selects Metal for cancellation.

use cycles_rs::{
    Cancelled, Channel, Frame, Material, MaterialId, Outputs, Recipe, Session, TriangleMesh,
    available,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

const SIZE: [u32; 2] = [64, 64];
const WORK_SIZE: [u32; 2] = [256, 256];
const CENTER: usize = 32 * 64 + 32;
const RECIPE: Recipe = Recipe {
    samples: 256,
    max_bounces: 1,
    clamp_indirect: 0.0,
    denoise: false,
    seed: 0,
};
const LONG: Recipe = Recipe {
    samples: 200_000,
    ..RECIPE
};

#[test]
fn sdk_free_build_reports_how_to_enable_rendering() {
    if available() {
        return;
    }
    for open in [Session::new, Session::with_snapshots] {
        let Err(error) = open("CPU", 0) else {
            panic!("a session requires a native bundle");
        };
        assert!(error.to_string().contains("Provision the native SDK"));
    }
}

/// A one-metre square on the floor facing up, with UVs spanning its surface.
fn floor(session: &mut Session, material: MaterialId) -> Result {
    session.object(
        "floor",
        &TriangleMesh {
            positions: &[
                [-0.5, 0.0, -0.5],
                [0.5, 0.0, -0.5],
                [0.5, 0.0, 0.5],
                [-0.5, 0.0, 0.5],
            ],
            normals: &[[0.0, 1.0, 0.0]; 4],
            uvs: &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            triangles: &[[0, 2, 1], [0, 3, 2]],
            triangle_materials: &[0, 0],
        },
        &[material],
        1,
    )?;
    Ok(())
}

fn overhead(session: &mut Session) -> Result {
    session.background([0.0; 3], false);
    session.camera(
        [0.0, 2.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        [0.0, -1.0, 0.0],
        40.0,
        0.01,
    )?;
    Ok(())
}

fn lit_floor(session: &mut Session) -> Result {
    let material = session.material(&Material {
        base_color: [0.5; 3],
        roughness: 1.0,
        ..Material::default()
    })?;
    floor(session, material)?;
    overhead(session)?;
    session.distant_light([0.0, -1.0, 0.0], [3.0; 3], 0.0)?;
    Ok(())
}

fn red(frame: &Frame, x: usize) -> f32 {
    frame.color[(32 * 64 + x) * 4]
}

#[test]
fn invalid_uploads_and_handles_from_other_sessions_are_rejected() -> Result {
    if !available() {
        return Ok(());
    }
    let mut first = Session::new("CPU", 2)?;
    assert!(first.image([1, 1], false, &[0; 3]).is_err());
    let foreign = first.image([1, 1], false, &[0; 4])?;

    let mut second = Session::new("CPU", 2)?;
    let local = second.image([1, 1], false, &[0; 4])?;
    assert_ne!(foreign, local);
    assert!(second.update_image(foreign, [1, 1], &[0; 4]).is_err());
    let material = second.material(&Material {
        base_image: Some(local),
        ..Material::default()
    })?;

    let malformed_mesh = TriangleMesh {
        positions: &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: &[[0.0, 0.0, 1.0]; 3],
        uvs: &[[0.0; 2]; 3],
        triangles: &[[0, 1, 3]],
        triangle_materials: &[0],
    };
    assert!(
        second
            .object("bad indices", &malformed_mesh, &[material], 0)
            .is_err()
    );
    Ok(())
}

#[test]
fn lights_and_masks_follow_their_documented_units() -> Result {
    if !available() {
        return Ok(());
    }
    // Irradiance 3 on albedo 0.5 produces radiance 0.5 * 3 / pi, plus specular reflection.
    let mut session = Session::new("CPU", 2)?;
    lit_floor(&mut session)?;
    let frame = session.render(SIZE, &RECIPE, &[1])?;
    let center = red(&frame, 32);
    assert!((center - 0.4775).abs() < 0.01, "distant light {center}");
    assert_eq!(frame.masks[0][CENTER], 1.0);
    assert_eq!(frame.masks[0][0], 0.0);
    assert_eq!(frame.color[CENTER * 4 + 3], 1.0);

    // A rectangle emitting radiance 2 toward the camera appears as exactly 2.
    let mut session = Session::new("CPU", 2)?;
    overhead(&mut session)?;
    session.rect_light([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [2.0; 3], true)?;
    let frame = session.render(SIZE, &RECIPE, &[])?;
    let center = red(&frame, 32);
    assert!((center - 2.0).abs() < 0.001, "visible rect light {center}");
    Ok(())
}

#[test]
fn texture_channels_and_color_space_survive_scalar_material_updates() -> Result {
    if !available() {
        return Ok(());
    }
    let mut session = Session::new("CPU", 2)?;
    let base = session.image([2, 1], true, &[188, 188, 188, 255, 99, 99, 99, 255])?;
    let packed = session.image([1, 1], false, &[0, 255, 0, 255])?;
    let normal = session.image([1, 1], false, &[128, 128, 255, 255])?;
    // Constants alone would make a magenta mirror. The maps make it rough, grey, and non-metallic.
    let material = Material {
        base_color: [1.0, 0.0, 1.0],
        roughness: 0.1,
        metallic: 1.0,
        base_image: Some(base),
        normal_image: Some(normal),
        roughness_image: Some((packed, Channel::Green)),
        metallic_image: Some((packed, Channel::Blue)),
        ..Material::default()
    };
    let id = session.material(&material)?;
    floor(&mut session, id)?;
    overhead(&mut session)?;
    session.distant_light([0.0, -1.0, 0.0], [3.0; 3], 0.0)?;

    // Columns 21 and 43 look at the two texel centres with linear albedo 0.50 and 0.125.
    let before = session.render(SIZE, &RECIPE, &[])?;
    let bright = red(&before, 21);
    let dark = red(&before, 43);
    assert!((bright - 0.4775).abs() < 0.02, "bright texel {bright}");
    assert!((dark - 0.1194).abs() < 0.03, "dark texel {dark}");
    let green = before.color[(32 * 64 + 21) * 4 + 1];
    assert!((green - bright).abs() < 0.001, "expected a neutral texel");

    session.update_material(
        id,
        &Material {
            roughness: 0.9,
            ..material
        },
    )?;
    let after = session.render(SIZE, &RECIPE, &[])?;
    assert!((red(&after, 21) - bright).abs() < 0.01, "map survived edit");
    Ok(())
}

#[test]
fn cancellation_before_and_during_sampling_leaves_the_session_reusable() -> Result {
    if !available() {
        return Ok(());
    }
    let device = std::env::var("CYCLES_RS_TEST_DEVICE").unwrap_or_else(|_| "CPU".into());
    let mut session = Session::new(&device, 2)?;
    lit_floor(&mut session)?;
    let stop = AtomicBool::new(true);
    let outputs = Outputs {
        stop: Some(&stop),
        ..Outputs::default()
    };

    let started = Instant::now();
    let result = session.render_with(WORK_SIZE, &LONG, outputs);
    assert!(matches!(result, Err(ref error) if error.is::<Cancelled>()));
    assert!(started.elapsed() < Duration::from_secs(2));

    stop.store(false, Ordering::Relaxed);
    let monitor = session.monitor();
    let (result, sampling, waited) = std::thread::scope(|scope| {
        let stopper = scope.spawn(|| {
            let waiting = Instant::now();
            while monitor.progress() <= 0.0 && waiting.elapsed() < Duration::from_secs(45) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let sampling = monitor.progress() > 0.0;
            let requested = Instant::now();
            monitor.cancel();
            (sampling, requested)
        });
        let result = session.render_with(WORK_SIZE, &LONG, outputs);
        let (sampling, requested) = stopper.join().unwrap();
        (result, sampling, requested.elapsed())
    });
    assert!(sampling, "sampling should begin before the stop request");
    assert!(matches!(result, Err(ref error) if error.is::<Cancelled>()));
    assert!(waited < Duration::from_secs(2), "stopping took {waited:?}");

    // Cancelling while idle leaves the next render eligible to run.
    monitor.cancel();
    session.rect_light(
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 0.5],
        [0.5, 0.0, 0.0],
        [2.0; 3],
        false,
    )?;
    let frame = session.render_with(SIZE, &RECIPE, outputs)?;
    assert!(red(&frame, 32) > 0.4775, "both lights reach the floor");

    drop(session);
    monitor.cancel();
    assert_eq!(monitor.progress(), 0.0);
    Ok(())
}

#[test]
fn progressive_picture_can_cancel_without_becoming_a_completed_frame() -> Result {
    if !available() {
        return Ok(());
    }
    let device = std::env::var("CYCLES_RS_TEST_DEVICE").unwrap_or_else(|_| "CPU".into());
    let mut session = Session::with_snapshots(&device, 2)?;
    lit_floor(&mut session)?;
    let stop = AtomicBool::new(false);
    let mut received = false;
    let render_thread = std::thread::current().id();
    let result = session.render_progressive(
        WORK_SIZE,
        &LONG,
        Outputs {
            stop: Some(&stop),
            ..Outputs::default()
        },
        &mut |preview| {
            assert_eq!(std::thread::current().id(), render_thread);
            assert_eq!(preview.len(), 256 * 256 * 4);
            assert!(preview[(128 * 256 + 128) * 4] > 0.0);
            received = true;
            stop.store(true, Ordering::Relaxed);
        },
    );
    assert!(received, "expected an intermediate image");
    assert!(matches!(result, Err(ref error) if error.is::<Cancelled>()));

    let frame = session.render(SIZE, &RECIPE, &[1])?;
    assert_eq!(frame.size, SIZE);
    assert_eq!(frame.masks[0][CENTER], 1.0);
    assert!((red(&frame, 32) - 0.4775).abs() < 0.01);
    Ok(())
}
