//! Real Metal device tests. Run with the default Apple silicon renderer.
use super::*;
use crate::{Engine, graphics::FinalRequest, render::gpu::n3::Trace};
use nothing_spatial::Part;

const SIZE: [u32; 2] = [96, 96];

fn drawing(color: &str, size: [u32; 2]) -> Result<LiveSurface> {
    let [w, h] = size;
    let xml = format!(
        r##"<scene width="{w}" height="{h}">
        <shape><path d="M0 0 H{w} V{} H0Z"/><fill><paint><solid color="{color}"/></paint></fill></shape>
        <shape><path d="M0 {} H{} V{h} H0Z"/><fill><paint><solid color="#00FF00FF"/></paint></fill></shape>
    </scene>"##,
        h / 2,
        h / 2,
        w / 2
    );
    Ok(LiveSurface {
        slot: "/Screen".into(),
        role: SurfaceRole::Unlit,
        size,
        scene: Arc::new(testing::source(&xml)?).layer(FrameRate(24, 1)),
        emission: n(1.),
        glow: n(1.),
    })
}

fn card() -> PaintCache {
    let mut mesh = Mesh::default();
    mesh.materials.push(Material {
        slot: "/Screen".into(),
        diffuse: [0.5; 3],
        ..Default::default()
    });
    for uv in [[0., 0.], [1., 0.], [1., 1.], [0., 1.]] {
        mesh.vertices.push(Vertex {
            normal: [0., 0., 1.],
            position: [2. * uv[0] - 1., 2. * uv[1] - 1., 0.],
            uv,
            material: 0,
        });
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    mesh.parts.push(Part {
        path: "/Card".into(),
        parent: None,
        indices: 0..6,
        frame: std::array::from_fn(|i| std::array::from_fn(|j| if i == j { 1. } else { 0. })),
        pivot: [0.; 3],
    });
    let mut cache = PaintCache::default();
    cache
        .meshes
        .insert(("card.usda".into(), "/Card".into()), Arc::new(mesh));
    cache
}

fn request(gpu: &Gpu, cache: &mut PaintCache, surfaces: Vec<LiveSurface>) -> Result<FinalRequest> {
    let mut card = traced(surfaces);
    let Graphic::Scene3d(scene) = &mut card else {
        unreachable!()
    };
    scene.models[0].position = [n(0.); 3];
    scene.models[0].rotation_y = still(0.);
    let (_, stats) = frame(
        gpu,
        cache,
        &card,
        0,
        &camera(0.),
        SIZE,
        RasterTarget::native(SIZE),
    )?;
    assert_eq!(stats.n3_live, 1);
    let mut pending = cache.finals.take_pending();
    assert_eq!(pending.len(), 1);
    Ok(pending.pop().unwrap())
}

fn paint(gpu: &Gpu, cache: &PaintCache, request: &FinalRequest) -> Result<FinalPicture> {
    let mut trace = Trace::start(gpu, request, &cache.meshes)?;
    trace.advance(gpu, 32)?;
    let picture = trace.picture(gpu, request)?;
    trace.release(gpu);
    Ok(picture)
}

fn pixel(p: &FinalPicture, x: usize, y: usize) -> [u8; 4] {
    p.rgba.as_chunks::<4>().0[y * p.size[0] as usize + x]
}

#[test]
#[ignore = "requires the painter's N3-capable Metal device"]
fn a_redrawn_binding_invalidates_the_same_linear_picture() -> Result<()> {
    use nothing_spatial_n3::{self as bridge, Ink, Model, Studio, Surface, render::Renderer};
    let gpu = Gpu::new()?;
    let texture = gpu.render_texture("test drawing", [16, 16]);
    let cache = card();
    let model = Model {
        mesh: &cache.meshes[&("card.usda".into(), "/Card".into())],
        source: Path::new("card.usda"),
        prim: "/Card",
        content: 1,
        position: [0.; 3],
        rotation: [0.; 3],
        parts: vec![],
        surfaces: vec![Surface {
            slot: "/Screen",
            texture: &texture,
            redrawn: true,
            ink: Ink::Unlit,
        }],
    };
    let models = [model];
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, bridge::SEARCH)?;
    let mut studio = Studio::new(&renderer, &models)?;
    let view = bridge::camera([0., 0., 2.], [0.; 3], 30., SIZE);
    let camera = studio.update(&models, &[], [0.; 3], view)?;
    let mut picture = renderer.new_picture(SIZE.into(), camera)?;
    for color in [wgpu::Color::RED, wgpu::Color::BLUE, wgpu::Color::RED] {
        let mut commands = gpu.device.create_command_encoder(&Default::default());
        Gpu::clear(&mut commands, &texture, color);
        gpu.card.started(gpu.queue.submit([commands.finish()]))?;
        studio.update(&models, &[], [0.; 3], view)?;
        renderer.finish(&mut studio.scene, &mut picture, 2)?;
        // Only read the rendered result. The input never left the card.
        let linear = picture.read_color()?[48 * 96 + 48];
        let expected = [color.r as f32, color.g as f32, color.b as f32];
        assert!(
            linear.abs_diff_eq(expected.into(), 0.001),
            "{linear:?} {expected:?}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires the painter's N3-capable Metal device"]
fn a_superseded_view_stops_before_the_next_submission_and_allows_retry() -> Result<()> {
    use std::sync::atomic::AtomicBool;

    let gpu = Gpu::new()?;
    let mut cache = card();
    let shot = request(&gpu, &mut cache, vec![drawing("#FF0000FF", [32, 32])?])?;
    let mut stats = PaintStats::default();
    let mut commands = gpu.device.create_command_encoder(&Default::default());
    let cancelled = Arc::new(AtomicBool::new(true));
    let result = crate::render_runtime::with_retry_cancelled(cancelled, || {
        gpu.n3_live(&mut commands, &shot, &cache.meshes, SIZE, &mut stats)
    });
    assert!(result.is_err_and(|error| error.to_string().contains("cancelled")));
    assert_eq!(stats.n3_live, 0);
    assert_eq!(stats.n3_warmup, 0);
    let mut commands = gpu.device.create_command_encoder(&Default::default());
    let texture = gpu.n3_live(&mut commands, &shot, &cache.meshes, SIZE, &mut stats)?;
    let output = gpu.readback(commands, &texture)?;
    assert_eq!(stats.n3_live, 1);
    assert_eq!(
        output.pixels.as_chunks::<4>().0[24 * 96 + 48],
        [255, 0, 0, 255]
    );
    Ok(())
}

#[test]
#[ignore = "requires the painter's N3-capable Metal device"]
fn the_live_view_follows_artwork_changes_at_a_fixed_camera() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut cache = card();
    let a = request(&gpu, &mut cache, vec![drawing("#FF0000FF", [32, 32])?])?;
    let b = request(&gpu, &mut cache, vec![drawing("#0000FFFF", [64, 64])?])?;
    for (shot, expected) in [
        (&a, [255, 0, 0, 255]),
        (&b, [0, 0, 255, 255]),
        (&a, [255, 0, 0, 255]),
    ] {
        let mut commands = gpu.device.create_command_encoder(&Default::default());
        let mut stats = PaintStats::default();
        let texture = gpu.n3_live(&mut commands, shot, &cache.meshes, SIZE, &mut stats)?;
        let output = gpu.readback(commands, &texture)?;
        assert_eq!(stats.n3_live, 1);
        assert_eq!(output.pixels.as_chunks::<4>().0[24 * 96 + 48], expected);
        assert_eq!(output.pixels.as_chunks::<4>().0[72 * 96 + 72], [0; 4]);
    }
    Ok(())
}

#[test]
#[ignore = "requires the painter's N3-capable Metal device"]
fn a_rejected_material_names_its_model_and_slot_and_allows_retry() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut cache = card();
    let shot = request(&gpu, &mut cache, vec![])?;
    let unsupported = |cache: &mut PaintCache, enabled: bool| {
        let mesh = cache.meshes.values_mut().next().unwrap();
        Arc::make_mut(mesh).materials[0].maps.occlusion =
            enabled.then_some(nothing_spatial::TextureMap {
                image: 0,
                channel: nothing_spatial::TextureChannel::R,
                srgb: false,
                scale: [1.; 4],
                bias: [0.; 4],
            });
    };
    gpu.n3.take();
    unsupported(&mut cache, true);
    let Err(error) = paint(&gpu, &cache, &shot) else {
        panic!("accepted an occlusion map")
    };
    let message = format!("{error:#}");
    for part in ["card.usda", "/Card", "/Screen", "occlusion"] {
        assert!(message.contains(part), "{message}");
    }
    unsupported(&mut cache, false);
    paint(&gpu, &cache, &shot)?;
    Ok(())
}

