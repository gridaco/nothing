//! The copy of a text with a style for each part, and where its lines stand.
use super::{lines::Asked, requests::font_request, shape::Line};
use crate::render::ncf::{Element, box_fits, child, fit, fonts::ResolvedFace, moment::Moment};
use crate::render_policy::{self, RenderDiagnostic, RenderSourceLocation};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::Bounds;
use std::sync::Arc;
use unicode_bidi::Level;
use unicode_segmentation::UnicodeSegmentation;

fn report_text_recovery(
    ctx: &Moment<'_>,
    owner: Element<'_, '_>,
    code: &str,
    recovery: &str,
    message: String,
) {
    let pos = owner.document().text_pos_at(owner.range().start);
    let mut diagnostic = RenderDiagnostic::new(code, "render", message);
    diagnostic.source = Some(RenderSourceLocation {
        file: ctx.file.doc.path().to_path_buf(),
        line: Some(pos.row),
        column: Some(pos.col),
    });
    diagnostic.recovery = Some(recovery.into());
    render_policy::record(diagnostic);
}

#[derive(Clone)]
pub(super) struct Style {
    pub(super) face: Arc<ResolvedFace>,
    pub(super) family: String,
    pub(super) size: f64,
    pub(super) weight: u16,
    pub(super) ink: usize,
}

pub(super) struct Run<'a, 'input> {
    pub(super) end: usize,
    pub(super) style: Style,
    pub(super) owner: Element<'a, 'input>,
}

#[derive(Default)]
pub(super) struct Paragraph<'a, 'input> {
    pub(super) copy: String,
    tabs: Vec<usize>,
    pub(super) runs: Vec<Run<'a, 'input>>,
    pub(super) fills: Vec<Option<Element<'a, 'input>>>,
}

pub(in crate::render::ncf) fn validate_base_fonts(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
) -> Result<()> {
    Paragraph::default().collect(ctx, node, false, None)?;
    Ok(())
}

impl<'a, 'input> Paragraph<'a, 'input> {
    fn collect(
        &mut self,
        ctx: &Moment<'_>,
        node: Element<'a, 'input>,
        appearance: bool,
        replacement: Option<&str>,
    ) -> Result<Style> {
        let root = self.style(ctx, node, None, appearance)?;
        if child(node, "span").is_none() {
            self.append_leaf(ctx, node, &root, replacement)?;
            return Ok(root);
        }

        // Resume each owner's mixed content with its original style after a span.
        let mut stack = vec![(node, node.children(), root.clone())];
        while let Some((owner, children, style)) = stack.last_mut() {
            let Some(content) = children.next() else {
                stack.pop();
                continue;
            };
            if content.is_text() {
                self.append(content.text().expect("character data"), *owner, style);
            } else if content.has_tag_name("span") {
                let span = self.style(ctx, content, Some(style), appearance)?;
                if child(content, "span").is_some() {
                    stack.push((content, content.children(), span));
                } else {
                    self.append_leaf(ctx, content, &span, None)?;
                }
            }
        }
        Ok(root)
    }

    fn style(
        &mut self,
        ctx: &Moment<'_>,
        node: Element<'a, 'input>,
        parent: Option<&Style>,
        appearance: bool,
    ) -> Result<Style> {
        let (family, weight) = font_request(
            ctx.sample,
            ctx.file.doc.path(),
            node,
            parent.map_or("", |style| style.family.as_str()),
            parent.map_or(400, |style| style.weight),
        )?;
        let inherited = parent.filter(|style| {
            style.family == family
                && style.weight == weight
                && node.unqualified_attribute("font-family").is_none()
                && node.unqualified_attribute("font-weight").is_none()
        });
        let face = match inherited {
            Some(style) => Arc::clone(&style.face),
            None => {
                let (face, substituted) =
                    ctx.fonts
                        .primary(ctx.file.doc.path(), node, &family, weight)?;
                if substituted {
                    report_text_recovery(
                        ctx,
                        node,
                        "missing_font_family",
                        "font_substitute",
                        format!(
                            "missing font family {family:?} at weight {weight}; substitute {:?}",
                            face.family
                        ),
                    );
                }
                face
            }
        };
        let size = ctx.number(node, "font-size", parent.map(|s| s.size))?;
        let mut ink = parent.map_or(0, |s| s.ink);
        if appearance && let Some(fill) = child(node, "fill") {
            ink = self.fills.len();
            self.fills.push(Some(fill));
        }
        Ok(Style {
            face,
            family,
            size,
            weight,
            ink,
        })
    }

