use nothing_format::index::{Marker, MarkerSpan, MarkerTime, edit_marker, read_markers};

fn frame(frame: u32) -> MarkerTime {
    MarkerTime::Frames { frame }
}

#[test]
fn marker_lines_keep_their_owner_and_exact_time_addresses() -> anyhow::Result<()> {
    let source = concat!(
        "composition fps 24/1 size 960x540\n",
        "track A1 off\n",
        "marker cue at 48f \"Opening #1\"\n",
        "marker review range [1/48000s,0.5s)\n",
        "[0,24) V1 opening in 6\n",
        "  [0,24) CAM wide\n",
        "  marker breath at 8f\n",
        "marker end at 24f\n",
    );
    let markers = read_markers(source)?;
    assert_eq!(markers.len(), 4);
    assert_eq!(markers[0].marker.label.as_deref(), Some("Opening #1"));
    assert_eq!(markers[1].placement_line, None);
    assert_eq!(markers[2].placement_line, Some(5));
    assert_eq!(markers[2].marker.span, MarkerSpan::Point { at: frame(8) });
    assert_eq!(markers[3].placement_line, None);
    let MarkerSpan::Range { start, end } = markers[1].marker.span else {
        panic!("expected a range");
    };
    assert_eq!(start.frame_ratio((24, 1)), (24, 48_000));
    assert!(end.compare(frame(12), (24, 1)).is_eq());
    Ok(())
}

#[test]
fn writing_markers_preserves_crlf_escaped_labels_and_unrelated_text() -> anyhow::Result<()> {
    let source = concat!(
        "composition fps 24/1 size 960x540\r\n",
        "track A1 off\r\n",
        "[0,24) V1 opening\r\n",
        "  marker take  at 0.5s  \"Opening #1\"  # keep this comment\r\n",
        "[24,48) V1 closing",
    );
    let mut marker = read_markers(source)?.remove(0).marker;
    marker.label = Some("Quoted \"words\" #1\n日本語".into());
    let edited = edit_marker(source.as_bytes(), "take", Some(&marker), None)?;
    let expected = source.replace(r#""Opening #1""#, r#""Quoted \"words\" #1\n日本語""#);
    assert_eq!(edited, expected.as_bytes());
    assert_eq!(read_markers(&expected)?[0].marker, marker);
    assert_eq!(
        edit_marker(&edited, "take", None, None)?,
        source
            .lines()
            .filter(|line| !line.contains("marker take"))
            .collect::<Vec<_>>()
            .join("\r\n")
            .as_bytes()
    );

    let marker = Marker {
        id: "after".into(),
        span: MarkerSpan::Point { at: frame(22) },
        label: None,
    };
    let inserted = edit_marker(source.as_bytes(), "after", Some(&marker), Some(5))?;
    let inserted = std::str::from_utf8(&inserted)?;
    assert!(inserted.ends_with("[24,48) V1 closing\r\n  marker after at 22f"));
    assert_eq!(read_markers(inserted)?[1].placement_line, Some(5));
    Ok(())
}

#[test]
fn marker_validation_rejects_bad_clocks_labels_and_ownership() {
    let header = "composition fps 24/1 size 960x540\n";
    for (bad, why) in [
        ("marker cue range [24f,1s)", "positive length"),
        ("marker cue range [24f,0.5s)", "positive length"),
        ("marker cue at -1f", "nonnegative"),
        ("marker cue at 1/0s", "positive denominator"),
        ("marker cue at 1/9007199254740992s", "integer precision"),
        ("marker cue at 9007199254740992s", "integer precision"),
        ("marker cue at 24f English", "double-quoted"),
        (
            "marker cue at 24f\nmarker cue at 25f",
            "duplicate marker ID",
        ),
        ("  marker cue at 24f", "owning placement"),
        ("[0,24) V1 opening\n    marker cue at 24f", "two spaces"),
        (
            "[0,24) V1 opening\nmarker beat at 24f\n  marker cue at 24f",
            "owning placement",
        ),
    ] {
        let error = read_markers(&format!("{header}{bad}")).unwrap_err();
        assert!(format!("{error:#}").contains(why), "{bad}: {error:#}");
    }
}

#[test]
fn changing_one_range_endpoint_keeps_the_other_endpoint_spelling() -> anyhow::Result<()> {
    let source = concat!(
        "composition fps 24/1 size 960x540\n",
        "marker review  range    [0.25s,24f)\n",
        "[0,24) V1 opening\n",
    );
    let mut marker = read_markers(source)?.remove(0).marker;
    let MarkerSpan::Range { start, .. } = marker.span else {
        panic!("expected the review range");
    };
    marker.span = MarkerSpan::Range {
        start,
        end: frame(48),
    };
    let edited = edit_marker(source.as_bytes(), "review", Some(&marker), None)?;
    assert_eq!(edited, source.replace(",24f)", ",48f)").as_bytes());
    Ok(())
}
