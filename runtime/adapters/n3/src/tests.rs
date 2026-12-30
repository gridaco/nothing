use super::*;
use n3_render::glam::Vec2;
use nothing_spatial::Part;

#[test]
fn the_final_recipe_names_the_linked_renderer() {
    let sha = REVISION
        .split_whitespace()
        .nth(1)
        .unwrap()
        .trim_end_matches(',');
    let lock = include_str!("../../../Cargo.lock");
    let package = lock
        .split("[[package]]")
        .find(|body| body.contains("name = \"n3-render\""))
        .unwrap();
    assert!(package.contains(&format!("#{sha}\"")), "{package}");
}

#[test]
fn the_sun_delivers_the_hosts_irradiance_on_a_facing_surface() {
    let light = distant([0., -2., 0.], [1., 2., 3.]);
    let LightForm::Sun { direction, angle } = light.form else {
        panic!()
    };
    assert_eq!(direction, -Vec3::Y);
    // Integral of cos(theta) over a spherical cap of angular radius angle/2.
    let irradiance = light.radiance * (std::f32::consts::PI * (angle / 2.).sin().powi(2));
    assert!(irradiance.abs_diff_eq(Vec3::new(1., 2., 3.), 1e-5));
}

#[test]
fn a_wide_camera_preserves_the_vertical_field_and_looks_down_minus_z() {
    let lens = camera([2., 3., 4.], [0., 90., 0.], 90., [800, 400]);
    assert_eq!(lens.near, 0.01);
    assert!(lens.window_high.abs_diff_eq(Vec2::new(2., 1.), 1e-5));
    assert_eq!(lens.window_low, -lens.window_high);
    assert!(
        lens.to_world
            .transform_point3(-DVec3::Z)
            .abs_diff_eq(DVec3::new(1., 3., 4.), 1e-6)
    );
}

#[test]
fn a_child_follows_its_parent_around_a_pivot_in_metres() {
    let part = |path: &str, parent| Part {
        path: path.into(),
        parent,
        indices: 0..0,
        frame: std::array::from_fn(|i| std::array::from_fn(|j| if i == j { 1. } else { 0. })),
        pivot: [1., 0., 0.],
    };
    let mesh = Mesh {
        parts: vec![part("/Lid", None), part("/Lid/Screen", Some(0))],
        ..Default::default()
    };
    let world = pose::part_transforms(
        &mesh,
        &pose::rigid([0., 2., 0.], [0.; 3]),
        &[("/Lid", [0., 0., 90.])],
    );
    let screen = transform(world[1]);
    assert!(
        screen
            .transform_point3(DVec3::new(2., 0., 0.))
            .abs_diff_eq(DVec3::new(1., 3., 0.), 1e-6)
    );
}

#[test]
fn specular_colour_sets_the_tint_and_can_turn_off_the_base_highlight() {
    let mut swatch = nothing_spatial::Material {
        use_specular_workflow: true,
        metallic: 1.,
        clearcoat: 0.42,
        ..Default::default()
    };
    let cobalt = materials::settings(&swatch);
    assert_eq!(cobalt.specular_weight, 0.);
    assert_eq!(cobalt.base_metalness, 0.);
    assert_eq!(cobalt.coat_weight, 0.42);
    assert!(cobalt.specular_color.is_finite());
    swatch.specular = [0.01, 0.04, 0.02];
    let tint = materials::settings(&swatch);
    assert_eq!(tint.specular_color, Vec3::new(0.25, 1., 0.5));
    assert_eq!(tint.specular_weight, 1.);
}
