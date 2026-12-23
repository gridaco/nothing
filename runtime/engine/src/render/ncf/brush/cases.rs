//! Brushed strokes in whole scenes: the shared cases, precision and work limits.
use super::super::testing::*;
use super::*;
use crate::graphics::{Raster, SampleTime};
use crate::project::FrameRate;
use crate::render::ncf::Scene;
use nothing_format::ncf;
use nothing_format::ncf::NcfDocument;
use std::{path::Path, sync::Arc};

// Match the innermost source location, ignoring tags mentioned in the
// explanation or in earlier contexts from the parent drawable.
fn brush_diagnostic_matches(
    path: &Path,
    doc: &roxmltree::Document<'_>,
    error: &str,
    want: &str,
) -> bool {
    let Some((tag, hint)) = want.strip_prefix("diag ").and_then(|s| s.split_once(' ')) else {
        return false;
    };
    doc.descendants()
        .filter(|node| node.is_element())
        .filter_map(|node| {
            let loc = ncf::location(path, node);
            error
                .rfind(&loc)
                .map(|at| (at, loc.len(), node.tag_name().name()))
        })
        .max_by_key(|(at, _, _)| *at)
        .is_some_and(|(at, len, owner)| {
            tag == format!("<{owner}>") && !hint.is_empty() && error[at + len..].contains(hint)
        })
}

#[test]
fn brush_diagnostics_reject_the_wrong_owner_even_when_mentioned() -> Result<()> {
    let path = Path::new("sample.nothing");
    let doc = roxmltree::Document::parse("<stroke><brush/></stroke>")?;
    let stroke = ncf::location(path, doc.root_element());
    let brush = ncf::location(path, doc.root_element().first_element_child().unwrap());
    let message = format!("{stroke}: {brush}: missing artwork on <stroke>");
    assert!(brush_diagnostic_matches(
        path,
        &doc,
        &message,
        "diag <brush> missing artwork"
    ));
    assert!(!brush_diagnostic_matches(
        path,
        &doc,
        &message,
        "diag <stroke> missing artwork"
    ));
    Ok(())
}

/// Run every observation of the brush cases in one folder of the shared
/// corpus and count them. Each is read from whole pixels at one unit per
/// pixel. An observation holds over a disc of radius 1.5, which contains
/// the pixel under its point.
fn brush_cases(folder: &str) -> Result<usize> {
    brush_cases_with(folder, None)
}

