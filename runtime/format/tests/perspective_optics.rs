//! Check perspective compositing and the optical footprint of defocus.
use nothing_format::ncf::perspective::{Camera, Plane, PlanePose, Texture, render};

#[test]
fn empty_textures_leave_compositing_unchanged_and_still_require_validation() {
    let mut camera = Camera {
        position: [0.; 3],
        rotation: [0.; 3],
        focal_length_mm: 36.,
        sensor_width_mm: 36.,
        f_stop: 0.,
        focus_distance: 100.,
        meters_per_unit: 0.001,
        clip_near: 1.,
        clip_far: 1000.,
    };
    let plane = |width, height, rgba| Plane {
        pose: PlanePose {
            translation: [0., 0., -100.],
            rotation: [0.; 3],
        },
        texture: Texture {
            origin: [-50.; 2],
            pixels_per_unit: 0.02,
            width,
            height,
            rgba,
        },
    };
    let red = || plane(2, 2, [128, 0, 0, 128].repeat(4));
    let blue = || plane(2, 2, [0, 0, 128, 128].repeat(4));
    let empty_width = || plane(0, 2, Vec::new());
    let empty_height = || plane(2, 0, Vec::new());
    let resolve = |camera: &Camera, planes: &[Plane]| {
        render(camera, [4.; 2], [4; 2], planes, [0, 64, 0, 128])
    };

    for f_stop in [0., 4.] {
        camera.f_stop = f_stop;
        let with_empty = [empty_width(), red(), empty_height(), blue()];
        assert_eq!(
            resolve(&camera, &with_empty).unwrap(),
            resolve(&camera, &[red(), blue()]).unwrap(),
        );
        assert_eq!(
            resolve(&camera, &[red(), empty_height()]).unwrap(),
            resolve(&camera, &[red()]).unwrap(),
        );
        assert_eq!(
            resolve(&camera, &[empty_width(), empty_height()]).unwrap(),
            resolve(&camera, &[]).unwrap(),
        );
    }
    assert!(resolve(&camera, &[plane(0, 2, vec![0; 4])]).is_err());
}

#[test]
fn matched_framing_and_aperture_diameter_predict_the_defocus_footprint() {
    let marker = Plane {
        pose: PlanePose {
            translation: [5., -3., -100.],
            rotation: [0.; 3],
        },
        texture: Texture {
            origin: [-1.5, -1.5],
            pixels_per_unit: 1.,
            width: 3,
            height: 3,
            rgba: vec![255; 3 * 3 * 4],
        },
    };
    let mut camera = Camera {
        position: [0.; 3],
        rotation: [0.; 3],
        focal_length_mm: 36.,
        sensor_width_mm: 36.,
        f_stop: 2.,
        focus_distance: 100.,
        meters_per_unit: 0.001,
        clip_near: 1.,
        clip_far: 1000.,
    };
    let measure = |c: &Camera| {
        let image = render(
            c,
            [300., 100.],
            [300, 100],
            std::slice::from_ref(&marker),
            [0; 4],
        )
        .unwrap();
        let (mut mass, mut mx, mut my, mut moment) = (0., 0., 0., 0.);
        for (i, px) in image.chunks_exact(4).enumerate() {
            let alpha = f64::from(px[3]) / 255.;
            let x = (i % 300) as f64 + 0.5;
            let y = (i / 300) as f64 + 0.5;
            mass += alpha;
            mx += x * alpha;
            my += y * alpha;
            moment += alpha * ((x - 165.).powi(2) + (y - 41.).powi(2));
        }
        assert!((mx / mass - 165.).abs() < 0.15 && (my / mass - 41.).abs() < 0.15);
        moment / mass
    };
    let focused = measure(&camera);
    camera.focus_distance = 200.;
    let observed = measure(&camera) - focused;
    // With g=300, A=18 and depths 100 and 200, the circle diameter is 27 px.
    // A uniformly illuminated disk has mean squared radial distance D²/8.
    assert!(
        (observed - 27_f64.powi(2) / 8.).abs() < 2.,
        "variance {observed}"
    );
    camera.f_stop = 4.;
    let stopped_down = measure(&camera) - focused;
    assert!((stopped_down / observed - 0.25).abs() < 0.02);
    camera.f_stop = 2.;
    camera.focal_length_mm = 18.;
    camera.sensor_width_mm = 18.;
    assert!((measure(&camera) - focused - stopped_down).abs() < 0.01);
}
