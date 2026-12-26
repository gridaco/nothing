//! How the pictures of a film's rows lie on each other.
use super::Film;
use crate::{Engine, Project, graphics::Exposure};
use anyhow::Result;

fn pixel(picture: &[u8], width: usize, [x, y]: [usize; 2]) -> [u8; 4] {
    picture[(y * width + x) * 4..][..4].try_into().unwrap()
}

/// A rectangle without soft edges.
fn block([x, y, width, height]: [u32; 4], color: &str) -> String {
    format!(
        r#"<shape translate-x="{x}" translate-y="{y}"><rect width="{width}" height="{height}" anchor-u="0" anchor-v="0"/><fill><paint><solid color="{color}"/></paint></fill></shape>"#
    )
}

/// Rows of a picture lie farther apart on the graphics card than they are long.
#[test]
fn scenes_mix_as_light_and_every_row_keeps_its_place() -> Result<()> {
    let head = "composition fps 30/1 size 641x3\n[0,1) V1 ends.nothing\n";
    let film = Film::new(head)?;
    let ends: String = (0..3)
        .map(|row| block([640, row, 1, 1], &format!("#{row:02X}64C9FF")))
        .collect();
    film.write("ends.nothing", &format!("<scene>{ends}</scene>"))?;
    let below = Engine::new(film.load()?)?.render(0)?.rgba;
    for row in 0..3 {
        assert_eq!(pixel(&below, 641, [0, row]), [0, 0, 0, 255]);
        assert_eq!(pixel(&below, 641, [640, row]), [row as u8, 100, 201, 255]);
    }

    let half = block([0, 1, 1, 1], "#FFFFFF80");
    film.write("half.nothing", &format!("<scene>{half}</scene>"))?;
    film.write(
        "composition.timeline",
        &format!("{head}[0,1) V2 half.nothing\n"),
    )?;
    let mut both = Engine::new(film.load()?)?.render(0)?.rgba.to_vec();
    let mixed = pixel(&both, 641, [0, 1]);
    assert!((187..=189).contains(&mixed[0]), "{mixed:?}");
    assert_eq!(mixed, [mixed[0], mixed[0], mixed[0], 255]);
    both[641 * 4..][..4].copy_from_slice(&[0, 0, 0, 255]);
    assert_eq!(both, *below);
    Ok(())
}

/// Nothing in a film can ask for this yet. While a frame lasts, the shutter is
/// open for a part of it, and what it sees counts as light.
#[test]
fn an_open_shutter_sees_a_scene_at_each_of_its_moments() -> Result<()> {
    let film = Film::new("composition fps 30/1 size 40x8\n[0,3) V1 bar.nothing\n")?;
    // It moves by its own width in a quarter of a frame.
    film.write(
        "bar.nothing",
        &format!(
            r#"<scene frame-rate="30"><group><animate attributeName="translate-x" fill="freeze"><key frame="0" value="-2" ease="linear"/><key frame="2" value="30"/></animate>{}</group></scene>"#,
            block([0, 0, 4, 8], "#FFFFFFFF")
        ),
    )?;
    let project = film.load()?;
    let still = Engine::new(project.clone())?.render(1)?.rgba;
    let mut engine = Engine::new(Project {
        exposure: Some(Exposure {
            samples: 4,
            angle_degrees: 360,
        }),
        ..project
    })?;
    let frame = engine.render(1)?;
    assert_eq!(frame.trace.graphics.temporal_samples, 4);
    let row = |picture: &[u8]| [15, 16, 20, 24, 28, 31, 32].map(|x| pixel(picture, 40, [x, 4])[0]);
    assert_eq!(row(&still), [255, 255, 0, 0, 0, 0, 0]);
    // It is never where the frame begins or ends, but at the middle of each
    // quarter. A quarter of the light is 137 of 255.
    assert_eq!(row(&frame.rgba), [0, 137, 137, 137, 137, 137, 0]);
    Ok(())
}
