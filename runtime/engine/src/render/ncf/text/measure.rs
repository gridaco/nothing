//! A strict subset of how a scene shapes a single run of text.
use super::shape::{Shaper, glyph_ranges, paragraph_scripts};
use crate::render::ncf::{
    finite_scalar,
    fonts::{FontEnvironment, ResolvedFace},
};
use anyhow::{Context, Result, ensure};
use nothing_format::fonts::FontBindings;
use rustybuzz::{GlyphBuffer, ttf_parser::GlyphId};
use serde::Serialize;
use std::{collections::BTreeSet, path::Path, sync::Arc};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

/// Horizontal start positions in scene units from the LTR start anchor.
#[derive(Debug, Serialize)]
pub struct TextMeasurement {
    pub advance: f64,
    pub clusters: Vec<TextCluster>,
}

/// One independently drawable slice, indexed by half-open UTF-8 byte offsets.
#[derive(Debug, Serialize)]
pub struct TextCluster {
    pub start: usize,
    pub end: usize,
    pub x: f64,
    pub advance: f64,
}

/// Experimentally measure one plain Latin line against the installed fonts.
pub fn measure_text(copy: &str, family: &str, size: f64, weight: u16) -> Result<TextMeasurement> {
    let fonts = FontEnvironment::new(Arc::default())?;
    measure(&fonts, copy, family, size, weight)
}

/// Measure one plain Latin line using the font bindings beside an existing
/// project entry. This reads the fonts without parsing the edit or its media.
pub fn measure_text_for_entry(
    path: &Path,
    copy: &str,
    family: &str,
    size: f64,
    weight: u16,
) -> Result<TextMeasurement> {
    let entry = crate::Project::entry_path(path);
    ensure!(
        crate::Project::is_editable(&entry) && entry.is_file(),
        "expected an existing composition.timeline or .nothing entry, got {}",
        entry.display()
    );
    let root = entry.parent().context("project needs a parent directory")?;
    let fonts = FontEnvironment::new(Arc::new(FontBindings::load(root, &mut |_| {})?))?;
    measure(&fonts, copy, family, size, weight)
}

fn measure(
    fonts: &FontEnvironment,
    copy: &str,
    family: &str,
    size: f64,
    weight: u16,
) -> Result<TextMeasurement> {
    ensure!(
        !family.trim().is_empty() && !family.contains(char::is_control),
        "expected one nonempty font family name"
    );
    ensure!((1..=1000).contains(&weight), "font-weight must be 1–1000");
    ensure!(finite_scalar(size)? > 0., "font-size must be positive");
    ensure!(!copy.is_empty(), "expected a nonempty line");
    // Printable ASCII and Latin with combining diacritics form one LTR script
    // run. In particular, exclude the invisible combining grapheme joiner.
    ensure!(
        copy.chars().all(|ch| ch == ' '
            || ch.is_ascii_graphic()
            || ch.script() == Script::Latin
            || matches!(ch, '\u{0300}'..='\u{034e}' | '\u{0350}'..='\u{036f}')),
        "expected plain Latin text on one line without controls"
    );
    let face = fonts
        .matched_face(family, weight)
        .with_context(|| format!("missing font family {family:?} at weight {weight}"))?;
    let parsed = face.face();
    let scale = size / f64::from(parsed.units_per_em());
    let boundaries: BTreeSet<_> = copy.grapheme_indices(true).map(|(i, _)| i).collect();
    let line = shape(&face, copy);
    let mut clusters = Vec::new();
    let mut pen = 0.;
    let mut next = 0;
    for (range, indices) in glyph_ranges(&line, copy.len()) {
        let start = range.start;
        let end = range.end;
        ensure!(
            start == next && boundaries.contains(&start),
            "invalid grapheme boundary at byte {start}"
        );
        let piece = &copy[range];
        let alone = shape(&face, piece);
        ensure!(
            alone.len() == indices.len(),
            "context changes the glyph count at bytes {start}..{end}"
        );
        // Legacy pair kerning can put part of the adjustment in the
        // second glyph's offset. Recover the start at which this entire
        // piece draws identically in isolation, in design units.
        let shift = i64::from(line.glyph_positions()[indices.start].x_offset)
            - i64::from(alone.glyph_positions()[0].x_offset);
        let x = pen + shift as f64 * scale;
        let mut delta = 0_i64;
        for (j, i) in indices.enumerate() {
            let id = line.glyph_infos()[i].glyph_id;
            ensure!(id != 0, "font fallback required at bytes {start}..{end}");
            ensure!(
                piece.chars().all(char::is_whitespace)
                    || parsed.glyph_bounding_box(GlyphId(id as u16)).is_some(),
                "missing glyph outline at bytes {start}..{end}"
            );
            let pos = line.glyph_positions()[i];
            let isolated = alone.glyph_positions()[j];
            ensure!(
                id == alone.glyph_infos()[j].glyph_id
                    && pos.y_offset == isolated.y_offset
                    && delta + i64::from(pos.x_offset) == shift + i64::from(isolated.x_offset),
                "context changes the drawing at bytes {start}..{end}"
            );
            delta += i64::from(pos.x_advance) - i64::from(isolated.x_advance);
            pen += f64::from(pos.x_advance) * scale;
        }
        clusters.push(TextCluster {
            start,
            end,
            x,
            advance: 0.,
        });
        next = end;
    }
    ensure!(next == copy.len(), "incomplete text coverage");
    finite_scalar(pen)?;
    // Adjacent placements share a boundary, including around spaces.
    let mut right = pen;
    for cluster in clusters.iter_mut().rev() {
        cluster.advance = right - cluster.x;
        ensure!(
            cluster.advance > 0.,
            "nonpositive advance at byte {}",
            cluster.start
        );
        right = cluster.x;
    }
    ensure!(right == 0., "first cluster would move the line origin");
    Ok(TextMeasurement {
        advance: pen,
        clusters,
    })
}