    fn append_leaf(
        &mut self,
        ctx: &Moment<'_>,
        node: Element<'a, 'input>,
        style: &Style,
        replacement: Option<&str>,
    ) -> Result<()> {
        if let Some(copy) = replacement {
            self.append(copy, node, style);
        } else {
            let base: String = node
                .children()
                .filter(|child| child.is_text())
                .filter_map(|n| n.text())
                .collect();
            let copy = ctx.string(node, "value", &base)?;
            self.append(&copy, node, style);
        }
        Ok(())
    }

    fn append(&mut self, copy: &str, owner: Element<'a, 'input>, style: &Style) {
        if !copy.is_empty() {
            for ch in copy.chars() {
                if ch == '\t' {
                    self.tabs.push(self.copy.len());
                    self.copy.push_str("    ");
                } else {
                    self.copy.push(ch);
                }
            }
            self.runs.push(Run {
                end: self.copy.len(),
                style: style.clone(),
                owner,
            });
        }
    }

    /// All of a letter needs the same font and size.
    fn check_clusters(&self, ctx: &Moment<'_>) -> Result<()> {
        for (begin, grapheme) in self.copy.grapheme_indices(true) {
            let first = &self.runs[self.run_at(begin)];
            for run in &self.runs[self.run_at(begin)..=self.run_at(begin + grapheme.len() - 1)] {
                ensure!(
                    compatible(&first.style, &run.style),
                    "{}",
                    ctx.error(run.owner, "a font or size change splits a grapheme cluster")
                );
            }
        }
        Ok(())
    }

    pub(super) fn run_at(&self, pos: usize) -> usize {
        self.runs.partition_point(|r| r.end <= pos)
    }

    pub(super) fn source_offset(&self, offset: usize) -> usize {
        offset - 3 * self.tabs.partition_point(|&tab| tab + 4 <= offset)
    }
}

pub(super) fn compatible(a: &Style, b: &Style) -> bool {
    a.size == b.size && (Arc::ptr_eq(&a.face, &b.face) || a.face.same_font(&b.face))
}

pub(super) struct PositionedText<'a, 'input> {
    pub(super) paragraph: Paragraph<'a, 'input>,
    pub(super) lines: Arc<[Line]>,
    origin: [f64; 2],
    anchor: f64,
    step: f64,
    pub(super) bounds: Bounds,
    #[cfg(feature = "host-audio")]
    pub(super) ascent: f64,
    #[cfg(feature = "host-audio")]
    pub(super) descent: f64,
    #[cfg(feature = "host-audio")]
    pub(super) size: f64,
}

impl PositionedText<'_, '_> {
    pub(super) fn line_origin(&self, index: usize, width: f64) -> [f64; 2] {
        [
            self.origin[0] - width * self.anchor,
            self.origin[1] + index as f64 * self.step,
        ]
    }
}

