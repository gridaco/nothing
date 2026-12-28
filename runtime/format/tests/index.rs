use nothing_format::index::{
    composition_header, is_ncf, lines, placement, placements, read_header, rename_timeline,
    rewrite_row, set_track_enabled, take_track_directives, write_header,
};

const SOURCE: &str = include_str!("fixtures/index/source-preserving.timeline");

#[test]
fn composition_name_round_trips_in_the_settings_line() -> anyhow::Result<()> {
    let settings = "composition\tfps 24/1\tsize 960x540";
    let body = "  # settings\r\n\r\n[0,1) V1 plate.nothing\r\n";
    for prefix in ["#timeline 0.9\r\n# film\r\n", "# unsigned film\r\n"] {
        let source = format!("{prefix}{settings}{body}");
        let renamed = rename_timeline(source.as_bytes(), "Reprise \"B\" #2")?;
        let expected = format!(r#"{prefix}{settings} name "Reprise \"B\" #2"{body}"#);
        assert_eq!(renamed, expected.as_bytes());

        let (line, header, _) = read_header(&expected)?;
        assert!(line.code.ends_with(r#"name "Reprise \"B\" #2""#));
        assert_eq!(header.name.as_deref(), Some("Reprise \"B\" #2"));

        let edited = rename_timeline(&renamed, "Last shot")?;
        assert_eq!(
            edited,
            format!(r#"{prefix}{settings} name "Last shot"{body}"#).as_bytes()
        );
    }
    Ok(())
}

#[test]
fn renaming_to_the_same_name_preserves_its_authored_escapes() -> anyhow::Result<()> {
    let source = br#"composition fps 24/1 size 960x540 name "Opening\u0020titles"  # name"#;
    assert_eq!(rename_timeline(source, "Opening titles")?, source);
    Ok(())
}

#[test]
fn composition_names_require_one_nonblank_json_string_without_controls() {
    for name in [
        r#" "" "#,
        r#" "  " "#,
        r#" "A\nB" "#,
        r#" "A\u007fB" "#,
        " unquoted",
        " null",
        r#" "first" name "second" "#,
        r#" "unfinished "#,
    ] {
        let source = format!("#timeline 0.9\ncomposition fps 24/1 size 960x540 name{name}\n");
        assert!(read_header(&source).is_err(), "{source}");
    }
    for name in ["", "\u{00a0}", "A\nB", "A\u{007f}B"] {
        assert!(
            rename_timeline(SOURCE.as_bytes(), name).is_err(),
            "{name:?}"
        );
    }
}

#[test]
fn new_indexes_declare_the_current_version_and_edits_preserve_it() -> anyhow::Result<()> {
    let settings = write_header((30_000, 1001), [960, 540]);
    assert_eq!(
        settings,
        "#timeline 0.9\ncomposition fps 30000/1001 size 960x540"
    );
    let versioned = format!("#timeline 0.9\n{SOURCE}");
    for source in [versioned.clone(), versioned.replace('\n', "\r\n")] {
        let (line, header, _) = read_header(&source)?;
        assert_eq!(line.number, 3);
        assert_eq!(header.fps, (30_000, 1001));
        assert_eq!(header.size, [960, 540]);
        assert_eq!(
            set_track_enabled(source.as_bytes(), "A1", true)?,
            source.replace("track A1 off", "track A1 on").as_bytes()
        );
    }
    Ok(())
}

#[test]
fn unsupported_format_versions_are_rejected() {
    for version in ["2.0", "0.1", "1.0"] {
        let source = format!("#timeline {version}\ninvalid settings\n");
        let error = read_header(&source).err().expect("unknown format version");
        assert_eq!(
            error.to_string(),
            format!("line 1: unknown timeline format version {version:?}")
        );
    }
    for signature in [
        "#timeline",
        "#timeline 0.9 # comment",
        " #timeline 0.9",
        "#timeline 0",
    ] {
        let source = format!("{signature}\ncomposition fps 24/1 size 960x540\n");
        let error = read_header(&source).err().expect("malformed signature");
        assert_eq!(error.to_string(), "line 1: expected '#timeline 0.9'");
    }
}

#[test]
fn interim_inline_header_remains_readable_in_an_unsigned_file() -> anyhow::Result<()> {
    let source = SOURCE.replace("composition fps", "composition version 1 fps");
    let (_, header, _) = read_header(&source)?;
    assert_eq!(header.fps, (30_000, 1001));
    assert_eq!(header.size, [960, 540]);
    assert_eq!(
        set_track_enabled(source.as_bytes(), "A1", true)?,
        source.replace("track A1 off", "track A1 on").as_bytes()
    );
    assert!(read_header(&format!("#timeline 0.9\n{source}")).is_err());
    Ok(())
}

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
    assert_eq!(rows[0].row.name, "opening.nothing");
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
    for extension in ["xml", "json", "timeline"] {
        assert!(placement(2, &format!("[0,48) V1 opening.{extension}")).is_err());
    }
    assert!(placements(lines("[0,8) V2 chapter")).is_err());
    assert!(placements(lines("[0,8) A1 sound")).is_err());
    assert!(placements(lines("[0,48) V1 opening\n[40,50) V1 close")).is_err());
}

#[test]
fn a_file_is_named_from_the_index() {
    for near in ["take.mp4", "../shared/card.nothing", "art/hand 1.png"] {
        assert!(placement(1, &format!("[0,8) V2 \"{near}\"")).is_ok());
    }
    let mut elsewhere = vec!["/films/take.mp4", "/card.nothing"];
    // Here these are names that a file can have.
    if cfg!(windows) {
        elsewhere.extend([
            r"C:\films\take.mp4",
            "C:/films/take.mp4",
            "C:card.nothing",
            r"\films\take.mp4",
            r"\\server\films\take.mp4",
        ]);
    }
    for far in elsewhere {
        let row = format!("[0,8) V2 \"{far}\"");
        let error = placement(1, &row).err().map(|error| error.to_string());
        let error = error.unwrap_or_default();
        assert!(error.contains("relative to this index"), "{far}: {error}");
    }
}

#[test]
fn nothing_sources_are_editable_picture_targets_with_independent_rows() -> anyhow::Result<()> {
    let source = concat!(
        "[0,8) V1 \"art/Lower #1.nothing\" in 3 # first use\n",
        "[8,16) V2 \"art/Lower #1.nothing\" in 5 # second use\n",
    );
    let (rows, length) = placements(lines(source))?;
    assert_eq!(length, 16);
    for placement in &rows {
        assert_eq!(placement.row.name, "art/Lower #1.nothing");
        assert!(is_ncf(placement.row.name));
        assert!(!placement.row.media);
    }
    assert_eq!([rows[0].row.inpoint, rows[1].row.inpoint], [3, 5]);
    assert_eq!(
        rewrite_row(source.lines().next().unwrap(), [1, 8], None, 4)?,
        "[1,8) V1 \"art/Lower #1.nothing\" in 4 # first use"
    );
    for target in ["scene.xml", "dir/index.JSON", "dir/child.TIMELINE"] {
        assert!(placements(lines(&format!("[0,8) V1 {target}"))).is_err());
    }
    assert!(placements(lines("[0,8) A1 card.nothing")).is_err());
    assert!(placements(lines("[0,8) V1 card.nothing\n  [0,8) CAM wide")).is_err());
    Ok(())
}