#[test]
#[ignore = "requires the painter's N3-capable Metal device"]
fn a_nothing_drawing_reaches_n3_with_orientation_alpha_and_its_own_colors() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut cache = card();
    let first = request(&gpu, &mut cache, vec![drawing("#FF008080", [32, 32])?])?;
    let a = paint(&gpu, &cache, &first)?;
    // Encoded after premultiplication in linear light. Blue at half coverage
    // distinguishes decoding twice, and multiplying the stored values.
    let p = pixel(&a, 48, 24);
    assert!(
        p[0].abs_diff(188) <= 2 && p[1] < 2 && p[2].abs_diff(93) <= 2 && p[3].abs_diff(128) <= 2,
        "{p:?}"
    );
    assert_eq!(pixel(&a, 24, 72), [0, 255, 0, 255]);
    assert_eq!(pixel(&a, 72, 72), [0; 4]);
    // A different, larger drawing replaces the binding on this same scene.
    let second = request(&gpu, &mut cache, vec![drawing("#4080FFFF", [64, 64])?])?;
    assert_ne!(first.key, second.key);
    let b = paint(&gpu, &cache, &second)?;
    let p = pixel(&b, 48, 24);
    assert!(
        p[0].abs_diff(64) <= 1 && p[1].abs_diff(128) <= 1 && p[2..] == [255, 255],
        "{p:?}"
    );
    assert_eq!(a.rgba, paint(&gpu, &cache, &first)?.rgba);
    gpu.n3.take();
    assert_eq!(b.rgba, paint(&gpu, &cache, &second)?.rgba);
    Ok(())
}

