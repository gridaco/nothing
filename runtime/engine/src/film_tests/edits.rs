//! What a film shows after its files have changed.
use super::{Film, number};
use crate::{
    Engine,
    preview::{Filmstrip, Preview},
};
use anyhow::{Context, Result};
use std::fs;

/// A red square of 16 pixels, this far from the left.
fn square(x: u32) -> String {
    format!(
        r##"<scene><shape translate-x="{x}"><rect width="16" height="16" anchor-u="0" anchor-v="0"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape></scene>"##
    )
}

#[test]
fn a_movie_that_was_read_shows_under_an_edit_without_its_file() -> Result<()> {
    let film = Film::numbered("[0,60) V2 square.nothing\n")?;
    film.write("square.nothing", &square(1))?;
    let original = film.load()?;
    film.write("square.nothing", &square(32))?;
    let edited = film.load()?;
    let mut engine = Engine::new(original.clone())?;
    let first = engine.render(0)?.rgba;

    // Windows keeps a file that somebody reads.
    let is_gone = fs::remove_file(film.path("numbered.mkv")).is_ok();
    assert!(is_gone || cfg!(windows));
    engine.replace_project(edited.clone())?;
    let moved = engine.render(0)?;
    assert!(moved.trace.reused_decode);
    assert_ne!(moved.rgba, first);
    // Whoever opens the film now misses the movie.
    assert_eq!(Engine::new(edited).is_err(), is_gone);
    engine.replace_project(original)?;
    assert_eq!(engine.render(0)?.rgba, first);
    Ok(())
}

#[test]
fn an_edit_that_a_movie_cannot_follow_changes_nothing() -> Result<()> {
    let film = Film::numbered("")?;
    let mut engine = Engine::new(film.load()?)?;
    let first = engine.render(0)?;
    let mut follow = |row: &str| {
        let index = format!("composition fps 30/1 size 641x360\n[0,60) V1 {row}\n");
        film.write("composition.timeline", &index)?;
        engine.replace_project(film.load()?)?;
        engine.render(0)
    };
    film.write("half.mkv", "a file that is still being written")?;
    for (row, said) in [
        ("numbered.mkv in 9999", "trim exceeds available"),
        ("half.mkv", "ffprobe failed on"),
    ] {
        let error = format!("{:#}", follow(row).err().context(said)?);
        assert!(error.contains(said), "{error}");
    }

    film.copy("video/numbered.generated.mkv", "take.mkv")?;
    let same = follow("take.mkv in 10")?;
    assert_eq!(same.trace.request.source, Some(film.path("take.mkv")));
    assert_eq!(same.rgba, first.rgba);
    // Nothing of what it refused counts.
    assert_eq!(same.trace.revision, first.trace.revision + 1);
    Ok(())
}

#[test]
fn scenes_in_another_order_show_the_same_pictures() -> Result<()> {
    let head = "composition fps 30/1 size 24x16";
    let film = Film::new(&format!(
        "{head}\n[0,2) V1 opening.nothing\n[2,5) V1 rise.nothing\n"
    ))?;
    film.write("opening.nothing", r##"<scene background="#FF0000FF"/>"##)?;
    film.write(
        "rise.nothing",
        r##"<scene background="#0000FFFF" frame-rate="30"><shape translate-y="12">
<animate attributeName="translate-y" fill="freeze"><key frame="0" value="12" ease="linear"/><key frame="2" value="4"/></animate>
<path d="M0 0H24"/><stroke stroke-width="4"><paint><solid color="#FFFF00FF"/></paint></stroke></shape></scene>"##,
    )?;
    let mut engine = Engine::new(film.load()?)?;
    let opening = engine.render(0)?.rgba;
    let rise = (2..5)
        .map(|frame| Ok(engine.render(frame)?.rgba))
        .collect::<Result<Vec<_>>>()?;
    let pixel = |picture: &[u8], y: usize| picture[(y * 24 + 12) * 4..][..4].to_vec();
    assert_eq!(pixel(&opening, 8), [255, 0, 0, 255]);
    for (picture, y) in rise.iter().zip([12, 8, 4]) {
        assert_eq!(pixel(picture, y), [255, 255, 0, 255]);
        assert_eq!(pixel(picture, 0), [0, 0, 255, 255]);
    }

    film.write(
        "composition.timeline",
        &format!("{head}\n[0,3) V1 rise.nothing\n[3,5) V1 opening.nothing\n"),
    )?;
    engine.replace_project(film.load()?)?;
    for (frame, picture) in rise.iter().enumerate() {
        assert_eq!(&engine.render(frame as u32)?.rgba, picture);
    }
    assert_eq!(engine.render(3)?.rgba, opening);
    Ok(())
}

#[test]
fn a_movie_runs_on_its_own_clock_in_a_shot_and_in_a_scene() -> Result<()> {
    let film = Film::numbered("[10,30) V2 inset.nothing\n")?;
    // The same movie once more, a quarter as large and from another frame on.
    let inset = |from: u32| {
        format!(
            r#"<scene frame-rate="30"><sequence href="numbered.mkv" begin="0f" dur="20f" source-start="{from}/30s" translate-x="16" translate-y="12" scale-x="0.25" scale-y="0.25"/></scene>"#
        )
    };
    let numbers = |picture: &[u8]| {
        (
            number(picture, 641, [16, 344], 16),
            number(picture, 641, [20, 98], 4),
        )
    };
    film.write("inset.nothing", &inset(41))?;
    let mut engine = Engine::new(film.load()?)?;
    let first = engine.render(15)?;
    assert_eq!(first.trace.request.source_frame, Some(25));
    assert_eq!(numbers(&first.rgba), (25, 46));
    let after = engine.render(45)?;
    assert_eq!(after.trace.request.source_frame, Some(18));
    assert_eq!(number(&after.rgba, 641, [16, 344], 16), 18);

    film.write("inset.nothing", &inset(53))?;
    engine.replace_project(film.load()?)?;
    assert_eq!(numbers(&engine.render(15)?.rgba), (25, 58));
    assert_eq!(engine.render(45)?.rgba, after.rgba);
    Ok(())
}

#[test]
fn only_the_last_of_many_requests_is_painted() -> Result<()> {
    let film = Film::numbered("")?;
    let preview = Preview::open(film.load()?)?;
    let tickets = [15, 40, 0, 59, 30].map(|frame| preview.request(frame));
    for ticket in &tickets[..4] {
        assert!(preview.wait(*ticket).is_err());
    }
    let request = preview.wait(tickets[4])?.trace.request;
    assert_eq!(request.timeline_frame, 30);
    assert_eq!(request.source_frame, Some(3));
    Ok(())
}

#[test]
fn a_small_picture_shows_its_shots_part_of_the_movie() -> Result<()> {
    let film = Film::numbered("")?;
    let strip = Filmstrip::open(film.load()?, 160)?;
    let stale = strip.request(10);
    let current = strip.request(30);
    assert!(strip.wait(stale).is_err());
    let picture = strip.wait(current)?;
    assert_eq!(picture.size, [160, 90]);
    assert_eq!(picture.source_frame, 3);
    assert_eq!(number(&picture.rgba, 160, [4, 86], 4), 3);
    Ok(())
}
