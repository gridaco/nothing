use super::*;
#[cfg(nothing_n3)]
mod n3;
use crate::{
    FrameRate, Project,
    camera::Camera,
    graphics::{
        self, FinalPicture, Graphic, PaintCache, PaintStats, PathTrace, Scalar, ScalarKey,
        SceneLayer, ScenePlane, Timing, UsdInstance,
    },
    render::{
        gpu::{FrameInputs, PrimaryPicture},
        ncf::testing,
    },
};
use nothing_spatial::{Material, Vertex};
use std::{fs, path::Path};

fn n(value: f32) -> Scalar {
    value.try_into().unwrap()
}

fn still(value: f32) -> AnimatedScalar {
    AnimatedScalar::Value(n(value))
}

/// From 0 to 160 degrees in ten frames.
fn turning() -> AnimatedScalar {
    let key = |frame, value| ScalarKey {
        frame,
        value: n(value),
        ease: Timing::Linear,
    };
    AnimatedScalar::Keys(vec![key(0, 0.), key(10, 160.)])
}

/// Three metres in front of the origin and so far to its right.
fn camera(right: f32) -> Camera {
    Camera::Perspective {
        id: "view".into(),
        position: [right, 0., 3.].map(still),
        rotation: Default::default(),
        fov_y: still(42.),
    }
}

/// Every point of it looks towards the camera.
fn sheet(corners: &[[f32; 3]], indices: Vec<u32>, material: Material) -> Arc<Mesh> {
    let corner = |&position| Vertex {
        position,
        normal: [0., 0., 1.],
        material: 0,
        uv: [0.; 2],
    };
    Arc::new(Mesh {
        vertices: corners.iter().map(corner).collect(),
        indices,
        materials: vec![material],
        ..Default::default()
    })
}

fn frame(
    gpu: &Gpu,
    cache: &mut PaintCache,
    scene: &Graphic,
    clock: u32,
    camera: &Camera,
    size: [u32; 2],
    raster: RasterTarget,
) -> Result<(Vec<u8>, PaintStats)> {
    let inputs = FrameInputs {
        graphic: Some(scene),
        clock,
        camera: Some(camera),
        raster,
        ..FrameInputs::only(size, PrimaryPicture::Background([0; 3]))
    };
    gpu.compose(&inputs, cache)
}