#[test]
#[ignore = "requires the painter's N3-capable Metal device"]
fn a_rectangle_shines_along_the_authored_normal() -> Result<()> {
    let gpu = Gpu::new()?;
    let mut cache = card();
    let mut shot = request(&gpu, &mut cache, vec![])?;
    shot.rects[0].center = [0., 0., 1.];
    shot.rects[0].edge_u = [1., 0., 0.];
    shot.rects[0].edge_v = [0., -1., 0.];
    let a = paint(&gpu, &cache, &shot)?;
    assert!(pixel(&a, 48, 48)[0] > 80);
    shot.rects[0].edge_v[1] = 1.;
    assert_eq!(pixel(&paint(&gpu, &cache, &shot)?, 48, 48), [0, 0, 0, 255]);
    shot.rects[0].edge_v[1] = -1.;
    assert_eq!(a.rgba, paint(&gpu, &cache, &shot)?.rgba);
    Ok(())
}

#[cfg(nothing_openusd)]
#[test]
#[ignore = "requires OpenUSD and the painter's N3-capable Metal device"]
fn the_recorder_display_changes_directly_and_in_reflection() -> Result<()> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/recorder/studio/main.nothing");
    let mut project = Project::load(&path)?;
    project.size = [640, 360];
    let set_screen = |project: &mut Project, color: &str| -> Result<()> {
        let Some(Graphic::Scene3d(scene)) = &mut project.shots[0].graphic else {
            anyhow::bail!("expected a studio")
        };
        let model = scene
            .models
            .iter_mut()
            .find(|m| m.prim == "/World/Recorder")
            .context("recorder model")?;
        let mut art = drawing(color, [256, 128])?;
        art.slot = "/World/_materials/Display".into();
        art.role = SurfaceRole::Emissive;
        art.emission = n(2.);
        art.glow = n(4.);
        model.surfaces = vec![art];
        scene.path_trace.as_mut().unwrap().samples = 32;
        Ok(())
    };
    set_screen(&mut project, "#FF0000FF")?;
    let mut engine = Engine::new(project)?;
    let (a, traced) = engine.render_final(59)?;
    assert_eq!(traced, 1);
    set_screen(&mut engine.project, "#0000FFFF")?;
    let (b, traced) = engine.render_final(59)?;
    assert_eq!(traced, 1);
    if let Some(directory) = std::env::var_os("NOTHING_N3_STUDY") {
        for (name, picture) in [("red.png", &a), ("blue.png", &b)] {
            let output = fs::File::create_new(Path::new(&directory).join(name))?;
            let mut image = png::Encoder::new(output, 640, 360);
            image.set_color(png::ColorType::Rgba);
            image.write_header()?.write_image_data(&picture.rgba)?;
        }
    }
    let colored = |y: std::ops::Range<usize>| {
        let rows = |frame: &crate::Frame| {
            frame.rgba.as_chunks::<4>().0[y.start * 640..y.end * 640].to_vec()
        };
        rows(&a)
            .into_iter()
            .zip(rows(&b))
            .filter(|(a, b)| {
                i16::from(a[0]) - i16::from(a[2]) > 24 && i16::from(b[2]) - i16::from(b[0]) > 24
            })
            .count()
    };
    let display = colored(20..185);
    let reflected = colored(222..340);
    println!(
        "Recorder pixels changing from red to blue in display {display}, below display {reflected}"
    );
    assert!(display > 4000 && reflected > 100);
    set_screen(&mut engine.project, "#FF0000FF")?;
    let (again, traced) = engine.render_final(59)?;
    assert_eq!(traced, 0);
    assert_eq!(again.rgba, a.rgba);
    Ok(())
}

