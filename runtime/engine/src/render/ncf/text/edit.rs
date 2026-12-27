//! What the editor asks about a text: where its caret and its selection stand.
mod layout;

pub(crate) use layout::{EditLayout, TextAffinity, TextPosition};

use super::{
    paragraph::positioned,
    shape::{Line, is_hard_break},
};
use crate::render::ncf::{Element, child, elements, moment::Moment};
use anyhow::Result;
use layout::{EditGrapheme, EditLine};
use nothing_format::ncf::UnqualifiedAttributes;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// Use the glyph clusters as a frame shows them to return source-byte editing
/// geometry. Tabs contribute four layout spaces and remain one editable unit.
pub(in crate::render::ncf) fn editor_layout(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    replacement: Option<&str>,
) -> Result<Option<(String, EditLayout)>> {
    if child(node, "span").is_some()
        || elements(node).any(|child| {
            child.has_tag_name("animate")
                && child.unqualified_attribute("attributeName") == Some("value")
        })
        || node
            .children()
            .filter(|child| child.is_text())
            .nth(1)
            .is_some()
    {
        return Ok(None);
    }
    let source = replacement.unwrap_or_else(|| {
        node.children()
            .find_map(|child| if child.is_text() { child.text() } else { None })
            .unwrap_or("")
    });
    let layout = positioned(ctx, node, false, replacement)?;
    let mut offset = 0;
    let expanded: Vec<_> = source
        .grapheme_indices(true)
        .map(|(start, grapheme)| {
            let width = grapheme.len() + 3 * grapheme.bytes().filter(|&c| c == b'\t').count();
            let range = offset..offset + width;
            offset += width;
            (
                start..start + grapheme.len(),
                range,
                grapheme.chars().all(is_hard_break),
            )
        })
        .collect();
    let mut remaining = expanded.as_slice();
    let lines: Vec<_> = layout
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let [left, baseline] = layout.line_origin(index, line.width);
            let count = remaining.partition_point(|(_, expanded, _)| expanded.start < line.next);
            let (graphemes, rest) = remaining.split_at(count);
            remaining = rest;
            let edges = line.edit_edges(graphemes.iter().map(|(_, expanded, _)| expanded));
            EditLine {
                start: graphemes
                    .first()
                    .map_or(source.len(), |(bytes, _, _)| bytes.start),
                left,
                top: baseline - layout.ascent,
                bottom: baseline + layout.descent,
                graphemes: graphemes
                    .iter()
                    .zip(edges)
                    .map(|((bytes, _, newline), x)| EditGrapheme {
                        bytes: bytes.clone(),
                        edges: [left + x[0], left + x[1]],
                        newline: *newline,
                    })
                    .collect(),
            }
        })
        .collect();
    let ([left, top], [right, bottom]) = (layout.bounds.min, layout.bounds.max);
    let bounds = [left, top, right, bottom];
    Ok(Some((
        source.to_owned(),
        EditLayout::from_visual_lines(source, bounds, layout.size * 0.3, lines),
    )))
}

impl Line {
    fn edit_edges<'a>(&self, ranges: impl Iterator<Item = &'a Range<usize>>) -> Vec<[f64; 2]> {
        let ranges: Vec<_> = ranges.collect();
        let mut edges = vec![[self.width; 2]; ranges.len()];
        let mut extents = vec![false; ranges.len()];
        let mut leading = 0.;
        let mut index = 0;
        while let Some(first) = self.glyphs.get(index) {
            let next = index
                + self.glyphs[index..].partition_point(|g| g.cluster.start == first.cluster.start);
            let trailing = self.glyphs[next - 1].advance_end;
            let begin = ranges.partition_point(|range| range.end <= first.cluster.start);
            let end = ranges.partition_point(|range| range.start < first.cluster.end);
            let [from, to] = if first.rtl {
                [trailing, leading]
            } else {
                [leading, trailing]
            };
            for (offset, r) in ranges[begin..end].iter().enumerate() {
                let at = begin + offset;
                let interpolate = |n| from + (to - from) * (n as f64 / (end - begin) as f64);
                if !extents[at] || r.start >= first.cluster.start {
                    edges[at][0] = interpolate(offset);
                }
                if !extents[at] || r.end <= first.cluster.end {
                    edges[at][1] = interpolate(offset + 1);
                }
                extents[at] = true;
            }
            leading = trailing;
            index = next;
        }
        let mut end = 0.;
        for (edge, has_extent) in edges.iter_mut().zip(extents) {
            if !has_extent {
                *edge = [end; 2];
            }
            end = edge[1];
        }
        edges
    }
}