fn brush_cases_with(folder: &str, mut gpu: Option<&mut crate::render::gpu::Gpu>) -> Result<usize> {
    fn copy(from: &Path, to: &Path) -> Result<()> {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                copy(&entry.path(), &target)?;
            } else {
                std::fs::copy(entry.path(), target)?;
            }
        }
        Ok(())
    }
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/brush-strokes");
    // An edited scene still sits beside its artwork.
    let scratch = tempfile::tempdir()?;
    copy(&corpus, scratch.path())?;
    let cases = corpus.join(folder);
    let mut names: Vec<String> = std::fs::read_dir(&cases)?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "expect")
                .then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    names.sort();
    ensure!(!names.is_empty(), "no brush cases in {}", cases.display());

    let mut checked = 0;
    for name in names {
        let original = std::fs::read_to_string(cases.join(format!("{name}.nothing")))?;
        let expectations = std::fs::read_to_string(cases.join(format!("{name}.expect")))?;
        // Each edit applies to the scene as written.
        let mut variants = vec![(original.clone(), Vec::new())];
        for line in expectations.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(edit) = line.strip_prefix("edit: ") {
                let (old, new) = edit.split_once(" -> ").context("edit: old -> new")?;
                ensure!(original.matches(old).count() == 1, "{name}: {line}");
                variants.push((original.replacen(old, new, 1), Vec::new()));
                continue;
            }
            let (frame, observation) = line
                .strip_prefix("frame ")
                .and_then(|rest| rest.split_once(": "))
                .with_context(|| format!("{name}: {line}"))?;
            let frame: u32 = frame.parse()?;
            variants.last_mut().unwrap().1.push((frame, observation));
        }

        for (source, observations) in variants {
            let path = scratch.path().join(folder).join(format!("{name}.nothing"));
            std::fs::write(&path, &source)?;
            let xml = roxmltree::Document::parse(&source);
            let size = xml.as_ref().ok().and_then(|xml| {
                let read = |key| {
                    xml.root_element()
                        .unqualified_attribute(key)?
                        .parse::<u32>()
                        .ok()
                };
                Some([read("width")?, read("height")?])
            });
            let scene = NcfDocument::open(&path).and_then(|document| {
                Scene::prepare(
                    Arc::new(document),
                    Arc::default(),
                    &mut |path| NcfDocument::open(path).map(Arc::new),
                    &mut |_| {},
                )
            });
            let mut frames: Vec<u32> = observations.iter().map(|(frame, _)| *frame).collect();
            frames.sort_unstable();
            frames.dedup();
            for frame in frames {
                let wanted: Vec<&str> = observations
                    .iter()
                    .filter(|(at, _)| *at == frame)
                    .map(|(_, observation)| *observation)
                    .collect();
                let picture = scene
                    .as_ref()
                    .map_err(|error| format!("{error:#}"))
                    .and_then(|scene| {
                        let size = size.context("canvas size").map_err(|e| e.to_string())?;
                        if let Some(gpu) = gpu.as_deref_mut() {
                            // Inspect the raw texture before composition over a
                            // background, with the same premultiplication as CPU.
                            return scene
                                .describe(
                                    size.into(),
                                    true,
                                    (SampleTime::at(frame, None, 0), FrameRate(24, 1)),
                                    gpu.ncf_kept_for_test(),
                                    None,
                                )
                                .and_then(|picture| paint_on_device(gpu, &picture))
                                .map_err(|error| format!("{error:#}"));
                        }
                        scene
                            .paint_frame(
                                size,
                                SampleTime::at(frame, None, 0),
                                FrameRate(24, 1),
                                true,
                                &Kept::default(),
                                None,
                            )
                            .map_err(|error| format!("{error:#}"))
                    });
                let refused = wanted.iter().any(|want| want.starts_with("diag "));
                let raster = match picture {
                    Err(error) if refused => {
                        // A refused sample has no picture to observe.
                        ensure!(
                            wanted.iter().all(|want| want.starts_with("diag ")),
                            "{name} frame {frame}"
                        );
                        let doc = xml.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
                        for want in &wanted {
                            ensure!(
                                brush_diagnostic_matches(&path, doc, &error, want),
                                "{name} frame {frame}: {want}; got {error}"
                            );
                        }
                        checked += wanted.len();
                        continue;
                    }
                    Err(error) => bail!("{name} frame {frame}: {error}"),
                    Ok(_) if refused => {
                        bail!("{name} frame {frame}: expected a diagnostic: {wanted:?}")
                    }
                    Ok(raster) => raster,
                };
                for want in wanted {
                    let fields: Vec<&str> = want.split_whitespace().collect();
                    let (x, y): (f64, f64) = (fields[1].parse()?, fields[2].parse()?);
                    let [r, g, b, a] = pixel(&raster, x.floor() as usize, y.floor() as usize);
                    let at = format!("{name} frame {frame}: {want}; got {:?}", [r, g, b, a]);
                    match (fields[0], fields.get(3)) {
                        ("clear", None) => ensure!(a == 0, "{at}"),
                        // No paint in these cases is under half opaque.
                        ("ink", None) => ensure!(a >= 126, "{at}"),
                        ("ink", Some(color)) => {
                            let value =
                                u32::from_str_radix(color.strip_prefix('#').context("color")?, 16)?
                                    .to_be_bytes();
                            // The topmost paint over a clear canvas, with
                            // premultiplied alpha.
                            let alpha = u32::from(value[3]);
                            for (got, straight) in [r, g, b].into_iter().zip(value) {
                                let want = (u32::from(straight) * alpha + 127) / 255;
                                ensure!(u32::from(got).abs_diff(want) <= 2, "{at}");
                            }
                            ensure!(u32::from(a).abs_diff(alpha) <= 2, "{at}");
                        }
                        _ => bail!("{name}: unknown expectation: {want}"),
                    }
                    checked += 1;
                }
            }
        }
    }
    Ok(checked)
}

