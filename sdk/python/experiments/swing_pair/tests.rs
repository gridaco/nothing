use super::*;

const STEP: &str = include_str!("../../../../ncf/conformance/springs/01-step.nothing");

#[test]
fn the_same_instant_and_support_position_can_have_two_histories() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../..")
        .join("ncf/conformance/performances");
    let pair = NcfDocument::open(&root.join("02-pair.nothing"))?;
    let child = NcfDocument::open(&root.join("placed/step.nothing"))?;
    let page = pair.xml();
    let source = child.xml();
    let base = source
        .descendants()
        .find(|n| n.attribute("id") == Some("base"))
        .unwrap();
    let bob = source
        .descendants()
        .find(|n| n.attribute("id") == Some("bob"))
        .unwrap();
    let prepare = |saved: Option<&str>| -> Result<Sample> {
        let inputs = Sample::placement_inputs(&source, saved, &[]).map_err(anyhow::Error::msg)?;
        Sample::prepare(&source, &inputs, false, |_| Ok(()), Err).map_err(anyhow::Error::msg)
    };
    let placements: Vec<_> = page
        .descendants()
        .filter(|n| n.has_tag_name("sequence"))
        .map(|n| prepare(Sample::saved_inputs(n)))
        .collect::<Result<_>>()?;
    let [left, right] = placements.as_slice() else {
        anyhow::bail!("expected two placements")
    };
    let read = |sample: &Sample, frame| -> Result<(f64, f64)> {
        let at = sample.at(Some(frame_time(frame, 24, 1)));
        let x = at
            .scalar(base, "translate-x", Some(0.0))
            .map_err(anyhow::Error::msg)?;
        let turn = at
            .scalar(bob, "rotate", Some(0.0))
            .map_err(anyhow::Error::msg)?;
        Ok((x, turn))
    };

    // At frame 7 only the right bob just got the impulse. Its first integration
    // step yields 24 / 48 radians. The unrelated blink must not move the bob.
    for frame in [7_u32, 8, 1, 6, 7, 0, 24, 47, 7] {
        let a = read(left, frame)?;
        let b = read(right, frame)?;
        assert_eq!(a, read(&prepare(None)?, frame)?);
        assert_eq!(b, read(&prepare(None)?, frame.saturating_sub(6))?);
        if frame == 7 {
            assert_eq!((a.0, b.0), (24.0, 24.0));
            assert!((a.1 + 15.331871).abs() < 1e-6);
            assert!((b.1 - 0.5_f64.to_degrees()).abs() < 1e-6);
        }
    }
    Ok(())
}

#[test]
fn a_late_answer_stays_with_its_capture() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path();
    let source = path.join(SOURCE);
    let timeline = path.join(index::INDEX);
    let index = format!(
        "{}\n[0,25) V1 swing.nothing in 24\n[0,25) V2 swing.nothing in 4\n",
        index::write_header((24, 1), [200, 100])
    );
    fs::write(&timeline, &index)?;
    fs::write(&source, STEP)?;
    let old = Capture::open(path, "shared")?;
    let first = old.read(&[0], false)?;
    let cold = Capture::open(path, "fresh")?.read(&[24, 0], false)?;

    fs::write(&source, "<scene")?;
    assert!(Capture::open(path, "shared").is_err());
    assert!(old.read(&[0, 25, 0], false).is_err());
    assert_eq!(old.read(&[0], false)?, first);
    // Replace the drawing while the old reader still has unvisited steps.
    fs::write(
        &source,
        STEP.replace("frame=\"0\" value=\"0\"", "frame=\"0\" value=\"24\""),
    )?;
    let rest = Capture::open(path, "shared")?;
    let still = rest.read(&[24, 0], false)?;
    assert_ne!(still["revision"], cold["revision"]);
    assert!(
        still["readings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["after_spring"] == 0.0)
    );
    assert_eq!(old.read(&[24, 0], false)?, cold);

    fs::write(&source, STEP)?;
    fs::write(
        &timeline,
        index.replace("V1 swing.nothing in 24", "V1 swing.nothing in 4"),
    )?;
    let same = Capture::open(path, "shared")?.read(&[0], false)?;
    assert_ne!(same["revision"], first["revision"]);
    for row in same["readings"].as_array().unwrap() {
        assert_eq!(row["after_spring"], first["readings"][1]["after_spring"]);
    }
    assert_ne!(
        same["readings"][0]["occurrence"],
        same["readings"][1]["occurrence"]
    );
    assert_eq!(rest.read(&[24, 0], false)?, still);
    assert_eq!(old.read(&[0], false)?, first);
    Ok(())
}
