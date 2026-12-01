#![cfg(feature = "host-audio")]
//! Rows that name media, the list of what a film can place, and what each
//! kind of drop writes.

use anyhow::{Context, Result, ensure};
use n4_engine::{
    AuthoringDocument,
    editor::{EditorCommand, EditorSession},
};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const INDEX: &str = concat!(
    "composition fps 24/1 size 320x180\n",
    "# The opening card.\n",
    "[0,24) V1 card\n",
    "  [0,10) CAM wide\n",
    "  [10,24) CAM close\n",
    "[4,20) V2 badge  # stays over the cut\n",
    "[24,48) V1 card\n",
);

const CARD: &str = r##"<sequence background="#102030">
  <camera id="wide"/>
  <camera id="close"/>
  <rect name="Plate" position="40 30" width="80" height="40" fill="#ffba64"/>
</sequence>
"##;

const BADGE: &str = r##"<sequence>
  <rect name="Badge" position="8 8" width="16" height="16" fill="#ffffff"/>
</sequence>
"##;

fn ffmpeg(arguments: &[&str], out: &Path) -> Result<()> {
    let made = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y"])
        .args(arguments)
        .arg(out)
        .output()
        .context("start ffmpeg to make test media")?;
    ensure!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    Ok(())
}

/// The colour a decoded movie must state for the engine to read it.
const TAGGED: [&str; 12] = [
    "-vf",
    "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=range=limited:color_primaries=bt709:color_trc=bt709:colorspace=bt709",
    "-color_range",
    "tv",
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "bt709",
    "-c:v",
    "libx264",
];

/// A film with a card placed twice and a badge over the first, and media
/// beside it that no row uses yet.
fn folder() -> Result<tempfile::TempDir> {
    let folder = tempfile::tempdir()?;
    let at = folder.path();
    fs::write(at.join("composition.timeline"), INDEX)?;
    fs::write(at.join("card.xml"), CARD)?;
    fs::write(at.join("badge.xml"), BADGE)?;
    fs::create_dir(at.join("assets"))?;
    // One second in the shape of the film, with a tone.
    let mut clip = vec![
        "-f",
        "lavfi",
        "-i",
        "testsrc=size=320x180:rate=24:duration=1",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=1",
    ];
    clip.extend(TAGGED);
    clip.extend(["-c:a", "aac", "-shortest"]);
    ffmpeg(&clip, &at.join("assets/clip.mp4"))?;
    // Half a second in another shape, silent.
    let mut tall = vec![
        "-f",
        "lavfi",
        "-i",
        "testsrc=size=90x160:rate=24:duration=0.5",
    ];
    tall.extend(TAGGED);
    ffmpeg(&tall, &at.join("assets/tall.mp4"))?;
    ffmpeg(
        &["-f", "lavfi", "-i", "sine=frequency=220:duration=2"],
        &at.join("assets/tone one.wav"),
    )?;
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:size=40x20",
            "-frames:v",
            "1",
        ],
        &at.join("assets/dot.png"),
    )?;
    Ok(folder)
}

struct Film {
    folder: tempfile::TempDir,
    session: EditorSession,
}

fn film() -> Result<Film> {
    let folder = folder()?;
    let session = EditorSession::open(folder.path())?;
    Ok(Film { folder, session })
}

impl Film {
    fn send(&mut self, mut command: Value) -> Result<Value> {
        command["revision"] = self.session.state().revision.into();
        let command: EditorCommand = serde_json::from_value(command)?;
        Ok(self.session.dispatch(command)?)
    }

    fn place(&mut self, drop: Value) -> Result<Value> {
        let mut command = drop;
        command["op"] = "placeMedia".into();
        self.send(command)
    }

    fn index(&mut self) -> Result<String> {
        self.send(json!({"op": "save"}))?;
        Ok(fs::read_to_string(
            self.folder.path().join("composition.timeline"),
        )?)
    }

    fn read(&self, name: &str) -> Result<String> {
        Ok(fs::read_to_string(self.folder.path().join(name))?)
    }
}

/// The saved film reads the same as a fresh open of what is now on disk.
fn reopens(film: &Film) -> Result<()> {
    let fresh = EditorSession::open(film.folder.path())?;
    assert_eq!(
        serde_json::to_value(fresh.inspection())?,
        serde_json::to_value(film.session.inspection())?
    );
    Ok(())
}