#[test]
fn brushed_strokes_meet_the_shared_cases() -> Result<()> {
    let checked = brush_cases("")?;
    ensure!(checked == 485, "{checked} expectations ran, not 485");
    Ok(())
}

#[cfg(all(target_os = "macos", feature = "skia-gpu"))]
#[test]
fn gpu_brush_shared_cases() -> Result<()> {
    use crate::{RenderBackend, RenderPainter};
    let mut gpu =
        crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
    for folder in ["", "tonal", "profile", "slice", "loop", "masked"] {
        brush_cases_with(folder, Some(&mut gpu))?;
    }
    Ok(())
}

#[test]
fn brush_precision_tracks_device_magnification() -> Result<()> {
    // An original CC0 cubic, drawn directly and inside an inversely
    // scaled group. Powers of two leave the coordinates exactly equal.
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/brush-strokes");
    let scratch = tempfile::tempdir()?;
    for art in ["assets/box.svg", "tonal/assets/full.png"] {
        let file = cases.join(art);
        let name = file.file_name().unwrap().to_str().unwrap();
        std::fs::copy(&file, scratch.path().join(name))?;
        let draw = |scale: f32| -> Result<Raster> {
            let [x, y, a, b, c, d, u, v, w] =
                [45., 226., 131., -240., 469., 600., 555., 75., 48.].map(|n| n / scale);
            let scene = format!(
                r##"<scene width="600" height="348" frame-rate="24">
                <group scale-x="{scale}" scale-y="{scale}"><shape>
                  <path d="M{x} {y}C{a} {b} {c} {d} {u} {v}"/>
                  <stroke stroke-width="{w}"><brush type="stretch" href="./{name}"/>
                  <paint><solid color="#000000FF"/></paint></stroke>
                </shape></group></scene>"##
            );
            let path = scratch.path().join("scaled.nothing");
            std::fs::write(&path, scene)?;
            Scene::prepare(
                Arc::new(NcfDocument::open(&path)?),
                Arc::default(),
                &mut |path| NcfDocument::open(path).map(Arc::new),
                &mut |_| {},
            )?
            .paint_frame(
                [600, 348],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )
        };
        let native = draw(1.)?;
        assert!(native.rgba.chunks_exact(4).any(|pixel| pixel[3] == 255));
        for scale in [8., 32., 128., 512.] {
            let scaled = draw(scale)?;
            assert!(native.rgba == scaled.rgba, "{art} at {scale}x");
        }
    }
    Ok(())
}

#[test]
fn hidden_rig_samples_referenced_brushes_without_drawing_stretch_masks() -> Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ncf/conformance/brush-strokes/outer.nothing");
    let outer = r##"<scene width="8" height="8" frame-rate="24" background="#FFFFFFFF">
        <group id="gate" opacity="0">
          <animate attributeName="opacity" fill="freeze">
            <key frame="0" value="0" ease="hold"/><key frame="1" value="1"/>
          </animate>
          <sequence href="child.nothing" begin="0f" dur="2f" source-start="0s"/>
        </group>
    </scene>"##;
    let child = r##"<scene width="8" height="8">
        <shape><line x1="0" y1="4" x2="8" y2="4"/>
          <stroke stroke-width="4">
            <brush type="stretch" href="./tonal/assets/even.png"/>
            <paint><solid color="#FF0000FF"/></paint>
          </stroke>
        </shape>
    </scene>"##;
    let load = |child: &str| -> Result<Scene> {
        Scene::prepare(
            Arc::new(NcfDocument::parse(&path, outer.to_owned())?),
            Arc::default(),
            &mut |path| NcfDocument::parse(path, child.to_owned()).map(Arc::new),
            &mut |_| {},
        )
    };
    let stacked = child.replace(
        "</stroke>",
        r##"<paint blend-mode="screen"><solid color="#0000FFFF"/></paint></stroke>"##,
    );
    for (xml, visible) in [
        (child, [255, 127, 127, 255]),
        (stacked.as_str(), [255, 127, 255, 255]),
    ] {
        let scene = load(xml)?;
        STRETCH_MASKS.set(0);
        MARK_LAYERS.set(0);
        assert_eq!(center_pixel(&scene, 0)?, [255; 4]);
        assert_eq!(STRETCH_MASKS.get(), 0);
        assert_eq!(MARK_LAYERS.get(), 0);
        assert_eq!(center_pixel(&scene, 1)?, visible);
        assert_eq!(STRETCH_MASKS.get(), 1);
        assert_eq!(MARK_LAYERS.get(), 2);
    }
    // The hidden frame still samples the upper paint and reports its owner.
    let invalid = load(&stacked.replace(
        r##"<solid color="#0000FFFF"/>"##,
        r##"<gradient type="linear" x1="0" y1="0" x2="0" y2="0">
              <stop offset="0" stop-color="#0000FFFF"/>
              <stop offset="1" stop-color="#FFFFFFFF"/>
            </gradient>"##,
    ))?;
    for frame in [0, 1] {
        let error = center_pixel(&invalid, frame).unwrap_err();
        let message = format!("{error:#}");
        assert!(
            message.contains("<gradient>: linear gradient endpoints must differ"),
            "{message}"
        );
    }
    let oversized = load(&child.replace("stroke-width=\"4\"", "stroke-width=\"1e9\""))?;
    let error = center_pixel(&oversized, 0).unwrap_err();
    assert!(format!("{error:#}").contains("too many points"));
    Ok(())
}