fn shape(face: &ResolvedFace, copy: &str) -> GlyphBuffer {
    Shaper {
        script: paragraph_scripts(copy)[0],
        rtl: false,
    }
    .shape(face, copy, "", "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ncf::Scene;
    use nothing_format::ncf::NcfDocument;
    use std::fs;

    fn project(path: &str) -> Result<tempfile::TempDir> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::write(
            root.join("master.nothing"),
            r#"<scene width="480" height="96"/>"#,
        )?;
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(path),
            root.join("font"),
        )?;
        fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"Test","weight":400,"path":"font"}]"#,
        )?;
        Ok(dir)
    }

    #[test]
    fn pieces_reproduce_native_glyphs_at_the_same_positions() -> Result<()> {
        let aileron = project("../fixtures/fonts/Aileron-Black.otf")?;
        let grid = project("../fixtures/fonts/NothingGridSans.ttf")?;
        let label = vec![
            "D", "o", "u", "b", "l", "e", " ", "C", "h", "e", "r", "r", "y", " ",
        ];
        for (entry, family, size, weight, copy, expected) in [
            (Some(&aileron), "Test", 48., 400, "AV", vec!["A", "V"]),
            (
                Some(&grid),
                "Test",
                48.,
                400,
                " ffi  e\u{301} ",
                vec![" ", "ffi", " ", " ", "e\u{301}", " "],
            ),
            // Two entries share an alias. Each resolves the nearest weight using its own face.
            (
                Some(&aileron),
                "Test",
                42.,
                900,
                "Double Cherry ",
                label.clone(),
            ),
            (Some(&grid), "Test", 42., 900, "Double Cherry ", label),
            // This face's legacy kerning shifts the second glyph as well
            // as the first advance. Include word boundaries and trailing space.
            #[cfg(target_os = "macos")]
            (
                None,
                "Helvetica Neue",
                48.,
                400,
                "AV AV ",
                vec!["A", "V", " ", "A", "V", " "],
            ),
        ] {
            let query = |copy: &str| match entry {
                Some(dir) => measure_text_for_entry(
                    &dir.path().join("master.nothing"),
                    copy,
                    family,
                    size,
                    weight,
                ),
                None => measure_text(copy, family, size, weight),
            };
            let line = query(copy)?;
            if copy == "AV" {
                assert!(line.advance < query("A")?.advance + query("V")?.advance);
            }
            let text = |x, s: &str| {
                format!(
                    r#"<shape><text font-family="{family}" font-size="{size}" font-weight="{weight}" x="{x}">{s}</text></shape>"#
                )
            };
            let mut xml = format!("<scene>{}", text(0., copy));
            let mut pen = 0.;
            assert_eq!(line.clusters.len(), expected.len());
            for (piece, expected) in line.clusters.iter().zip(expected) {
                let s = &copy[piece.start..piece.end];
                assert_eq!(s, expected);
                assert_eq!(piece.x, pen);
                assert!(piece.advance > 0.);
                pen += piece.advance;
                xml.push_str(&text(piece.x, s));
            }
            assert_eq!(line.advance, pen);
            xml.push_str("</scene>");
            let bindings = match entry {
                Some(dir) => Arc::new(FontBindings::load(dir.path(), &mut |_| {})?),
                None => Arc::default(),
            };
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse("text.nothing", xml)?),
                bindings,
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            // Compare positioned outlines before antialiasing or compositing.
            let mut runs = Vec::new();
            scene.visit_base_text(&scene.file, |ctx, node| {
                let layout = super::super::positioned(ctx, node, false, None)?;
                let native = &layout.lines[0];
                if runs.is_empty() {
                    assert_eq!(native.width, line.advance);
                }
                let [x, y] = layout.line_origin(0, native.width);
                runs.push(
                    native
                        .glyphs
                        .iter()
                        .map(|g| (g.id, g.scale, x + g.x, y - g.y))
                        .collect::<Vec<_>>(),
                );
                Ok(())
            })?;
            let whole = runs.remove(0);
            assert_eq!(whole, runs.concat());
        }
        Ok(())
    }

    #[test]
    fn refuses_contextual_substitution_and_unsupported_input() -> Result<()> {
        let caveat = project("../../fixtures/fonts/Caveat/Caveat-VariableFont_wght.ttf")?;
        // Caveat alternates the form of consecutive lowercase letters.
        let error = measure_text_for_entry(
            &caveat.path().join("master.nothing"),
            "bb",
            "Test",
            48.,
            400,
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("context changes the drawing"),
            "{error}"
        );

        let grid = project("../fixtures/fonts/NothingGridSans.ttf")?;
        let entry = grid.path().join("master.nothing");
        for copy in ["", "\n", "A\tB", "a\u{200d}b", "אב", "ø"] {
            assert!(
                measure_text_for_entry(&entry, copy, "Test", 48., 400).is_err(),
                "{copy:?}"
            );
        }
        assert!(measure_text_for_entry(&entry, "A", "Absent", 48., 400).is_err());
        assert!(measure_text_for_entry(&entry, "A", "Test", f64::NAN, 400).is_err());
        assert!(measure_text_for_entry(&entry, "A", "Test", 48., 1001).is_err());
        Ok(())
    }
}