/// Two white bars, 70 by 46 pixels, that stand upright in the middle of a red
/// sheet. On the right, the sheet is closer to the camera.
#[test]
fn a_tilted_mesh_passes_through_a_scene_and_stays_resident_when_seeking() -> Result<()> {
    const RED: [u8; 4] = [255, 0, 0, 255];
    const WHITE: [u8; 4] = [255; 4];
    let gpu = Gpu::new()?;
    let red = Material {
        diffuse: [0.; 3],
        emissive: [1., 0., 0.],
        specular: [0.; 3],
        roughness: 1.,
        clearcoat_roughness: 1.,
        ..Default::default()
    };
    let corners = [
        [-2., -2., -0.8],
        [2., -2., 0.8],
        [2., 2., 0.8],
        [-2., 2., -0.8],
    ];
    let bars = testing::source(
        r##"<scene width="70" height="46"><shape><path d="M0 0H30V46H0Z M40 0H70V46H40Z"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></scene>"##,
    )?;
    let scene = |models| {
        Graphic::Scene3d(Box::new(Scene3d {
            pixels_per_meter: n(36.),
            models,
            planes: vec![ScenePlane {
                position: [-0.96, 0.64, 0.].map(n),
                scene: Arc::new(bars.clone()).layer(FrameRate(24, 1)),
            }],
            ..Default::default()
        }))
    };
    let only_bars = scene(vec![]);
    let both = scene(vec![UsdInstance {
        source: "depth-fixture.usda".into(),
        prim: "/Card".into(),
        rotation_y: turning(),
        ..Default::default()
    }]);
    let mut cache = PaintCache::default();
    cache.meshes.insert(
        ("depth-fixture.usda".into(), "/Card".into()),
        sheet(&corners, vec![0, 1, 2, 0, 2, 3], red),
    );
    let size = [97, 80];
    let (view, native) = (camera(0.), RasterTarget::native(size));
    let mut draw = |scene: &Graphic, clock, camera: &Camera, raster| {
        frame(&gpu, &mut cache, scene, clock, camera, size, raster)
    };
    let (reference, _) = draw(&only_bars, 0, &view, native)?;
    let (picture, cold) = draw(&both, 0, &view, native)?;
    let mut bars_in_front = 0;
    let mut sheet_in_front = 0;
    let pixels = |picture| <[u8]>::as_chunks::<4>(picture).0;
    for (i, (bar, mixed)) in pixels(&reference).iter().zip(pixels(&picture)).enumerate() {
        if bar[1] < 250 {
            continue;
        }
        let x = i as u32 % size[0];
        if x < size[0] / 2 - 2 && mixed[1] > 250 {
            bars_in_front += 1;
        }
        if x > size[0] / 2 + 2 && *mixed == RED {
            sheet_in_front += 1;
        }
    }
    assert!(
        bars_in_front > 30 && sheet_in_front > 30,
        "{bars_in_front} pixels of the bars in front, {sheet_in_front} behind"
    );
    assert_eq!((cold.spatial_passes, cold.mesh_uploads), (1, 1));
    let (turned, warm) = draw(&both, 10, &view, native)?;
    assert_ne!(picture, turned);
    assert_eq!((warm.mesh_uploads, warm.ncf_paints), (0, 0));
    let beside = camera(0.25);
    let (reframed, edit) = draw(&both, 0, &beside, native)?;
    assert_ne!(picture, reframed);
    assert_eq!((edit.mesh_uploads, edit.ncf_paints), (0, 0));
    assert_eq!(picture, draw(&both, 0, &view, native)?.0);

    // The coprime authored dimensions require a different basis from this
    // rounded fitted grid. Projection retains the full authored framing.
    let fitted = RasterTarget::for_extent(size, [45, 38]);
    let (smaller, counts) = draw(&both, 0, &view, fitted)?;
    assert_eq!(counts.final_target_size, [45, 38]);
    assert_eq!(counts.readback_size, [45, 38]);
    assert_eq!(counts.readback_row_pitch, 256);
    assert_eq!(counts.spatial_passes, 1);
    assert_eq!(counts.spatial_render_extent, [45, 38]);
    assert_eq!(counts.mesh_uploads, 0);
    // Compare landmarks well inside a surface, away from the separately
    // sampled silhouettes.
    for (x, y, color) in [(10, 5, RED), (32, 10, RED), (37, 28, RED), (13, 19, WHITE)] {
        assert_eq!(pixels(&smaller)[y * 45 + x], color);
        let [x, y] = [x * size[0] as usize / 45, y * size[1] as usize / 38];
        assert_eq!(pixels(&picture)[y * size[0] as usize + x], color);
    }
    assert_ne!(smaller, draw(&both, 0, &beside, fitted)?.0);
    assert_eq!(picture, draw(&both, 0, &view, native)?.0);
    Ok(())
}

#[test]
fn a_fitted_draft_reuses_the_native_final_across_output_sizes() -> Result<()> {
    let gpu = Gpu::new()?;
    let size = [1921, 1080];
    let scene = Graphic::Scene3d(Box::new(Scene3d {
        pixels_per_meter: n(36.),
        rect_lights: vec![graphics::RectLight {
            center: [0., 2., 2.].map(n),
            aim: [n(0.); 3],
            size: [n(2.); 2],
            intensity: n(1.),
            color: [255; 3],
        }],
        path_trace: Some(PathTrace {
            samples: 4,
            bounces: 2,
            clamp: n(0.),
            denoise: false,
            seed: 42,
        }),
        ..Default::default()
    }));
    let mut cache = PaintCache::default();
    let draw =
        |cache: &mut PaintCache, raster| frame(&gpu, cache, &scene, 0, &camera(0.), size, raster);
    let fitted = RasterTarget::for_viewport(
        size,
        size.map(f64::from),
        false,
        crate::render_runtime::RenderSize::Fit([320, 240]),
    )?;
    let (_, draft) = draw(&mut cache, fitted)?;
    assert_eq!(draft.path_traced_draft, 1);
    assert_eq!(draft.spatial_render_extent, [320, 180]);
    assert_eq!(draft.final_target_size, [320, 180]);
    assert_eq!(draft.readback_size, [320, 180]);
    let pending = cache.finals.take_pending();
    assert_eq!(pending.len(), 1);
    let request = &pending[0];
    assert_eq!(request.size, size);
    let color = [161, 122, 80, 255];
    cache.finals.insert(
        request.key,
        FinalPicture {
            size,
            rgba: color.repeat((size[0] * size[1]) as usize),
        },
    )?;
    for raster in [
        fitted,
        RasterTarget::native(size),
        RasterTarget::for_extent(size, [19, 16]),
    ] {
        let (rgba, stats) = draw(&mut cache, raster)?;
        assert_eq!(stats.path_traced_final, 1);
        assert_eq!(stats.path_traced_draft, 0);
        assert_eq!(stats.spatial_passes, 0);
        assert_eq!(stats.final_target_size, raster.size);
        assert!(rgba.chunks_exact(4).all(|pixel| pixel == color));
        assert!(cache.finals.take_pending().is_empty());
    }
    Ok(())
}