#[test]
fn hidden_group_preserves_device_checks_through_nested_references() -> Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ncf/conformance/brush-strokes/gate.nothing");
    let root = r##"<scene width="200" height="200" frame-rate="24" background="#004488FF">
      <group id="gate" opacity="0">
        <sequence href="middle.nothing" begin="0f" dur="1f" source-start="0s"/>
      </group>
    </scene>"##;
    let middle = r#"<scene width="200" height="200" frame-rate="24">
      <sequence href="inner.nothing" begin="0f" dur="1f" source-start="0s"/>
    </scene>"#;
    let draw = |kind: &str| -> Result<_> {
        let inner = format!(
            r##"<scene width="200" height="200">
          <shape><line x1="90" y1="100" x2="110" y2="100"/>
            <stroke stroke-width="240">
              <brush {kind} href="./tonal/assets/even.png"/>
              <paint><solid color="#FF0000FF"/></paint>
            </stroke>
          </shape>
        </scene>"##
        );
        let scene = Scene::prepare(
            Arc::new(NcfDocument::parse(&path, root.to_owned())?),
            Arc::default(),
            &mut |p| {
                let source = if p.ends_with("middle.nothing") {
                    middle
                } else {
                    &inner
                };
                NcfDocument::parse(p, source.to_owned()).map(Arc::new)
            },
            &mut |_| {},
        )?;
        scene.describe(
            [200; 2].into(),
            false,
            (SampleTime::at(0, None, 0), FrameRate(24, 1)),
            &Kept::default(),
            None,
        )
    };
    let picture = draw(r#"type="stretch""#)?;
    STRETCH_MASKS.set(0);
    let raster = paint(&picture)?;
    assert_eq!(STRETCH_MASKS.get(), 0);
    assert!(raster.rgba.chunks_exact(4).all(|p| p == [0, 68, 136, 255]));
    let error = draw(r#"type="scatter" spacing="0.01""#).unwrap_err();
    assert!(format!("{error:#}").contains("scattered artwork needs too many samples"));
    Ok(())
}

#[test]
fn a_dense_brush_costs_nothing_where_a_merged_group_is_hidden() -> Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ncf/conformance/brush-strokes/hidden.nothing");
    let describe = |look: &str| {
        // A named group makes it a rig. Other scenes leave hidden groups out.
        let xml = format!(
            r##"<scene width="200" height="200" frame-rate="24">
              <group id="gate" {look}><group><filter><blur sigma="9"/></filter>
                <shape><line x1="90" y1="100" x2="110" y2="100"/>
                  <stroke stroke-width="240">
                    <brush type="scatter" spacing="0.01" href="./tonal/assets/even.png"/>
                    <paint><solid color="#FF0000FF"/></paint>
                  </stroke>
                </shape>
              </group></group>
            </scene>"##
        );
        Scene::prepare(
            Arc::new(NcfDocument::parse(&path, xml)?),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?
        .describe_frame([200; 2], 0)
    };
    describe(r#"opacity="0" blend-mode="normal""#)?;
    for look in [r#"opacity="0""#, r#"opacity="1" blend-mode="normal""#] {
        let error = format!("{:#}", describe(look).unwrap_err());
        assert!(error.contains("scattered artwork needs too many samples"));
    }
    Ok(())
}

#[test]
fn scatter_device_work_limit_reports_at_brush() -> Result<()> {
    // The point budget accepts the 2,001 copies. The visit budget depends
    // on the pixels that the picture has.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ncf/conformance/brush-strokes/dense.nothing");
    let xml = r##"<scene width="200" height="200" frame-rate="24">
        <shape><line x1="90" y1="100" x2="110" y2="100"/>
          <stroke stroke-width="240">
            <brush type="scatter" href="./tonal/assets/even.png" spacing="0.01"/>
            <paint><solid color="#14120FFF"/></paint>
          </stroke>
        </shape>
    </scene>"##;
    // A zero-opacity rig still owes the same device-dependent diagnostic.
    let hidden = xml
        .replace("<shape>", r#"<group id="gate" opacity="0"><shape>"#)
        .replace("</shape>", "</shape></group>");
    for xml in [xml.to_owned(), hidden] {
        let scene = Scene::prepare(
            Arc::new(NcfDocument::parse(path.clone(), xml.clone())?),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let error = scene
            .paint_frame(
                [200, 200],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )
            .err()
            .context("expected dense brush to exceed the visit limit")?;
        let message = format!("{error:#}");
        assert!(
            brush_diagnostic_matches(
                &path,
                &roxmltree::Document::parse(&xml)?,
                &message,
                "diag <brush> scattered artwork needs too many samples",
            ),
            "{message}"
        );
    }
    Ok(())
}

#[test]
fn inactive_brush_tracks_restore_omitted_values() -> Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ncf/conformance/brush-strokes/tracks.nothing");
    let doc = NcfDocument::parse(
        path,
        r##"<scene width="340" height="160" frame-rate="24">
          <shape><line x1="20" y1="30" x2="320" y2="30"/>
            <stroke stroke-width="40">
              <brush type="stretch" href="./slice/assets/ends.svg">
                <animate attributeName="slice">
                  <key frame="3" value="10" ease="hold"/><key frame="12" value="10"/>
                </animate>
              </brush>
              <paint><solid color="#FFFFFFFF"/></paint>
            </stroke>
          </shape>
          <shape><line x1="20" y1="80" x2="320" y2="80"/>
            <stroke stroke-width="40">
              <animate attributeName="stroke-profile-widths">
                <key frame="3" value="0.5" ease="hold"/><key frame="12" value="0.5"/>
              </animate>
              <brush type="stretch" href="./assets/box.svg"/>
              <paint><solid color="#FFFFFFFF"/></paint>
            </stroke>
          </shape>
          <shape><line x1="20" y1="130" x2="320" y2="130"/>
            <stroke stroke-width="40" stroke-profile-widths="0 1">
              <animate attributeName="stroke-profile-positions">
                <key frame="3" value="0 0.5" ease="hold"/><key frame="12" value="0 0.5"/>
              </animate>
              <brush type="stretch" href="./assets/box.svg"/>
              <paint><solid color="#FFFFFFFF"/></paint>
            </stroke>
          </shape>
        </scene>"##
            .to_owned(),
    )?;
    let scene = Scene::prepare(
        Arc::new(doc),
        Arc::default(),
        &mut |_| unreachable!(),
        &mut |_| {},
    )?;
    // When active, the head shortens from 30 to 20, the second stroke
    // halves in width and the third reaches full width at its midpoint.
    for (frame, expected) in [(0, [255, 255, 0]), (3, [0, 0, 255]), (12, [255, 255, 0])] {
        let raster = scene.paint_frame(
            [340, 160],
            SampleTime::at(frame, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        let samples = [(45, 45), (170, 95), (170, 145)].map(|(x, y)| pixel(&raster, x, y)[3]);
        assert_eq!(samples, expected, "frame {frame}");
    }
    Ok(())
}

/// A mask whose source carries the trim uncovers a finished mark where
/// a trim on the brushed stroke would refit it. The standalone preview
/// does not draw a stroked mask source, so only the native renderer runs this case.
#[test]
fn a_mask_uncovers_a_finished_brushed_mark() -> Result<()> {
    let checked = brush_cases("masked")?;
    ensure!(checked == 10, "{checked} expectations ran, not 10");
    Ok(())
}

/// A width profile sets the width of a brushed mark along each piece.
#[test]
fn width_profiles_meet_the_shared_cases() -> Result<()> {
    let checked = brush_cases("profile")?;
    ensure!(checked == 64, "{checked} expectations ran, not 64");
    Ok(())
}

/// Protected ends keep their proportions while the middle stretches.
#[test]
fn protected_ends_meet_the_shared_cases() -> Result<()> {
    let checked = brush_cases("slice")?;
    ensure!(checked == 79, "{checked} expectations ran, not 79");
    Ok(())
}

/// A brushed span of more than one lap runs past its own start.
#[test]
fn loops_that_run_past_their_start_meet_the_shared_cases() -> Result<()> {
    let checked = brush_cases("loop")?;
    ensure!(checked == 33, "{checked} expectations ran, not 33");
    Ok(())
}

/// One brushed piece runs at most 64 laps, and a span beyond is reported.
#[test]
fn a_brushed_span_beyond_the_lap_limit_is_reported() -> Result<()> {
    let cases =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/brush-strokes/loop");
    let scratch = tempfile::tempdir()?;
    std::fs::create_dir(scratch.path().join("assets"))?;
    std::fs::copy(
        cases.join("assets/rise.svg"),
        scratch.path().join("assets/rise.svg"),
    )?;
    let original = std::fs::read_to_string(cases.join("01-overlap.nothing"))?;
    let paint = |end: &str| -> Result<()> {
        let path = scratch.path().join("laps.nothing");
        std::fs::write(&path, original.replace(r#"end="1.25""#, end))?;
        let scene = Scene::prepare(
            Arc::new(NcfDocument::open(&path)?),
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        scene.paint_frame(
            [200, 200],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        Ok(())
    };
    paint(r#"end="64""#)?;
    let error = format!("{:#}", paint(r#"end="65""#).unwrap_err());
    ensure!(
        error.contains("<trim>") && error.contains("at most 64 laps"),
        "{error}"
    );
    Ok(())
}

/// A brushed stroke that would build more points than the renderer allows is
/// reported at its brush, before the points are made.
#[test]
fn a_brushed_stroke_beyond_the_point_limit_is_reported() -> Result<()> {
    let cases =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/brush-strokes/loop");
    let scratch = tempfile::tempdir()?;
    std::fs::create_dir(scratch.path().join("assets"))?;
    std::fs::copy(
        cases.join("assets/rise.svg"),
        scratch.path().join("assets/rise.svg"),
    )?;
    let original = std::fs::read_to_string(cases.join("01-overlap.nothing"))?;
    let path = scratch.path().join("wide.nothing");
    std::fs::write(
        &path,
        original.replace(r#"stroke-width="20""#, r#"stroke-width="1e9""#),
    )?;
    let scene = Scene::prepare(
        Arc::new(NcfDocument::open(&path)?),
        Arc::default(),
        &mut |path| NcfDocument::open(path).map(Arc::new),
        &mut |_| {},
    )?;
    let error = scene
        .paint_frame(
            [200, 200],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )
        .map(|_| ())
        .unwrap_err();
    let error = format!("{error:#}");
    ensure!(
        error.contains("<brush>") && error.contains("too many points"),
        "{error}"
    );
    Ok(())
}

/// Tonal artwork lays the stroke's paint by the alpha of a PNG image.
#[test]
fn tonal_brushes_meet_the_shared_cases() -> Result<()> {
    let checked = brush_cases("tonal")?;
    ensure!(checked == 167, "{checked} expectations ran, not 167");
    Ok(())
}
