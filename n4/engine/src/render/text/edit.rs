//! Immutable paragraph-local geometry for the editor's displayed text.
use std::ops::Range;
#[cfg(test)]
use std::path::Path;

#[cfg(test)]
use anyhow::{Context, Result, ensure};
#[cfg(test)]
use skia_safe::{
    Typeface,
    textlayout::{Paragraph, RectHeightStyle, RectWidthStyle, TextDirection},
};
use unicode_segmentation::UnicodeSegmentation;

#[cfg(test)]
use super::{ShapedLabel, layout};
#[cfg(test)]
use crate::MAX_SURFACE_DIMENSION;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TextAffinity {
    Upstream,
    #[default]
    Downstream,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TextPosition {
    pub offset: usize,
    pub affinity: TextAffinity,
}

struct Line {
    start: usize,
    left: f64,
    top: f64,
    bottom: f64,
    first: usize,
    end: usize,
}

struct Grapheme {
    bytes: Range<usize>,
    line: usize,
    edges: [f64; 2],
    newline: bool,
}

/// One grapheme in a shaped text line, addressed in its unexpanded source.
pub(crate) struct EditGrapheme {
    pub bytes: Range<usize>,
    pub edges: [f64; 2],
    pub newline: bool,
}

/// Editable coordinates sampled by the same layout rules as the painted text.
pub(crate) struct EditLine {
    pub start: usize,
    pub left: f64,
    pub top: f64,
    pub bottom: f64,
    pub graphemes: Vec<EditGrapheme>,
}

/// Paragraph-local navigation and selection over shaped geometry.
pub(crate) struct EditLayout {
    bounds: [f64; 4],
    bytes: usize,
    empty_selection_width: f64,
    lines: Vec<Line>,
    graphemes: Vec<Grapheme>,
    word_breaks: Vec<usize>,
}

impl EditLayout {
    pub(crate) fn from_visual_lines(
        text: &str,
        bounds: [f64; 4],
        empty_selection_width: f64,
        visual: impl IntoIterator<Item = EditLine>,
    ) -> Self {
        let mut graphemes = Vec::new();
        let lines: Vec<_> = visual
            .into_iter()
            .enumerate()
            .map(|(line, visual)| {
                let first = graphemes.len();
                graphemes.extend(visual.graphemes.into_iter().map(|grapheme| Grapheme {
                    bytes: grapheme.bytes,
                    line,
                    edges: grapheme.edges,
                    newline: grapheme.newline,
                }));
                Line {
                    start: visual.start,
                    left: visual.left,
                    top: visual.top,
                    bottom: visual.bottom,
                    first,
                    end: graphemes.len(),
                }
            })
            .collect();
        assert!(!lines.is_empty(), "text layout has at least one line");
        let word_breaks = Self::word_breaks(text, &graphemes);
        Self {
            bounds,
            bytes: text.len(),
            empty_selection_width,
            lines,
            graphemes,
            word_breaks,
        }
    }

    #[cfg(test)]
    pub(crate) fn prepare(
        text: &str,
        font_path: &Path,
        face: Typeface,
        size: u32,
        width: u32,
    ) -> Result<(Self, ShapedLabel)> {
        let paragraph = layout(text, face, size, width)
            .with_context(|| format!("lay out editable text in {}", font_path.display()))?;
        ensure!(
            paragraph.height().ceil() <= MAX_SURFACE_DIMENSION as f32,
            "paragraph exceeds height limit"
        );
        // Preedit can briefly require a glyph the authored face cannot draw.
        // Keep Skia's missing-glyph placeholder here. The ordinary paint and
        // accepted artwork preparation still require full glyph coverage.
        let geometry = Self::from_paragraph(text, size, width, &paragraph);
        let shaped = ShapedLabel::from_paragraph(text, width, paragraph)?;
        Ok((geometry, shaped))
    }

    #[cfg(test)]
    fn from_paragraph(text: &str, size: u32, width: u32, paragraph: &Paragraph) -> Self {
        let mut chars = text.chars();
        let (mut utf16_offset, mut byte_offset) = (0, 0);
        let mut previous_end = 0;
        let mut lines: Vec<_> = paragraph
            .get_line_metrics()
            .into_iter()
            .map(|line| {
                // Skia can report the last newline as both the end of the
                // preceding line and the start of the trailing empty line.
                let start = line.start_index.max(previous_end);
                while utf16_offset < start {
                    let Some(ch) = chars.next() else { break };
                    utf16_offset += ch.len_utf16();
                    byte_offset += ch.len_utf8();
                }
                previous_end = line.end_including_newline.max(start);
                Line {
                    start: byte_offset,
                    left: line.left,
                    top: line.baseline - line.ascent,
                    bottom: line.baseline + line.descent,
                    first: 0,
                    end: 0,
                }
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line {
                start: 0,
                left: 0.,
                top: 0.,
                bottom: f64::from(paragraph.height()).max(f64::from(size)),
                first: 0,
                end: 0,
            });
        }
        let height = f64::from(paragraph.height()).max(lines.last().unwrap().bottom);
        let mut graphemes: Vec<Grapheme> = Vec::new();
        let mut utf16 = 0;
        let mut line = 0;
        for (start, cluster) in text.grapheme_indices(true) {
            while line + 1 < lines.len() && start >= lines[line + 1].start {
                lines[line].end = graphemes.len();
                line += 1;
                lines[line].first = graphemes.len();
            }
            let end = utf16 + cluster.encode_utf16().count();
            let newline = matches!(
                cluster,
                "\r" | "\n" | "\r\n" | "\u{85}" | "\u{2028}" | "\u{2029}"
            );
            let boxes = paragraph.get_rects_for_range(
                utf16..end,
                RectHeightStyle::Max,
                RectWidthStyle::Tight,
            );
            let current_line = &lines[line];
            let edges = boxes
                .iter()
                .find(|b| f64::from(b.rect.center_y()) <= current_line.bottom + 0.5)
                .map(|b| {
                    let mut edges = [f64::from(b.rect.left), f64::from(b.rect.right)];
                    if b.direct == TextDirection::RTL {
                        edges.reverse();
                    }
                    edges
                })
                .unwrap_or_else(|| {
                    // Some format controls and hard breaks have no box.
                    let x = graphemes
                        .last()
                        .filter(|g| g.line == line)
                        .map_or(current_line.left, |g| g.edges[1]);
                    [x; 2]
                });
            graphemes.push(Grapheme {
                bytes: start..start + cluster.len(),
                line,
                edges,
                newline,
            });
            utf16 = end;
        }
        lines[line].end = graphemes.len();
        for line in &mut lines[line + 1..] {
            line.first = graphemes.len();
            line.end = graphemes.len();
        }
        Self {
            bounds: [0., 0., f64::from(width), height],
            bytes: text.len(),
            empty_selection_width: f64::from(size) * 0.3,
            lines,
            word_breaks: Self::word_breaks(text, &graphemes),
            graphemes,
        }
    }

    fn word_breaks(text: &str, graphemes: &[Grapheme]) -> Vec<usize> {
        // A word can only start at an editable grapheme boundary.
        let mut clusters = graphemes.iter().peekable();
        text.split_word_bound_indices()
            .filter_map(|(start, _)| {
                while clusters
                    .peek()
                    .is_some_and(|cluster| cluster.bytes.start < start)
                {
                    clusters.next();
                }
                clusters
                    .peek()
                    .filter(|cluster| cluster.bytes.start == start)
                    .map(|_| start)
            })
            .chain(std::iter::once(text.len()))
            .collect()
    }

    pub(crate) fn bounds(&self) -> [f64; 4] {
        self.bounds
    }

    pub(crate) fn position_at(&self, [x, y]: [f64; 2]) -> TextPosition {
        self.position_on_line(self.line_index_at(y), |edge| (edge - x).abs())
    }

    fn line_index_at(&self, y: f64) -> usize {
        self.lines
            .partition_point(|line| y >= line.top)
            .saturating_sub(1)
    }

    /// The word or separator at the painted cluster under the pointer.
    pub(crate) fn word_at(&self, [x, y]: [f64; 2]) -> Range<usize> {
        let line = &self.lines[self.line_index_at(y)];
        // Hit the cluster's extent. A caret at its trailing edge can also
        // be at the following separator's leading edge.
        let distance = |cluster: &Grapheme| {
            let [a, b] = cluster.edges;
            (a.min(b) - x).max(x - a.max(b)).max(0.)
        };
        let Some(cluster) = self.graphemes[line.first..line.end]
            .iter()
            .filter(|cluster| !cluster.newline)
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        else {
            return line.start..line.start;
        };
        let end = self
            .word_breaks
            .partition_point(|&offset| offset <= cluster.bytes.start);
        self.word_breaks[end - 1]..self.word_breaks[end]
    }

    /// The logical text of a visual line, including its hard break if present.
    pub(crate) fn line_at(&self, [_, y]: [f64; 2]) -> Range<usize> {
        let index = self.line_index_at(y);
        let end = self
            .lines
            .get(index + 1)
            .map_or(self.bytes, |line| line.start);
        self.lines[index].start..end
    }

    fn position_on_line(&self, line: usize, score: impl Fn(f64) -> f64) -> TextPosition {
        let line = &self.lines[line];
        let mut best = TextPosition {
            offset: line.start,
            affinity: TextAffinity::Downstream,
        };
        let mut distance = f64::INFINITY;
        for cluster in &self.graphemes[line.first..line.end] {
            let candidates = [
                (
                    cluster.bytes.start,
                    cluster.edges[0],
                    TextAffinity::Downstream,
                ),
                (cluster.bytes.end, cluster.edges[1], TextAffinity::Upstream),
            ];
            for (offset, x, affinity) in
                candidates
                    .into_iter()
                    .take(if cluster.newline { 1 } else { 2 })
            {
                let next = score(x);
                if next < distance || (next == distance && affinity == TextAffinity::Downstream) {
                    best = TextPosition { offset, affinity };
                    distance = next;
                }
            }
        }
        best
    }

    fn caret_edge(&self, position: TextPosition) -> (usize, f64) {
        let offset = position.offset.min(self.bytes);
        let next = self
            .graphemes
            .partition_point(|cluster| cluster.bytes.end <= offset);
        let before = next
            .checked_sub(1)
            .and_then(|index| self.graphemes.get(index));
        let after = self.graphemes.get(next);
        if let Some(cluster) = after.filter(|cluster| cluster.bytes.start < offset) {
            // An IME's provisional string can join an adjacent grapheme.
            let edge = usize::from(position.affinity == TextAffinity::Downstream);
            return (cluster.line, cluster.edges[edge]);
        }
        if position.affinity == TextAffinity::Upstream
            && let Some(before) = before
        {
            return (before.line, before.edges[1]);
        }
        if let Some(after) = after {
            return (after.line, after.edges[0]);
        }
        let line = self.lines.len() - 1;
        if let Some(before) = before.filter(|cluster| cluster.line == line) {
            return (line, before.edges[1]);
        }
        (line, self.lines[line].left)
    }

    pub(crate) fn caret(&self, position: TextPosition) -> [[f64; 2]; 2] {
        let (line, x) = self.caret_edge(position);
        let line = &self.lines[line];
        [[x, line.top], [x, line.bottom]]
    }

    pub(crate) fn vertical(&self, position: TextPosition, down: bool) -> TextPosition {
        let (line, x) = self.caret_edge(position);
        let to = if down {
            line + 1
        } else if let Some(previous) = line.checked_sub(1) {
            previous
        } else {
            return position;
        };
        if to < self.lines.len() {
            self.position_on_line(to, |edge| (edge - x).abs())
        } else {
            position
        }
    }

    pub(crate) fn line_edge(&self, position: TextPosition, end: bool) -> TextPosition {
        let (line, _) = self.caret_edge(position);
        self.position_on_line(line, |x| if end { -x } else { x })
    }

    pub(crate) fn selection(&self, range: Range<usize>) -> Vec<[f64; 4]> {
        if range.is_empty() {
            return Vec::new();
        }
        let first = self
            .graphemes
            .partition_point(|cluster| cluster.bytes.end <= range.start);
        let last = self
            .graphemes
            .partition_point(|cluster| cluster.bytes.start < range.end);
        let mut rects: Vec<_> = self.graphemes[first..last]
            .iter()
            .map(|cluster| {
                let line = &self.lines[cluster.line];
                let [lead, trail] = cluster.edges;
                let left = lead.min(trail);
                let mut right = lead.max(trail);
                if (right - left).abs() < f64::EPSILON {
                    right += self.empty_selection_width;
                }
                [left, line.top, right, line.bottom]
            })
            .collect();
        let last_line = self.lines.last().unwrap();
        if range.end == self.bytes
            && last_line.first == last_line.end
            && self.graphemes.last().is_some_and(|cluster| cluster.newline)
        {
            rects.push([
                last_line.left,
                last_line.top,
                last_line.left + self.empty_selection_width,
                last_line.bottom,
            ]);
        }
        rects.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
        let mut merged: Vec<[f64; 4]> = Vec::new();
        for [left, top, right, bottom] in rects {
            if let Some(previous) = merged.last_mut()
                && previous[1] == top
                && left <= previous[2] + 0.01
            {
                previous[2] = previous[2].max(right);
            } else {
                merged.push([left, top, right, bottom]);
            }
        }
        merged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(text: &str, width: u32) -> Result<(EditLayout, ShapedLabel)> {
        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/fonts/N4GridSans.generated.ttf");
        EditLayout::prepare(text, &font, super::super::load_face(&font)?, 32, width)
    }

    #[test]
    fn caret_affinity_retains_both_sides_of_a_wrap() -> Result<()> {
        let (edit, _) = layout("AB CD EF", 75)?;
        let second = edit.lines[1].start;
        let upstream = edit.caret(TextPosition {
            offset: second,
            affinity: TextAffinity::Upstream,
        });
        let downstream = edit.caret(TextPosition {
            offset: second,
            affinity: TextAffinity::Downstream,
        });
        assert!(upstream[0][1] < downstream[0][1]);
        assert_eq!(
            edit.position_at([
                downstream[0][0],
                (downstream[0][1] + downstream[1][1]) * 0.5
            ]),
            TextPosition {
                offset: second,
                affinity: TextAffinity::Downstream
            }
        );
        Ok(())
    }

    #[test]
    fn mixed_direction_caret_uses_the_shaped_edges() -> Result<()> {
        let text = "A אבג Z";
        let (edit, _) = layout(text, 600)?;
        let rtl_start = text.find('א').unwrap();
        let upstream = edit.caret(TextPosition {
            offset: rtl_start,
            affinity: TextAffinity::Upstream,
        });
        let downstream = edit.caret(TextPosition {
            offset: rtl_start,
            affinity: TextAffinity::Downstream,
        });
        assert!(upstream[0][0] < downstream[0][0]);
        let boxes = edit.selection(0..rtl_start + 'א'.len_utf8());
        assert_eq!(boxes.len(), 2, "a logical range can be visually disjoint");
        Ok(())
    }

    #[test]
    fn word_and_line_ranges_follow_painted_clusters_and_wraps() -> Result<()> {
        let text = "AB CD EF\n한글";
        let (edit, _) = layout(text, 75)?;
        let cluster = &edit.graphemes[1];
        let line = &edit.lines[cluster.line];
        let near_trailing_edge = cluster.edges[0] * 0.1 + cluster.edges[1] * 0.9;
        assert_eq!(edit.word_at([near_trailing_edge, line.top + 1.]), 0..2);
        assert_eq!(
            edit.line_at([near_trailing_edge, line.top + 1.]),
            0..edit.lines[1].start
        );
        let hangul = text.find('한').unwrap();
        let cluster = edit
            .graphemes
            .iter()
            .find(|cluster| cluster.bytes.start == hangul)
            .unwrap();
        let line = &edit.lines[cluster.line];
        let middle = (cluster.edges[0] + cluster.edges[1]) * 0.5;
        assert_eq!(edit.word_at([middle, line.top + 1.]), hangul..text.len());
        assert_eq!(edit.line_at([middle, line.top + 1.]), hangul..text.len());
        let prior = &edit.lines[cluster.line - 1];
        assert_eq!(edit.line_at([0., prior.top + 1.]).end, hangul);
        Ok(())
    }

    #[test]
    fn blank_and_trailing_lines_have_visible_carets_and_selection() -> Result<()> {
        let (empty, _) = layout("", 600)?;
        let caret = empty.caret(TextPosition::default());
        assert!(caret[0][1] < caret[1][1]);
        let (edit, _) = layout("A\n\n", 600)?;
        let trailing = edit.caret(TextPosition {
            offset: 3,
            affinity: TextAffinity::Downstream,
        });
        assert!(trailing[0][1] > caret[0][1]);
        assert_eq!(edit.position_at([40., trailing[0][1] + 0.5]).offset, 3);
        assert_eq!(edit.word_at([40., trailing[0][1] + 0.5]), 3..3);
        assert_eq!(edit.line_at([40., trailing[0][1] + 0.5]), 3..3);
        let selected = edit.selection(0..3);
        assert_eq!(selected.len(), 3);
        assert!(
            selected
                .iter()
                .all(|rect| rect[0] < rect[2] && rect[1] < rect[3])
        );
        Ok(())
    }

    #[test]
    fn provisional_cjk_missing_glyphs_leave_a_usable_layout() -> Result<()> {
        let (edit, _) = layout("A한字", 600)?;
        assert_eq!(edit.position_at([1000., 10.]).offset, "A한字".len());
        assert!(
            edit.selection(1.."A한字".len())
                .iter()
                .any(|rect| rect[2] > rect[0])
        );
        Ok(())
    }
}
