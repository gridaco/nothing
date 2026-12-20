use anyhow::Result;
use nothing_engine::{
    AuthoringDocument, OutputDamage, RevisionChange, TimelineChange, project_watch::ProjectInputs,
};
use std::{fs, path::Path};

const HEADER: &str = "composition fps 30000/1001 size 64x36\n";
const MASTER: &str = concat!(
    "marker fractional at 1/48000s\n",
    "marker later at 96f\n",
    "[10,18) V1 cut in 6\n",
    "  marker on-this-cut at 6f \"One take\"\n",
    "  marker beyond-trim at 14f\n",
    "[20,32) V1 cut in 2\n",
);

fn fixture() -> Result<tempfile::TempDir> {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    fs::create_dir_all(root.join("cut/scene"))?;
    fs::write(
        root.join("black.nothing"),
        r##"<scene background="#000000FF"/>"##,
    )?;
    for (path, rows) in [
        ("composition.timeline", MASTER),
        (
            "cut/composition.timeline",
            concat!(
                "marker opening range [3f,9f)\n",
                "marker hit at 6f\n",
                "marker end-of-use at 14f\n",
                "[0,4) V1 ../black.nothing\n",
                "[4,14) V1 scene in 3\n",
                "[14,18) V1 ../black.nothing\n",
                "  marker on-hidden-row at 1f\n",
            ),
        ),
        (
            "cut/scene/composition.timeline",
            "marker reaction range [4f,6f)\n[0,13) V1 ../../black.nothing\n",
        ),
    ] {
        fs::write(root.join(path), format!("{HEADER}{rows}"))?;
    }
    Ok(folder)
}

#[test]
fn nested_cues_use_each_occurrences_window_and_keep_their_owner() -> Result<()> {
    let folder = fixture()?;
    let inspection = AuthoringDocument::load(folder.path(), None)?.inspection()?;
    assert_eq!(inspection.duration, 32, "markers do not extend the film");
    let cues = &inspection.marker_occurrences;
    let marks = |id| cues.iter().filter(move |cue| cue.id == id);
    let fractional = marks("fractional").next().unwrap();
    assert_eq!(fractional.exact_start, "5/8008");
    assert!(fractional.end.is_none());
    assert!(fractional.clip.is_none());
    assert_eq!(marks("later").next().unwrap().start, 96.);

    let first = "V1:cut@10";
    let second = "V1:cut@20";
    assert_eq!(
        marks("hit")
            .map(|cue| (cue.occurrence.as_str(), cue.start))
            .collect::<Vec<_>>(),
        [(first, 10.), (second, 24.)]
    );
    assert!(marks("opening").all(|cue| cue.projected
        && cue.file == Path::new("cut/composition.timeline")
        && cue.clip.as_deref() == Some(cue.scope.as_str())));
    assert_eq!(
        marks("opening")
            .map(|cue| (cue.start, cue.end))
            .collect::<Vec<_>>(),
        [(10., Some(13.)), (21., Some(27.))]
    );
    assert_eq!(
        marks("reaction")
            .map(|cue| (cue.clip.as_deref().unwrap(), cue.start, cue.end))
            .collect::<Vec<_>>(),
        [(first, 10., Some(11.)), (second, 23., Some(25.))]
    );
    assert_eq!(marks("end-of-use").count(), 0, "out point is exclusive");
    assert_eq!(
        marks("on-this-cut")
            .map(|cue| (cue.occurrence.as_str(), cue.start))
            .collect::<Vec<_>>(),
        [(first, 10.)]
    );
    let hidden = marks("beyond-trim").next().unwrap();
    assert_eq!(hidden.start, 18.);
    assert!(!hidden.visible, "a cue past the trim remains inspectable");

    let nested = inspection.markers(first);
    let opening = nested.iter().find(|cue| cue.id == "opening").unwrap();
    assert_eq!((opening.start, opening.end), (7., Some(13.)));
    assert!(!opening.projected);
    assert!(opening.clip.is_none());
    assert!(nested.iter().any(|cue| cue.id == "end-of-use"));
    assert!(inspection.has_marker(Path::new("cut/composition.timeline"), "on-hidden-row"));
    assert!(!inspection.has_marker(Path::new("composition.timeline"), "on-hidden-row"));
    Ok(())
}

#[test]
fn marker_only_revisions_preserve_rendered_outputs() -> Result<()> {
    let folder = fixture()?;
    let root = folder.path();
    let (old, previous) = ProjectInputs::load(root)?;
    let changed = format!("{HEADER}{}", MASTER.replace("One take", "The first take"));
    let (new, current) = ProjectInputs::load_with_index(root, changed.as_bytes())?;
    let change = RevisionChange::between(0, &old, &previous, &new, &current)?;
    assert_eq!(change.damage.picture, OutputDamage::None);
    assert_eq!(change.damage.audio, OutputDamage::None);
    assert_eq!(
        change.timeline,
        TimelineChange::Known {
            occurrences: vec![],
            thumbnails: vec![]
        }
    );
    assert!(
        new.inspection()?.marker_occurrences.iter().any(|cue| {
            cue.id == "on-this-cut" && cue.label.as_deref() == Some("The first take")
        })
    );
    Ok(())
}
