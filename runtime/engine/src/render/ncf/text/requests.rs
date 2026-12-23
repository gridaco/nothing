//! Which fonts a text asks for.
use super::super::{Element, fonts::FontEnvironment};
use crate::font_report::{FontReportBuilder, FontUse};
use anyhow::{Context, Result};
use nothing_format::ncf::{self, NcfDocument, Sample, UnqualifiedAttributes};
use std::{collections::BTreeSet, path::Path as FilePath};
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn font_request(
    sample: Sample<'_>,
    path: &FilePath,
    node: Element<'_, '_>,
    inherited_family: &str,
    inherited_weight: u16,
) -> Result<(String, u16)> {
    let family = sample.string(node, "font-family", inherited_family)?;
    let weight = sample.string(node, "font-weight", &inherited_weight.to_string())?;
    let weight = weight
        .parse::<u16>()
        .ok()
        .filter(|n| (1..=1000).contains(n))
        .with_context(|| {
            format!(
                "{}: font-weight must be an integer from 1 to 1000",
                ncf::location(path, node)
            )
        })?;
    Ok((family, weight))
}

pub(in crate::render::ncf) fn collect_missing_fonts(
    document: &NcfDocument,
    root: Element<'_, '_>,
    sample: Sample<'_>,
    fonts: &FontEnvironment,
    report: &mut FontReportBuilder,
) -> Result<()> {
    let mut inventory = FontInventory {
        path: document.path(),
        sample,
        fonts,
        report,
    };
    for text in root.descendants().filter(|node| node.has_tag_name("text")) {
        inventory.collect(text)?;
    }
    Ok(())
}

/// Discrete text tracks use authored family, weight and copy values. The
/// inventory covers any overlap of independently repeated style tracks.
pub(in crate::render::ncf) fn prepare_font_inputs(
    path: &FilePath,
    text: Element<'_, '_>,
    fonts: &FontEnvironment,
) -> Result<()> {
    let mut families = BTreeSet::from([text.unqualified_attribute("font-family").unwrap_or("")]);
    let mut weights = BTreeSet::from([text
        .unqualified_attribute("font-weight")
        .unwrap_or("400")
        .parse::<u16>()?]);
    let mut copy = BTreeSet::from([" "]);
    for node in text.descendants() {
        if node.is_text() {
            copy.extend(node.text());
        }
        families.extend(node.unqualified_attribute("font-family"));
        weights.extend(
            node.unqualified_attribute("font-weight")
                .and_then(|value| value.parse::<u16>().ok()),
        );
        if node.has_tag_name("key")
            && let Some(value) = node.unqualified_attribute("value")
        {
            match node
                .parent_element()
                .and_then(|track| track.unqualified_attribute("attributeName"))
            {
                Some("font-family") => {
                    families.insert(value);
                }
                Some("font-weight") => {
                    weights.insert(value.parse()?);
                }
                Some("value") => {
                    copy.insert(value);
                }
                _ => {}
            }
        }
    }
    // Adjacent character data and spans can meet inside one grapheme cluster.
    let literal = text
        .descendants()
        .filter(|node| node.is_text())
        .filter_map(|node| node.text())
        .collect::<String>();
    copy.insert(&literal);
    let clusters: BTreeSet<_> = copy
        .into_iter()
        .flat_map(|value| value.graphemes(true))
        .filter(|cluster| !cluster.contains(['\n', '\r']))
        .collect();
    for family in families {
        for &weight in &weights {
            let (primary, _) = fonts.primary(path, text, family, weight)?;
            let face = primary.face();
            for &cluster in &clusters {
                if cluster.chars().any(|ch| face.glyph_index(ch).is_none()) {
                    fonts.prepare_fallbacks(family, weight, cluster);
                }
            }
        }
    }
    Ok(())
}

struct FontInventory<'a, 'r> {
    path: &'a FilePath,
    sample: Sample<'a>,
    fonts: &'a FontEnvironment,
    report: &'r mut FontReportBuilder,
}

impl FontInventory<'_, '_> {
    fn collect(&mut self, text: Element<'_, '_>) -> Result<()> {
        let mut stack = vec![(text.children(), self.request(text, "", 400)?)];
        while let Some((children, (family, weight))) = stack.last_mut() {
            let Some(child) = children.next() else {
                stack.pop();
                continue;
            };
            if child.has_tag_name("span") {
                let request = self.request(child, family, *weight)?;
                stack.push((child.children(), request));
            } else if child.has_tag_name("animate")
                && child.unqualified_attribute("attributeName") == Some("font-family")
            {
                for key in child.children().filter(|key| key.has_tag_name("key")) {
                    let family = key.unqualified_attribute("value").with_context(|| {
                        format!(
                            "{}: missing font-family key value",
                            ncf::location(self.path, key)
                        )
                    })?;
                    if !self.fonts.has_family(family) {
                        self.record(key, family, None, None);
                    }
                }
            }
        }
        Ok(())
    }

    fn request(
        &mut self,
        node: Element<'_, '_>,
        inherited_family: &str,
        inherited_weight: u16,
    ) -> Result<(String, u16)> {
        let (family, weight) = font_request(
            self.sample,
            self.path,
            node,
            inherited_family,
            inherited_weight,
        )?;
        if node.has_tag_name("text")
            || node.has_unqualified_attribute("font-family")
            || node.has_unqualified_attribute("font-weight")
        {
            let (face, substituted) = self.fonts.primary(self.path, node, &family, weight)?;
            if substituted {
                self.record(node, &family, Some(weight), Some(&face.family));
            }
        }
        Ok((family, weight))
    }

    fn record(
        &mut self,
        node: Element<'_, '_>,
        family: &str,
        weight: Option<u16>,
        substitute: Option<&str>,
    ) {
        let position = node.document().text_pos_at(node.range().start);
        self.report.record(
            family,
            FontUse {
                file: self.path.to_owned(),
                line: position.row,
                column: position.col,
                element: node.tag_name().name().to_owned(),
                weight,
                substitute: substitute.map(str::to_owned),
            },
        );
    }
}