#[test]
fn a_row_names_a_movie_and_a_sound_as_they_are_on_disk() -> Result<()> {
    let folder = folder()?;
    let at = folder.path();
    fs::write(
        at.join("composition.timeline"),
        concat!(
            "composition fps 24/1 size 320x180\n",
            "[0,12) V1 assets/clip.mp4 in 6\n",
            "[0,24) A1 \"assets/tone one.wav\" in 12  # a name with a space is quoted\n",
            "[12,24) V1 card\n",
        ),
    )?;
    let document = AuthoringDocument::load(at, None)?;
    let project = &document.project;
    let shot = &project.shots[0];
    assert_eq!(
        shot.source.as_deref(),
        Some(at.join("assets/clip.mp4").as_path())
    );
    assert_eq!((shot.duration, shot.inpoint, shot.source_in), (12, 6, 0));
    let sound = &project.audio[0];
    assert_eq!(sound.source, at.join("assets/tone one.wav"));
    // Frames are the unit in the file. Twelve frames at 24 are half a second of samples.
    assert_eq!(
        (sound.start_sample, sound.source_in_sample, sound.samples),
        (0, 24_000, 48_000)
    );
    document.validate_assets()?;
    let inspection = serde_json::to_value(document.inspection()?)?;
    assert_eq!(inspection["placements"][0]["path"], "V1:clip.mp4@0");
    assert_eq!(inspection["placements"][0]["definition"], "assets/clip.mp4");
    assert_eq!(inspection["placements"][1]["path"], "A1:tone one.wav@0");
    assert_eq!(
        inspection["definitions"]["assets/tone one.wav"]["source"],
        "assets/tone one.wav"
    );

    // It is the film a one-line detail for each used to describe.
    fs::write(at.join("movie.json"), r#"{"source":"assets/clip.mp4"}"#)?;
    fs::write(
        at.join("tone.json"),
        r#"{"source":"assets/tone one.wav","source_in_sample":24000}"#,
    )?;
    fs::write(
        at.join("composition.timeline"),
        concat!(
            "composition fps 24/1 size 320x180\n",
            "[0,12) V1 movie in 6\n",
            "[0,24) A1 tone\n",
            "[12,24) V1 card\n",
        ),
    )?;
    let detailed = AuthoringDocument::load(at, None)?.project;
    assert_eq!(detailed.shots, project.shots);
    assert_eq!(detailed.audio, project.audio);

    for (row, complaint) in [
        ("[0,12) V2 assets/clip.mp4", "media file on V2"),
        ("[12,24) V1 assets/none.mp4", "no media file"),
        ("[12,24) V1 \"assets/clip.mp4", "closing quote"),
        ("[12,24) V1 card.xml", "named without an extension"),
    ] {
        fs::write(
            at.join("composition.timeline"),
            format!("composition fps 24/1 size 320x180\n[0,12) V1 card\n{row}\n"),
        )?;
        let error = AuthoringDocument::load(at, None)
            .err()
            .context("accepted")?;
        assert!(format!("{error:#}").contains(complaint), "{error:#}");
    }
    Ok(())
}

#[test]
fn the_list_shows_what_a_film_can_place() -> Result<()> {
    let mut film = film()?;
    let at = film.folder.path().to_owned();
    fs::create_dir(at.join("reprise"))?;
    fs::write(
        at.join("reprise/composition.timeline"),
        "composition fps 24/1 size 320x180\n[0,36) V1 ../card\n",
    )?;
    // Another film in a folder beside it is not something this one can place.
    fs::create_dir(at.join("other"))?;
    fs::write(
        at.join("other/composition.timeline"),
        "composition fps 30/1 size 320x180\n[0,36) V1 ../card\n",
    )?;
    let listed = film.send(json!({"op": "listMedia"}))?;
    let items = listed["items"].as_array().context("items")?;
    let brief: Vec<_> = items
        .iter()
        .map(|item| {
            (
                item["source"].as_str().unwrap_or_default(),
                item["kind"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        brief,
        [
            ("assets/clip.mp4", "movie"),
            ("assets/dot.png", "image"),
            ("assets/tall.mp4", "movie"),
            ("assets/tone one.wav", "sound"),
            ("badge", "artwork"),
            ("card", "artwork"),
            ("reprise", "composition"),
        ]
    );
    let find = |source: &str| items.iter().find(|item| item["source"] == source).unwrap();
    assert_eq!(
        find("assets/clip.mp4"),
        &json!({"source": "assets/clip.mp4", "name": "clip.mp4", "kind": "movie",
            "frames": 24, "size": [320, 180], "sound": true})
    );
    assert_eq!(find("assets/tall.mp4")["sound"], false);
    assert_eq!(find("assets/tall.mp4")["size"], json!([90, 160]));
    assert_eq!(find("assets/dot.png")["size"], json!([40, 20]));
    assert_eq!(find("assets/tone one.wav")["frames"], 48);
    assert_eq!(find("reprise")["frames"], 36);
    Ok(())
}

#[test]
fn an_insert_goes_in_at_the_nearest_cut_and_moves_the_film_after_it() -> Result<()> {
    let mut film = film()?;
    // Let go inside the first card, nearer its end. The movie brings its sound.
    let landing = film.send(json!({
        "op": "landMedia", "source": "assets/clip.mp4", "track": "V1", "frame": 17
    }))?;
    assert_eq!(
        landing["rows"],
        json!([
            {"occurrence": "V1:clip.mp4@24", "track": "V1", "start": 24, "end": 48},
            {"occurrence": "A1:clip.mp4@24", "track": "A1", "start": 24, "end": 48},
        ])
    );
    assert_eq!(film.session.state().can_undo, false);

    let placed = film.place(json!({"source": "assets/clip.mp4", "track": "V1", "frame": 17}))?;
    assert_eq!(placed["placed"]["rows"], landing["rows"]);
    assert_eq!(
        placed["state"]["selection"],
        json!({"kind": "placement", "occurrence": "V1:clip.mp4@24"})
    );
    assert_eq!(
        film.index()?,
        concat!(
            "composition fps 24/1 size 320x180\n",
            "# The opening card.\n",
            "[0,24) V1 card\n",
            "  [0,10) CAM wide\n",
            "  [10,24) CAM close\n",
            "[4,20) V2 badge  # stays over the cut\n",
            "[24,48) V1 assets/clip.mp4\n",
            "[24,48) A1 assets/clip.mp4\n",
            "[48,72) V1 card\n",
        )
    );
    reopens(&film)?;

    // One undo takes the drop back, and the rows that moved with it.
    film.send(json!({"op": "undo"}))?;
    assert_eq!(film.index()?, INDEX);
    film.send(json!({"op": "redo"}))?;
    assert!(film.index()?.contains("[48,72) V1 card\n"));

    // In a gap or after the last shot it lands on the frame itself.
    film.place(json!({"source": "card", "track": "V1", "frame": 80, "length": 8}))?;
    assert!(
        film.index()?
            .ends_with("[48,72) V1 card\n[80,88) V1 card\n")
    );
    Ok(())
}

#[test]
fn an_overwrite_cuts_the_shots_under_it_and_moves_nothing_else() -> Result<()> {
    let mut film = film()?;
    // Inside the first card: it is split around the new shot, cuts and all.
    film.place(json!({
        "source": "assets/clip.mp4", "track": "V1", "frame": 6, "edit": "overwrite", "length": 8
    }))?;
    assert_eq!(
        film.index()?,
        concat!(
            "composition fps 24/1 size 320x180\n",
            "# The opening card.\n",
            "[0,6) V1 card\n",
            "  [0,6) CAM wide\n",
            "[4,20) V2 badge  # stays over the cut\n",
            "[6,14) V1 assets/clip.mp4\n",
            "[6,14) A1 assets/clip.mp4\n",
            "[14,24) V1 card in 14\n",
            "  [0,10) CAM close\n",
            "[24,48) V1 card\n",
        )
    );
    reopens(&film)?;

    // Across a cut: one shot loses its tail, one is covered whole, one loses its head.
    film.place(json!({
        "source": "card", "track": "V1", "frame": 10, "edit": "overwrite", "length": 20
    }))?;
    assert_eq!(
        film.index()?,
        concat!(
            "composition fps 24/1 size 320x180\n",
            "# The opening card.\n",
            "[0,6) V1 card\n",
            "  [0,6) CAM wide\n",
            "[4,20) V2 badge  # stays over the cut\n",
            "[6,10) V1 assets/clip.mp4\n",
            "[6,14) A1 assets/clip.mp4\n",
            "[10,30) V1 card\n",
            "[30,48) V1 card in 6\n",
        )
    );
    reopens(&film)?;
    Ok(())
}

#[test]
fn what_goes_above_or_below_lands_on_a_free_track() -> Result<()> {
    let mut film = film()?;
    // The badge holds V2 over these frames, so a second overlay lands on V3.
    film.place(json!({"source": "badge", "track": "V2", "frame": 10, "length": 6}))?;
    // A sound goes to a sound track wherever it was let go.
    let placed = film.place(json!({"source": "assets/tone one.wav", "track": "V2", "frame": 0}))?;
    assert_eq!(placed["placed"]["rows"][0]["track"], "A1");
    // An image is no row yet. It becomes the one layer of artwork of its own.
    let placed =
        film.place(json!({"source": "assets/dot.png", "track": "V2", "frame": 30, "length": 12}))?;
    assert_eq!(placed["placed"]["creates"], "dot");
    assert_eq!(
        film.index()?,
        concat!(
            "composition fps 24/1 size 320x180\n",
            "# The opening card.\n",
            "[0,24) V1 card\n",
            "  [0,10) CAM wide\n",
            "  [10,24) CAM close\n",
            "[0,48) A1 \"assets/tone one.wav\"\n",
            "[4,20) V2 badge  # stays over the cut\n",
            "[10,16) V3 badge\n",
            "[24,48) V1 card\n",
            "[30,42) V2 dot\n",
        )
    );
    // In the middle of the frame, at its own size.
    assert_eq!(
        film.read("dot.xml")?,
        concat!(
            "<sequence>\n",
            "  <image name=\"dot\" source=\"assets/dot.png\" position=\"140 80\"/>\n",
            "</sequence>\n",
        )
    );
    reopens(&film)?;
    // A composition and a shot go to V1, and a movie over a sound track gives its sound.
    let landing = film.send(json!({
        "op": "landMedia", "source": "assets/clip.mp4", "track": "A2", "frame": 0
    }))?;
    assert_eq!(
        landing["rows"],
        json!([{"occurrence": "A2:clip.mp4@0", "track": "A2", "start": 0, "end": 24}])
    );
    let landing =
        film.send(json!({"op": "landMedia", "source": "card", "track": "V3", "frame": 48}))?;
    assert_eq!(landing["rows"][0]["track"], "V1");
    Ok(())
}

#[test]
fn a_picture_let_go_over_the_preview_becomes_a_layer_at_that_point() -> Result<()> {
    let mut film = film()?;
    film.send(json!({"op": "seek", "frame": 30}))?;
    // A movie of another shape than the film, with the pointer at (100, 90).
    let placed =
        film.place(json!({"source": "assets/tall.mp4", "frame": 30, "point": [100, 90]}))?;
    assert_eq!(placed["placed"]["creates"], "tall");
    assert_eq!(
        placed["state"]["selection"],
        json!({"kind": "layer", "occurrence": "V2:tall@30", "layers": [0]})
    );
    // The drop is written as it is made: its row, and the artwork it created.
    assert_ne!(film.read("composition.timeline")?, INDEX);
    assert!(film.folder.path().join("tall.xml").exists());
    // It is in the picture, over the card.
    let seen =
        film.send(json!({"op": "render", "frame": 30, "points": [[100, 90], [300, 170]]}))?;
    assert_ne!(seen["pixels"][0], json!([0x10, 0x20, 0x30, 0xff]));
    assert_eq!(seen["pixels"][1], json!([0x10, 0x20, 0x30, 0xff]));
    // It can be held at once: the pointer over its middle would move it.
    let handle = film.send(json!({"op": "handleAt", "frame": 30, "point": [100, 90]}))?;
    assert_eq!(handle["handle"]["kind"], "move");
    film.send(json!({
        "op": "transformLayer", "frame": 30,
        "layer": {"occurrence": "V2:tall@30", "layers": [0]},
        "matrix": [[1, 0, 10], [0, 1, 0]],
    }))?;
    assert!(
        film.index()?
            .ends_with("[24,48) V1 card\n[30,42) V2 tall\n")
    );
    assert_eq!(
        film.read("tall.xml")?,
        concat!(
            "<sequence>\n",
            "  <video name=\"tall\" source=\"assets/tall.mp4\" start=\"0\" source-in=\"0\"",
            " duration=\"12\" size=\"90 160\" position=\"65 10\"/>\n",
            "</sequence>\n",
        )
    );
    reopens(&film)?;

    // A second one gets a name of its own, and undone it leaves no row for the first.
    let placed =
        film.place(json!({"source": "assets/tall.mp4", "frame": 30, "point": [200, 90]}))?;
    assert_eq!(placed["placed"]["creates"], "tall-2");
    assert_eq!(placed["placed"]["rows"][0]["track"], "V3");
    for _ in 0..3 {
        film.send(json!({"op": "undo"}))?;
    }
    assert_eq!(film.index()?, INDEX);
    assert_eq!(film.session.state().dirty, false);

    // On V1 a movie of another shape gets a ground to lie on. The artwork the
    // undone drop wrote is still in the folder, so this one takes the next name.
    let grounded = film.place(json!({"source": "assets/tall.mp4", "track": "V1", "frame": 48}))?;
    assert_eq!(grounded["placed"]["creates"], "tall-3");
    assert!(
        film.read("tall-3.xml")?
            .starts_with("<sequence background=\"#000000\">\n  <video ")
    );
    reopens(&film)?;
    Ok(())
}

#[test]
fn a_file_from_outside_is_copied_beside_the_film_once() -> Result<()> {
    let mut film = film()?;
    let outside = tempfile::tempdir()?;
    let from = outside.path().join("ping #2.wav");
    ffmpeg(
        &["-f", "lavfi", "-i", "sine=frequency=880:duration=0.5"],
        &from,
    )?;
    let imported = film.send(json!({"op": "importMedia", "files": [from]}))?;
    assert_eq!(imported["sources"], json!(["assets/ping #2.wav"]));
    assert_eq!(
        fs::read(film.folder.path().join("assets/ping #2.wav"))?,
        fs::read(&from)?
    );
    // Again it is the same file. Another file of that name gets a name of its own.
    let again = film.send(json!({"op": "importMedia", "files": [from]}))?;
    assert_eq!(again["sources"], imported["sources"]);
    ffmpeg(
        &["-f", "lavfi", "-i", "sine=frequency=660:duration=0.25"],
        &from,
    )?;
    let other = film.send(json!({"op": "importMedia", "files": [from]}))?;
    assert_eq!(other["sources"], json!(["assets/ping #2-2.wav"]));
    // Linked, the row names the file where it is.
    let linked = film.send(json!({"op": "importMedia", "files": [from], "link": true}))?;
    let source = linked["sources"][0].as_str().context("a source")?;
    assert!(source.starts_with("../") && source.ends_with("/ping #2.wav"));
    let refused =
        film.send(json!({"op": "importMedia", "files": [outside.path().join("notes.txt")]}));
    assert!(refused.is_err());

    // What was brought in is placed like anything listed. Its name needs quotes in a row.
    film.place(json!({"source": "assets/ping #2.wav", "track": "A1", "frame": 0}))?;
    assert!(film.index()?.contains("[0,12) A1 \"assets/ping #2.wav\"\n"));
    reopens(&film)?;
    Ok(())
}

#[test]
fn a_drop_inside_a_composition_writes_its_index() -> Result<()> {
    let folder = folder()?;
    let at = folder.path();
    fs::create_dir(at.join("reprise"))?;
    fs::write(
        at.join("reprise/composition.timeline"),
        "composition fps 24/1 size 320x180\n[0,36) V1 ../card\n",
    )?;
    fs::write(
        at.join("composition.timeline"),
        "composition fps 24/1 size 320x180\n[0,24) V1 card\n[24,60) V1 reprise\n",
    )?;
    let session = EditorSession::open(at)?;
    let mut film = Film { folder, session };
    // The frame is on the composition's clock, and the path is written from its folder.
    let placed = film.place(json!({
        "source": "assets/tone one.wav", "scope": "V1:reprise@24", "track": "A1", "frame": 6, "length": 24
    }))?;
    assert_eq!(
        placed["placed"]["rows"][0]["occurrence"],
        "V1:reprise@24/A1:tone one.wav@6"
    );
    film.send(json!({"op": "save"}))?;
    assert_eq!(
        film.read("reprise/composition.timeline")?,
        "composition fps 24/1 size 320x180\n[0,36) V1 ../card\n[6,30) A1 \"../assets/tone one.wav\"\n"
    );
    assert_eq!(
        film.read("composition.timeline")?,
        "composition fps 24/1 size 320x180\n[0,24) V1 card\n[24,60) V1 reprise\n"
    );
    // An image there gets its artwork beside that index.
    let placed = film.place(json!({
        "source": "assets/dot.png", "scope": "V1:reprise@24", "frame": 0, "point": [20, 10], "length": 12
    }))?;
    assert_eq!(placed["placed"]["creates"], "reprise/dot");
    film.send(json!({"op": "save"}))?;
    assert!(
        film.read("reprise/dot.xml")?
            .contains("source=\"../assets/dot.png\"/>")
    );
    reopens(&film)?;
    Ok(())
}

/// Whether the pixel at `[x, y]` of a picture is close to `rgb`.
fn near(picture: &n4_engine::editor::MediaPicture, [x, y]: [u32; 2], rgb: [u8; 3]) -> bool {
    let at = ((y * picture.size[0] + x) * 4) as usize;
    let pixel = &picture.rgba[at..at + 3];
    pixel.iter().zip(rgb).all(|(&a, b)| a.abs_diff(b) <= 24)
}

#[test]
fn every_picture_in_the_list_can_be_seen_without_touching_the_film() -> Result<()> {
    let mut film = film()?;
    let at = film.folder.path().to_owned();
    fs::create_dir(at.join("reprise"))?;
    fs::write(
        at.join("reprise/composition.timeline"),
        "composition fps 24/1 size 320x180\n[0,36) V1 ../card\n",
    )?;
    let before = film.session.state();
    let session = &mut film.session;
    // An image keeps its own shape, at the width asked for or its own.
    let dot = session
        .media_picture("assets/dot.png", 0, 400)?
        .context("dot")?;
    assert_eq!((dot.size, dot.frames), ([40, 20], 1));
    assert!(near(&dot, [20, 10], [255, 0, 0]));
    // A movie of another shape than the film keeps its shape too, and a frame
    // past its end shows its last.
    let tall = session
        .media_picture("assets/tall.mp4", 99, 45)?
        .context("tall")?;
    assert_eq!((tall.size, tall.frame, tall.frames), ([45, 80], 11, 12));
    let clip = session
        .media_picture("assets/clip.mp4", 3, 160)?
        .context("clip")?;
    assert_eq!((clip.size, clip.frames), ([160, 90], 24));
    let later = session
        .media_picture("assets/clip.mp4", 20, 160)?
        .context("clip")?;
    assert_ne!(
        clip.rgba, later.rgba,
        "skimming the movie shows another frame"
    );
    // A shot shows its background and its layers. An overlay shows over grey squares.
    let card = session.media_picture("card", 0, 160)?.context("card")?;
    assert_eq!((card.size, card.frames), ([160, 90], 120));
    assert!(near(&card, [4, 4], [0x10, 0x20, 0x30]));
    assert!(near(&card, [40, 25], [0xff, 0xba, 0x64]));
    let badge = session.media_picture("badge", 0, 320)?.context("badge")?;
    assert!(near(&badge, [16, 16], [255, 255, 255]));
    assert!(
        near(&badge, [2, 40], [0x6a, 0x6a, 0x6a]) && near(&badge, [22, 40], [0x4a, 0x4a, 0x4a])
    );
    let reprise = session
        .media_picture("reprise", 0, 80)?
        .context("reprise")?;
    assert_eq!((reprise.size, reprise.frames), ([80, 45], 36));
    assert!(near(&reprise, [2, 2], [0x10, 0x20, 0x30]));
    // A sound has no picture, and nothing outside the list has one either.
    assert!(
        session
            .media_picture("assets/tone one.wav", 0, 80)?
            .is_none()
    );
    assert!(session.media_picture("missing", 0, 80).is_err());
    assert!(session.media_picture("card", 0, 0).is_err());
    // Looking changes nothing in the film.
    let after = session.state();
    assert_eq!(
        (after.revision, after.dirty, after.can_undo),
        (before.revision, before.dirty, before.can_undo)
    );
    assert_eq!(film.read("composition.timeline")?, INDEX);
    assert!(!at.join("picture.xml").exists() && !at.join("ground.xml").exists());
    // After an edit the picture is made again from the new draft.
    film.send(json!({"op": "placeMedia", "source": "assets/dot.png", "frame": 0, "track": "V2"}))?;
    let card = film
        .session
        .media_picture("card", 0, 160)?
        .context("card")?;
    assert!(near(&card, [4, 4], [0x10, 0x20, 0x30]));
    Ok(())
}
