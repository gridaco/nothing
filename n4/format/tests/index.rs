use n4_format::index::{
    composition_header, lines, placement, placements, rewrite_row, set_track_enabled,
    take_track_directives,
};

const SOURCE: &str = include_str!("fixtures/index/source-preserving.timeline");

#[test]
fn composition_index_preserves_reference_timing_and_comments() -> anyhow::Result<()> {
    let mut code = lines(SOURCE).peekable();
    let header = composition_header(code.next().unwrap().code)?;
    assert_eq!(header.fps, (30_000, 1001));
    assert_eq!(header.size, [960, 540]);

    let switches = take_track_directives(&mut code)?;
    assert_eq!(switches.len(), 1);
    assert_eq!((switches[0].1, switches[0].2), ("A1", false));
    let (rows, length) = placements(code)?;
    assert_eq!(length, 48);
    assert_eq!(rows[0].cuts[0].name, "wide");
    let row = &rows[1].row;
    assert_eq!((row.start, row.end, row.inpoint), (4, 40, 12));
    assert_eq!(row.name, "assets/score #2.wav");
    assert!(row.media);
    assert_eq!(
        rewrite_row(SOURCE.lines().last().unwrap(), [6, 40], Some("A2"), 14)?,
        "[6,40) A2 \"assets/score #2.wav\" in 14 # later cue"
    );
    assert_eq!(
        set_track_enabled(SOURCE.as_bytes(), "A1", true)?,
        SOURCE
            .replacen("track A1 off", "track A1 on", 1)
            .into_bytes()
    );
    Ok(())
}

#[test]
fn composition_index_rejects_a_wrong_file_kind_or_empty_interval() {
    assert!(placement(2, "[0,0) V1 opening").is_err());
    assert!(placement(2, "[0,48) V1 opening.xml").is_err());
    assert!(placements(lines("[0,48) V1 opening\n[40,50) V1 close")).is_err());
}
