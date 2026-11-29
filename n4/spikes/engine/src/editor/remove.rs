//! Taking clips and layers out of a film.
//!
//! One command removes everything named as one edit. A clip leaves its index.
//! A layer leaves its artwork file, in every use of that artwork. Whether the
//! film closes up behind a shot, and whether what is attached to a shot goes
//! with it, is the request's choice: Final Cut Pro closes up and takes both on
//! Delete, and Premiere and Resolve leave a gap and touch nothing else.
use super::{Draft, EditResult, EditorError, EditorSession, LayerRef, Target, under};
use crate::project::{Drafts, artwork, remove_rows};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

fn refused(message: impl Into<String>) -> EditorError {
    EditorError::new("notRemovable", message)
}

impl EditorSession {
    /// The artwork file a layer is written in, by the definition its use places.
    fn artwork_of(&self, layer: &LayerRef) -> Result<(String, PathBuf), EditorError> {
        let document = &self.viewer.snapshot.document;
        let key = self
            .inspection()
            .placement(&layer.occurrence)
            .and_then(|placement| placement.definition.clone());
        key.and_then(|key| {
            let file = document.detail_source(&key)?;
            (file.extension()? == "xml").then(|| (key, file.to_path_buf()))
        })
        .ok_or_else(|| refused("the layer is not written in an artwork file"))
    }

    /// Remove `targets`, or the selection, as one edit. Nothing is selected afterwards.
    pub(super) fn remove(
        &mut self,
        targets: Option<Vec<Target>>,
        close: bool,
        attached: bool,
    ) -> Result<EditResult, EditorError> {
        let targets = targets.unwrap_or_else(|| self.selections.clone());
        if targets.is_empty() {
            return Ok(self.result(None));
        }
        if !targets.iter().all(|target| self.valid_target(target)) {
            return Err(EditorError::new("invalidTarget", "unknown target"));
        }
        let mut files = Drafts::clone(&self.working);
        // The rows to take out, by the index each is written in: the file, the
        // row's address there, and the uses of the composition that holds it.
        let mut rows: BTreeMap<PathBuf, (Vec<String>, Vec<String>)> = BTreeMap::new();
        let mut clip = |session: &Self, occurrence: &str| {
            let site = session.row_site(occurrence);
            let (listed, uses) = rows.entry(site.file).or_default();
            if !listed.contains(&site.row) {
                listed.push(site.row);
            }
            *uses = site.uses;
        };
        // The layers to cut, by the artwork file each is written in.
        let mut layers: BTreeMap<PathBuf, (String, BTreeSet<Vec<usize>>, Vec<String>)> =
            BTreeMap::new();
        for target in &targets {
            match target {
                Target::Placement { occurrence } => clip(self, occurrence),
                Target::Layer { layer } => {
                    let (key, file) = self.artwork_of(layer)?;
                    let entry = layers.entry(file).or_insert((key, BTreeSet::new(), vec![]));
                    entry.1.insert(layer.layers.clone());
                    entry.2.push(layer.occurrence.clone());
                }
                Target::Track { .. } => {
                    return Err(refused("a track is switched off, not removed"));
                }
            }
        }
        for (file, (key, paths, occurrences)) in &layers {
            let Some(bytes) = self.working.get(file) else {
                return Err(refused("the artwork file is not part of the edit"));
            };
            let mut text = bytes.to_vec();
            // Later siblings first, and a child before its group, so every path still holds.
            for path in paths.iter().rev() {
                // A layer inside a group that is also named has gone with the group.
                let inside =
                    |other: &&Vec<usize>| path.len() > other.len() && path.starts_with(other);
                if paths.iter().any(|other| inside(&other)) {
                    continue;
                }
                text = artwork::remove_layer(&text, path).map_err(EditorError::operation)?;
            }
            // An overlay that held only what was removed would be a clip that
            // shows nothing. Where one row places it, the row goes instead.
            let emptied = artwork::layer_count(&text).map_err(EditorError::operation)? == 0
                && !artwork::is_shot(&text).map_err(EditorError::operation)?;
            let uses = self.inspection().uses(key);
            let once = uses.len() == 1 && uses[0].path == occurrences[0];
            if emptied && once {
                clip(self, &occurrences[0]);
            } else {
                files.insert(file.clone(), text.into());
            }
        }
        let mut renamed = Vec::new();
        let mut gone: Vec<String> = Vec::new();
        for (file, (listed, uses)) in &rows {
            let Some(index) = self.working.get(file) else {
                return Err(refused("the index is not part of the edit"));
            };
            let listed: Vec<&str> = listed.iter().map(String::as_str).collect();
            let edit =
                remove_rows(index, &listed, close, attached).map_err(EditorError::operation)?;
            for holder in uses {
                gone.extend(edit.removed.iter().map(|row| under(holder, row)));
                let moved = edit.renamed.iter();
                renamed.extend(moved.map(|(from, to)| (under(holder, from), under(holder, to))));
            }
            files.insert(file.clone(), edit.bytes.into());
        }
        // An artwork file the edit created and never saved leaves with its last row.
        let inspection = self.inspection();
        let document = &self.viewer.snapshot.document;
        let within = |path: &str| {
            gone.iter()
                .any(|row| path == row || path.starts_with(&format!("{row}/")))
        };
        for row in &gone {
            let key = inspection
                .placement(row)
                .and_then(|placement| placement.definition.as_deref());
            let Some((key, file)) = key.and_then(|key| Some((key, document.detail_source(key)?)))
            else {
                continue;
            };
            let unused = inspection.uses(key).iter().all(|use_| within(&use_.path));
            if unused && !self.saved.contains_key(file) {
                files.remove(file);
            }
        }
        let draft: Draft = Arc::new(files);
        if draft == self.working {
            return Ok(self.result(None));
        }
        let previous = Arc::clone(&self.working);
        let selected = std::mem::take(&mut self.selections);
        let transition = match self.install_move(draft, &renamed) {
            Ok(transition) => transition,
            Err(error) => {
                self.selections = selected;
                return Err(error);
            }
        };
        self.undo.push(previous);
        self.redo.clear();
        Ok(self.result(Some(transition)))
    }
}