/// The card and its light, with what its screens show.
fn traced(surfaces: Vec<LiveSurface>) -> Graphic {
    Graphic::Scene3d(Box::new(Scene3d {
        pixels_per_meter: n(1.),
        models: vec![UsdInstance {
            source: "card.usda".into(),
            prim: "/Card".into(),
            position: [0., 0.5, -1.].map(n),
            rotation_y: turning(),
            surfaces,
            ..Default::default()
        }],
        rect_lights: vec![graphics::RectLight {
            center: [0., 2., 2.].map(n),
            aim: [n(0.); 3],
            size: [2., 1.].map(n),
            intensity: n(3.),
            color: [255, 240, 220],
        }],
        path_trace: Some(PathTrace {
            samples: 48,
            bounces: 8,
            clamp: n(10.),
            denoise: true,
            seed: 42,
        }),
        ..Default::default()
    }))
}

/// The key of the finished picture that a frame asks for.
fn key(gpu: &Gpu, scene: &Graphic, clock: u32) -> Result<u64> {
    let material = Material {
        slot: match scene {
            Graphic::Scene3d(scene) if !scene.models[0].surfaces.is_empty() => "/Screen".into(),
            _ => String::new(),
        },
        ..Default::default()
    };
    let corners = [[0.; 3], [1., 0., 0.], [0., 1., 0.]];
    let mut cache = PaintCache::default();
    cache.meshes.insert(
        ("card.usda".into(), "/Card".into()),
        sheet(&corners, vec![0, 1, 2], material),
    );
    let size = [96, 54];
    let native = RasterTarget::native(size);
    frame(gpu, &mut cache, scene, clock, &camera(0.), size, native)?;
    let pending = cache.finals.take_pending();
    let [request] = pending.as_slice() else {
        anyhow::bail!("{} requests", pending.len());
    };
    Ok(request.key.0)
}

/// People keep these pictures on their disks. With other keys, all of them
/// would be traced again.
#[test]
fn finished_pictures_keep_their_keys() -> Result<()> {
    #[cfg(nothing_n3)]
    if path_trace::selected()? == path_trace::Tracer::N3 {
        let gpu = Gpu::new()?;
        let scene = traced(vec![]);
        assert_eq!(key(&gpu, &scene, 0)?, 0x8275_d2d7_d11b_8bb5);
        assert_eq!(key(&gpu, &scene, 7)?, 0x702a_54bc_7184_552c);
        return Ok(());
    }
    if path_trace::device() != "METAL" {
        return Ok(()); // It counts, and this is about the usual one.
    }
    let gpu = Gpu::new()?;
    let scene = traced(vec![]);
    assert_eq!(key(&gpu, &scene, 0)?, 0x9bdd_9712_3167_4dc2);
    assert_eq!(key(&gpu, &scene, 7)?, 0x8916_210c_2f52_248d);
    Ok(())
}

#[test]
fn a_finished_picture_belongs_to_what_the_film_showed_when_it_was_opened() -> Result<()> {
    let gpu = Gpu::new()?;
    let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/images/webp");
    let [decal, other] = ["decal", "linear-rgb"].map(|name| format!("{name}.generated.webp"));
    let folder = tempfile::tempdir()?;
    let image = folder.path().join("screen.webp");
    let file = folder.path().join("screen.nothing");
    fs::write(
        &file,
        r#"<scene width="24" height="16"><shape><rect anchor-u="0" anchor-v="0" width="24" height="16"/><fill><paint><image href="screen.webp"/></paint></fill></shape></scene>"#,
    )?;
    let open = || -> Result<Graphic> {
        let film = Project::load(&file)?;
        let shown: &SceneLayer = film.scenes().next().context("the scene")?;
        Ok(traced(vec![LiveSurface {
            slot: "/Screen".into(),
            role: SurfaceRole::Emissive,
            size: [24, 16],
            scene: shown.scene.layer(FrameRate(24, 1)),
            emission: n(1.),
            glow: n(1.),
        }]))
    };
    fs::copy(images.join(&decal), &image)?;
    let accepted = open()?;
    // Even the first request can come after the file is gone.
    fs::remove_file(&image)?;
    let before = key(&gpu, &accepted, 0)?;
    assert_ne!(before, key(&gpu, &accepted, 1)?);
    fs::copy(images.join(other), &image)?;
    assert_eq!(before, key(&gpu, &accepted, 0)?);
    assert_ne!(before, key(&gpu, &open()?, 0)?);
    // The same image again asks for the same picture.
    fs::copy(images.join(decal), &image)?;
    assert_eq!(before, key(&gpu, &open()?, 0)?);
    Ok(())
}