#[cfg(nothing_openusd)]
#[test]
#[ignore = "requires OpenUSD and the painter's N3-capable Metal device"]
fn the_first_camera_position_cannot_change_a_later_final() -> Result<()> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/recorder/studio/main.nothing");
    let mut project = Project::load(&path)?;
    project.size = [448, 252];
    let Some(Graphic::Scene3d(scene)) = &mut project.shots[0].graphic else {
        anyhow::bail!("expected a studio")
    };
    scene.path_trace.as_mut().unwrap().samples = 8;
    let at = |start| -> Result<_> {
        let mut engine = Engine::new(project.clone())?;
        engine.render_final(start)?;
        let (frame, traced) = engine.render_final(59)?;
        assert_eq!(traced, 1);
        Ok(frame.rgba)
    };
    let forward = at(0)?;
    let reverse = at(119)?;
    assert!(forward == reverse, "rounding depends on the initial view");
    Ok(())
}

#[cfg(nothing_openusd)]
#[test]
#[ignore = "requires OpenUSD, N3, Metal and the movie encoder"]
fn only_a_completed_picture_can_enter_the_store_or_a_movie() -> Result<()> {
    use crate::export::{write_mp4, write_mp4_with_progress};
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/aperture/studio/main.nothing");
    let mut project = Project::load(&path)?;
    project.size = [288, 192];
    assert_eq!(project.duration()?, 1);
    let mut engine = Engine::new(project)?;
    let store = tempfile::tempdir()?;
    engine
        .graphics
        .finals
        .persist_in(store.path().into(), 1 << 23)?;
    let cancel = engine.final_cancel();
    cancel.cancel();
    assert!(engine.trace_frame(0, None).is_err());
    assert_eq!(fs::read_dir(store.path())?.count(), 0);
    cancel.rearm();
    let mut previews = 0;
    let stopped = engine.trace_frame(
        0,
        Some(&mut |frame| {
            assert_eq!(frame.trace.graphics.path_traced_preview, 1);
            previews += 1;
            cancel.cancel();
        }),
    );
    let Err(error) = stopped else {
        panic!("published interrupted sample")
    };
    assert!(format!("{error:#}").contains("interrupted"));
    assert_eq!(previews, 1);
    assert_eq!(fs::read_dir(store.path())?.count(), 0);
    cancel.rearm();
    let (approved, traced) = engine.render_final(0)?;
    assert_eq!(traced, 1);
    assert_eq!(approved.trace.graphics.n3_final, 1);
    assert_eq!(fs::read_dir(store.path())?.count(), 1);

    let movies = tempfile::tempdir()?;
    let path = movies.path().join("approved.mp4");
    let mut export = engine.fork_with_policy(engine.render_policy())?;
    // The fork has its own device. Deny *any* attempt to resample.
    export.final_cancel().cancel();
    let (reused, traced) = export.render_final(0)?;
    assert_eq!(traced, 0);
    assert_eq!(approved.rgba, reused.rgba);
    let interrupted = write_mp4_with_progress(&mut export, &path, None, |done| {
        anyhow::ensure!(done == 0, "cancel before publish");
        Ok(())
    });
    assert!(interrupted.is_err());
    assert_eq!(fs::read_dir(movies.path())?.count(), 0);
    let report = write_mp4(&mut export, &path)?;
    assert!(path.is_file());
    println!("Reused Aperture Final RGBA digest {}", report.rgba_sha256);
    Ok(())
}