pub(super) fn positioned<'a, 'input>(
    ctx: &Moment<'_>,
    node: Element<'a, 'input>,
    appearance: bool,
    replacement: Option<&str>,
) -> Result<PositionedText<'a, 'input>> {
    let mut paragraph = Paragraph::default();
    let shape = node.parent_element().context("text needs a shape owner")?;
    paragraph.fills.push(child(shape, "fill"));
    let style = paragraph.collect(ctx, node, appearance, replacement)?;

    let direction = match ctx.string(node, "direction", "ltr")?.as_str() {
        "ltr" => Level::ltr(),
        "rtl" => Level::rtl(),
        name => anyhow::bail!("{}", ctx.error(node, format!("unknown direction {name}"))),
    };
    let anchor = match ctx.string(node, "text-anchor", "start")?.as_str() {
        "start" => {
            if direction.is_rtl() {
                1.
            } else {
                0.
            }
        }
        "middle" => 0.5,
        "end" => {
            if direction.is_ltr() {
                1.
            } else {
                0.
            }
        }
        name => anyhow::bail!("{}", ctx.error(node, format!("unknown text anchor {name}"))),
    };
    let x = ctx.number(node, "x", Some(0.))?;
    let y = ctx.number(node, "y", Some(0.))?;
    let step = ctx.number(node, "line-height", Some(1.2 * style.size))?;
    let width = node
        .unqualified_attribute("inline-size")
        .map(|_| ctx.number(node, "inline-size", None))
        .transpose()?;

    let set = || {
        paragraph.check_clusters(ctx)?;
        Ok(paragraph.lines(ctx, width, direction))
    };
    let lines = match ctx.kept {
        Some(kept) => {
            let asked = Asked {
                fonts: ctx.fonts,
                paragraph: &paragraph,
                width,
                direction,
            };
            kept.lines.get(asked, set)?
        }
        None => set()?.into(),
    };
    for glyph in lines
        .iter()
        .flat_map(|line| &line.glyphs)
        .filter(|g| g.missing)
    {
        let owner = &paragraph.runs[paragraph.run_at(glyph.cluster.start)];
        let copy = &paragraph.copy[glyph.cluster.clone()];
        let start = paragraph.source_offset(glyph.cluster.start);
        let end = paragraph.source_offset(glyph.cluster.end);
        report_text_recovery(
            ctx,
            owner.owner,
            "missing_glyph",
            "missing_glyph",
            format!(
                "missing glyph for {copy:?} at text bytes {start}..{end} for {:?} at weight {}",
                owner.style.family, owner.style.weight
            ),
        );
    }

    let box_width = width.unwrap_or_else(|| lines.iter().map(|line| line.width).fold(0., f64::max));
    let left = x - box_width * anchor;
    let root_face = style.face.face();
    let metrics = root_face.tables().hhea;
    let units = style.size / f64::from(root_face.units_per_em());
    let ascent = f64::from(metrics.ascender) * units;
    let descent = -f64::from(metrics.descender) * units;
    let last_baseline = y + (lines.len() - 1) as f64 * step;
    let bounds = Bounds {
        min: [left, y - ascent],
        max: [left + box_width, last_baseline + descent],
    };
    let text = PositionedText {
        paragraph,
        lines,
        origin: [x, y],
        anchor,
        step,
        bounds,
        #[cfg(feature = "host-audio")]
        ascent,
        #[cfg(feature = "host-audio")]
        descent,
        #[cfg(feature = "host-audio")]
        size: style.size,
    };
    let origins = (text.lines.iter().enumerate())
        .flat_map(|(index, line)| text.line_origin(index, line.width));
    ensure!(
        box_fits(&text.bounds) && fit(origins),
        "nonfinite computed coordinate"
    );
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{font_report::FontReportBuilder, render::ncf::Scene};
    use nothing_format::{fonts::FontBindings, ncf::NcfDocument};

    #[test]
    fn deep_spans_restore_enclosing_runs_and_font_requests() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let source = format!(
            r##"<scene width="100" height="100"><shape>
<text font-family="NCF Arithmetic" font-size="12">A<span font-size="16">B{}<span font-size="20">C</span>{}D<fill><paint><solid color="#FFFFFFFF"/></paint></fill></span>E</text>
</shape></scene>"##,
            "<span>".repeat(4096),
            "</span>".repeat(4096),
        );
        let document = NcfDocument::parse(root.join("deep.nothing"), source)?;
        let scene = Scene::prepare(
            Arc::new(document),
            Arc::new(FontBindings::load(root, &mut |_| {})?),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let mut report = FontReportBuilder::new(root);
        scene.collect_missing_fonts(&mut report)?;
        assert!(report.finish().missing_families.is_empty());
        scene.visit_base_text(&scene.file, |ctx, node| {
            let mut paragraph = Paragraph::default();
            paragraph.fills.push(None);
            let style = paragraph.collect(ctx, node, true, None)?;
            assert_eq!(style.size, 12.);
            assert_eq!(paragraph.copy, "ABCDE");
            let runs: Vec<_> = paragraph
                .runs
                .iter()
                .map(|run| (run.style.size, run.style.ink))
                .collect();
            assert_eq!(runs, [(12., 0), (16., 1), (20., 1), (16., 1), (12., 0)]);
            Ok(())
        })
    }
}
