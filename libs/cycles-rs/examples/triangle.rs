use cycles_rs::{Cancelled, Material, Outputs, Recipe, Session, TriangleMesh};
use std::sync::atomic::{AtomicBool, Ordering};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = Session::with_snapshots("CPU", 2)?;
    let material = session.material(&Material {
        base_color: [0.6, 0.15, 0.05],
        roughness: 1.0,
        ..Material::default()
    })?;
    session.object(
        "Triangle",
        &TriangleMesh {
            positions: &[[-0.75, -0.6, 0.0], [0.75, -0.6, 0.0], [0.0, 0.7, 0.0]],
            normals: &[[0.0, 0.0, 1.0]; 3],
            uvs: &[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
            triangles: &[[0, 1, 2]],
            triangle_materials: &[0],
        },
        &[material],
        1,
    )?;
    session.camera(
        [0.0, 0.0, 2.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
        45.0,
        0.01,
    )?;
    session.background([0.0; 3], true);
    session.distant_light([0.0, 0.0, -1.0], [3.0; 3], 0.0)?;

    let recipe = Recipe {
        samples: 32,
        max_bounces: 1,
        clamp_indirect: 0.0,
        denoise: false,
        seed: 0,
    };
    let stop = AtomicBool::new(false);
    let mut received = false;
    let interrupted = session.render_progressive(
        [256, 256],
        &Recipe {
            samples: 200_000,
            ..recipe
        },
        Outputs {
            stop: Some(&stop),
            ..Outputs::default()
        },
        &mut |rgba| {
            assert_eq!(rgba.len(), 256 * 256 * 4);
            received = true;
            stop.store(true, Ordering::Relaxed);
        },
    );
    assert!(received, "expected an intermediate image");
    assert!(matches!(interrupted, Err(ref error) if error.is::<Cancelled>()));

    let frame = session.render([64, 64], &recipe, &[1])?;
    let center = 32 * 64 + 32;
    let rgba = &frame.color[center * 4..][..4];
    assert_eq!(frame.size, [64, 64]);
    assert_eq!(frame.masks[0][center], 1.0);
    assert!(rgba[0] > rgba[1] && rgba[1] > rgba[2]);
    println!(
        "Cancelled after an intermediate image and rendered again on {}",
        session.device()
    );
    println!("64 x 64 centre pixel in scene-linear RGBA {rgba:?}");
    Ok(())
}
