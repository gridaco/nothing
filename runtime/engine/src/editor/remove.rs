//! Taking clips and layers out of a film.
//!
//! One command removes everything named as one edit. A clip leaves its index.
//! A layer leaves its artwork file, in every use of that artwork. Whether the
//! film closes up behind a shot, and whether what is attached to a shot goes
//! with it, is the request's choice: Final Cut Pro closes up and takes both on
//! Delete, and Premiere and Resolve leave a gap and touch nothing else.
use super::{Draft, EditResult, EditorError, EditorSession, Target, under};
use crate::project::{Drafts, remove_rows};
use anyhow::Context;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

fn refused(message: impl Into<String>) -> EditorError {
    EditorError::new("notRemovable", message)
}

impl EditorSession {
    /// Remove `targets`, or the selection, as one edit. Nothing is selected afterwards.
    pub(super) fn remove(
        &mut self,
        targets: Option<Vec<Target>>,
        close: bool,
        attached: bool,
    ) -> Result<EditResult, EditorError> {
        let (previous, selection) = self.edit_baseline();
        let targets = targets.unwrap_or_else(|| self.selections.clone());
        if targets.is_empty() {
            return Ok(self.result(None));
        }
        if !targets.iter().all(|target| self.valid_target(target)) {
            return Err(EditorError::new("invalidTarget", "unknown target"));
        }
        let mut files = Drafts::clone(&self.working);
        let marker_only = targets
            .iter()
            .all(|target| matches!(target, Target::Marker { .. }));
        let mut marker_edits = Vec::new();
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
        let mut layers = BTreeMap::<String, Vec<Vec<usize>>>::new();
        for target in &targets {
            match target {
                Target::Placement { occurrence } => {
                    if self
                        .inspection()
                        .placement(occurrence)
                        .and_then(|placement| placement.row_line)
                        .is_none()
                    {
                        return Err(refused("only an authored timeline row can be removed here"));
                    }
                    clip(self, occurrence);
                }
                Target::Layer { layer } => {
                    let key = self
                        .inspection()
                        .placement(&layer.occurrence)
                        .and_then(|placement| placement.definition.as_ref())
                        .ok_or_else(|| refused("this layer has no scene source"))?;
                    layers
                        .entry(key.clone())
                        .or_default()
                        .push(layer.layers.clone());
                }
                Target::Track { .. } => {
                    return Err(refused("a track is switched off, not removed"));
                }
                Target::Marker { file, id } => {
                    let path = crate::project::normalize(&self.root().join(file));
                    let bytes = files
                        .get(&path)
                        .context("the marker timeline is not open")
                        .map_err(EditorError::operation)?;
                    let edited = nothing_format::index::edit_marker(bytes, id, None, None)
                        .map_err(EditorError::operation)?;
                    if marker_only {
                        marker_edits.push(
                            super::markers::MarkerEdit::capture(path.clone(), id, bytes, &edited)
                                .map_err(EditorError::operation)?,
                        );
                    }
                    files.insert(path, edited.into());
                }
            }
        }
        let document = &self.viewer.snapshot.document;
        for (key, paths) in layers {
            let scene = document
                .ncf_source(&key)
                .ok_or_else(|| refused("this layer has no scene source"))?;
            let edited = scene
                .remove_elements(&paths)
                .map_err(EditorError::operation)?;
            files.insert(scene.path().to_owned(), edited.source().as_bytes().into());
        }
        let mut renamed = Vec::new();
        let mut gone: Vec<String> = Vec::new();
        for (file, (listed, uses)) in &rows {
            let Some(index) = files.get(file) else {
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
        if marker_only {
            let change = self.install_marker_metadata(draft)?;
            self.change_selection(vec![]);
            self.remember_markers(previous, selection, marker_edits);
            return Ok(self.result_with_change(None, change));
        }
        let selected = std::mem::take(&mut self.selections);
        let transition = match self.install_move(draft, &renamed) {
            Ok(transition) => transition,
            Err(error) => {
                self.selections = selected;
                return Err(error);
            }
        };
        self.remember(previous, selection);
        Ok(self.result(Some(transition)))
    }
}
