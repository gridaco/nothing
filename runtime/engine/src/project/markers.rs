//! Apply marker-only changes to resolved timeline ownership without loading media.
use super::{AuthoringDocument, Drafts, INDEX, relative};
use crate::inspect::{Layout, Placement};
use anyhow::{Context, Result, ensure};
use nothing_format::index::{
    Marker, lines, placements, read_header, read_markers, take_track_directives,
};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

struct MarkerPatch {
    ruler: Vec<Marker>,
    rows: HashMap<usize, (usize, Vec<Marker>)>,
}

pub(crate) struct MarkerDocument(AuthoringDocument);

impl MarkerDocument {
    pub(crate) fn into_document(self) -> AuthoringDocument {
        self.0
    }
}

fn read_rows(source: &str) -> Result<Vec<usize>> {
    let (_, _, code) = read_header(source)?;
    let mut code = code.peekable();
    take_track_directives(&mut code)?;
    Ok(placements(code)?
        .0
        .into_iter()
        .map(|place| place.row.line)
        .collect())
}

impl MarkerPatch {
    fn read(before: &[u8], after: &[u8]) -> Result<Self> {
        let before = std::str::from_utf8(before)?;
        let after = std::str::from_utf8(after)?;
        ensure!(
            before.split_inclusive('\n').next() == after.split_inclusive('\n').next(),
            "a marker edit changed the first line of the timeline"
        );
        let content = |source| {
            lines(source)
                .filter(|line| !line.is_marker())
                .map(|line| line.code)
        };
        ensure!(
            content(before).eq(content(after)),
            "a marker edit changed timeline contents"
        );
        let old = read_rows(before)?;
        let new = read_rows(after)?;
        ensure!(
            old.len() == new.len(),
            "a marker edit changed placement count"
        );
        let mut ruler = vec![];
        let mut attached = HashMap::<usize, Vec<Marker>>::new();
        for site in read_markers(after)? {
            if let Some(line) = site.placement_line {
                attached.entry(line).or_default().push(site.marker);
            } else {
                ruler.push(site.marker);
            }
        }
        let rows = old
            .into_iter()
            .zip(new)
            .map(|(old, new)| (old, (new, attached.remove(&new).unwrap_or_default())))
            .collect();
        Ok(Self { ruler, rows })
    }

    fn apply_row(&self, row: &mut Placement) -> Result<()> {
        if let Some(old) = row.row_line {
            let (line, markers) = self
                .rows
                .get(&old)
                .context("marker owner changed during edit")?;
            row.row_line = Some(*line);
            row.markers.clone_from(markers);
        }
        Ok(())
    }
}

impl AuthoringDocument {
    pub(crate) fn with_timeline_markers(
        &self,
        entry: &Path,
        before: &Drafts,
        after: &Drafts,
    ) -> Result<MarkerDocument> {
        ensure!(
            before.keys().eq(after.keys()),
            "a marker edit added or removed a file"
        );
        let root = entry.parent().context("missing timeline folder")?;
        // Empty key denotes the opened timeline, as in the occurrence tree.
        let mut patches = BTreeMap::new();
        for (file, old) in before {
            let new = &after[file];
            if old == new {
                continue;
            }
            let key = if file == entry {
                String::new()
            } else {
                ensure!(
                    file.file_name().is_some_and(|name| name == INDEX),
                    "not a timeline index"
                );
                let key = relative(root, file.parent().context("missing timeline folder")?);
                ensure!(
                    self.composition_index(&key) == Some(file.as_path()),
                    "not an open timeline"
                );
                key
            };
            patches.insert(
                key,
                MarkerPatch::read(old, new).with_context(|| file.display().to_string())?,
            );
        }
        let mut document = self.clone();
        let Layout {
            markers,
            placements,
            ..
        } = &mut document.layout;
        if let Some(patch) = patches.get("") {
            markers.clone_from(&patch.ruler);
        }
        for (key, composition) in &mut document.compositions {
            if let Some(patch) = patches.get(key) {
                composition.markers.clone_from(&patch.ruler);
                for row in &mut composition.rows {
                    patch.apply_row(row)?;
                }
            }
        }
        fn visit(
            rows: &mut [Placement],
            scope: &str,
            patches: &BTreeMap<String, MarkerPatch>,
            compositions: &BTreeMap<String, super::CompositionFile>,
        ) -> Result<()> {
            for row in rows {
                if let Some(patch) = patches.get(scope) {
                    patch.apply_row(row)?;
                }
                if let Some(child) = row
                    .definition
                    .as_deref()
                    .filter(|key| compositions.contains_key(*key))
                {
                    visit(&mut row.children, child, patches, compositions)?;
                }
            }
            Ok(())
        }
        visit(placements, "", &patches, &document.compositions)?;
        Ok(MarkerDocument(document))
    }
}
