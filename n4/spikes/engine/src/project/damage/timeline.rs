use super::{compare_cuts, merge_ranges, same_shot_artwork};
use crate::{
    AuthoringDocument, Project,
    inspect::{Inspection, Layout, Placement},
    project_watch::InputOwner,
};
use anyhow::Result;
use serde::Serialize;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

/// A path in the accepted inspection and half-open intervals in project time.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OccurrenceRanges {
    pub path: String,
    pub ranges: Vec<[u32; 2]>,
}

/// With a known transition, an omitted path that survives in both inspections is
/// clean. Occurrences identify authored edits; thumbnails identify affected samples.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TimelineChange {
    Known {
        occurrences: Vec<OccurrenceRanges>,
        thumbnails: Vec<OccurrenceRanges>,
    },
    Unknown,
}

impl TimelineChange {
    /// Known transitions certify the sample only if its occurrence survives.
    /// The evaluator returns Unknown whenever it cannot match the two layouts.
    pub fn preserves_thumbnail(&self, path: &str, frame: u32) -> bool {
        let Self::Known { thumbnails, .. } = self else {
            return false;
        };
        match thumbnails.binary_search_by_key(&path, |record| record.path.as_str()) {
            Ok(i) => !thumbnails[i]
                .ranges
                .iter()
                .any(|span| (span[0]..span[1]).contains(&frame)),
            Err(_) => true,
        }
    }
}

type RangesByPath = BTreeMap<String, Vec<[u32; 2]>>;

fn placements(doc: &AuthoringDocument) -> Result<Cow<'_, [Placement]>> {
    match &doc.layout {
        Layout::Film { placements, .. } => Ok(Cow::Borrowed(placements)),
        Layout::Single(file) => Ok(Cow::Owned(
            Inspection::single(&doc.project, file)?.placements,
        )),
    }
}

pub(super) fn compare(
    old: &AuthoringDocument,
    new: &AuthoringDocument,
    resources: &BTreeSet<InputOwner>,
) -> Result<TimelineChange> {
    let a = &old.project;
    let b = &new.project;
    if a.size != b.size
        || a.exposure != b.exposure
        || a.graphics != b.graphics
        || a.title != b.title
        || resources.contains(&InputOwner::ProjectPicture)
    {
        return Ok(TimelineChange::Unknown);
    }
    let mut changes = Changes {
        old: a,
        new: b,
        resources,
        occurrences: BTreeMap::new(),
        thumbnails: BTreeMap::new(),
        reindexed: false,
    };
    if !changes.visit(&placements(old)?, &placements(new)?, false) {
        return Ok(TimelineChange::Unknown);
    }
    // Changed files are attributed by position. After a reorder a position
    // names another placement, so a changed file can no longer be placed.
    if changes.reindexed && !resources.is_empty() {
        return Ok(TimelineChange::Unknown);
    }
    Ok(TimelineChange::Known {
        occurrences: records(changes.occurrences),
        thumbnails: records(changes.thumbnails),
    })
}

fn records(map: RangesByPath) -> Vec<OccurrenceRanges> {
    map.into_iter()
        .map(|(path, mut ranges)| {
            merge_ranges(&mut ranges);
            OccurrenceRanges { path, ranges }
        })
        .collect()
}

/// The same overlay or sound placement at another start in the same scope.
fn slid(a: &Placement, b: &Placement) -> bool {
    let scope = |p: &Placement| p.path.rsplit_once('/').map(|(parent, _)| parent.to_owned());
    matches!(b.track.as_str(), "V2" | "A1")
        && a.name == b.name
        && a.local != b.local
        && a.local[1] - a.local[0] == b.local[1] - b.local[0]
        && a.children.is_empty()
        && b.children.is_empty()
        && scope(a) == scope(b)
}

/// The same overlay or sound placement with another end.
fn trimmed(a: &Placement, b: &Placement) -> bool {
    matches!(b.track.as_str(), "V2" | "A1")
        && a.path == b.path
        && a.local[1] != b.local[1]
        && a.children.is_empty()
        && b.children.is_empty()
}

/// Pair the shots of a scope across a reorder. A shot that kept its place is
/// itself. The others pair up in order by detail and length.
fn match_shots<'a, 'b>(
    old: &[&'a Placement],
    new: &[&'b Placement],
) -> Option<Vec<(&'a Placement, &'b Placement)>> {
    let mut free: Vec<Option<&Placement>> = old.iter().copied().map(Some).collect();
    let mut take = |same: &dyn Fn(&Placement) -> bool| {
        free.iter_mut()
            .find(|a| a.is_some_and(same))
            .and_then(Option::take)
    };
    let mut pairs: Vec<_> = new
        .iter()
        .map(|b| take(&|a| a.name == b.name && a.local == b.local))
        .collect();
    for (pair, b) in pairs.iter_mut().zip(new) {
        if pair.is_none() {
            let length = b.local[1] - b.local[0];
            *pair = Some(take(&|a| {
                a.name == b.name && a.local[1] - a.local[0] == length
            })?);
        }
    }
    Some(
        pairs
            .into_iter()
            .flatten()
            .zip(new.iter().copied())
            .collect(),
    )
}

struct Changes<'a> {
    old: &'a Project,
    new: &'a Project,
    resources: &'a BTreeSet<InputOwner>,
    occurrences: RangesByPath,
    thumbnails: RangesByPath,
    /// A placement kept its content under another position in the project.
    reindexed: bool,
}

impl Changes<'_> {
    /// `moved` holds below a shot that changed its place, where every address is new.
    fn visit(&mut self, old: &[Placement], new: &[Placement], moved: bool) -> bool {
        // CAM rows can move while their owning V1 retains its identity. The shot
        // comparison below can then report precisely where camera selection differs.
        // Match each lane on its own. A slide keeps the order of its lane and
        // may carry its row past rows of the others.
        let tracks: BTreeSet<&str> = old
            .iter()
            .chain(new)
            .map(|p| p.track.as_str())
            .filter(|&track| track != "CAM")
            .collect();
        for track in tracks {
            let before: Vec<&Placement> = old.iter().filter(|p| p.track == track).collect();
            let after: Vec<&Placement> = new.iter().filter(|p| p.track == track).collect();
            if before.len() != after.len() {
                return false;
            }
            let pairs = if track == "V1" {
                match_shots(&before, &after)
            } else {
                Some(before.into_iter().zip(after).collect())
            };
            let Some(pairs) = pairs else {
                return false;
            };
            for (a, b) in pairs {
                // Within matched parents, the name and local interval are the address.
                let shifted = a.local != b.local;
                let trimmed = shifted && trimmed(a, b);
                let kind = |p: &Placement| p.owner.as_ref().map(std::mem::discriminant);
                if a.name != b.name
                    || a.definition != b.definition
                    || kind(a) != kind(b)
                    || shifted && (moved || track != "V1" && !trimmed && !slid(a, b))
                {
                    return false;
                }
                // A use of a composition that shows another window of it. The rows
                // inside keep their addresses and show other frames.
                let rewindowed = !shifted && a.owner.is_none() && a.inpoint != b.inpoint;
                // A row inside a use keeps its film frames unless the use moved or
                // shows another window. Anything else is not understood here.
                if !shifted && !moved && !rewindowed && a.project != b.project {
                    return false;
                }
                self.reindexed |= a.owner != b.owner;
                self.compare_placement(a, b);
                if rewindowed {
                    self.occurrences
                        .entry(b.path.clone())
                        .or_default()
                        .push(b.project);
                    self.add_thumbnail_ranges(&b.path, &[b.project]);
                }
                if trimmed {
                    self.occurrences
                        .entry(b.path.clone())
                        .or_default()
                        .push(b.project);
                    if track != "A1" {
                        // The samples it keeps are the same. Only a longer overlay has
                        // new ones, and each ancestor composite changes over the tail.
                        let [before, after] = [a.project[1], b.project[1]];
                        if after > before {
                            self.thumbnails
                                .entry(b.path.clone())
                                .or_default()
                                .push([before, after]);
                        }
                        if let Some((parent, _)) = b.path.rsplit_once('/') {
                            let tail = [before.min(after), before.max(after)];
                            self.add_thumbnail_ranges(parent, &[tail]);
                        }
                    }
                } else if shifted {
                    self.occurrences
                        .entry(b.path.clone())
                        .or_default()
                        .push(b.project);
                    if track != "A1" {
                        // Its samples are new at this address. Each ancestor
                        // composite changes where the placement was and where it is.
                        self.add_thumbnail_ranges(&b.path, &[b.project]);
                        if let Some((parent, _)) = b.path.rsplit_once('/') {
                            self.add_thumbnail_ranges(parent, &[a.project]);
                        }
                    }
                } else if moved && track != "A1" {
                    self.thumbnails
                        .entry(b.path.clone())
                        .or_default()
                        .push(b.project);
                }
                if !self.visit(&a.children, &b.children, moved || shifted || rewindowed) {
                    return false;
                }
            }
        }
        true
    }

    fn compare_placement(&mut self, a: &Placement, b: &Placement) {
        let mut authored = Vec::new();
        let mut thumbnail = Vec::new();
        // A reorder gives a placement another position in the project's lists.
        match (a.owner, b.owner) {
            (Some(InputOwner::Shot(former)), Some(owner @ InputOwner::Shot(index))) => {
                let before = &self.old.shots[former];
                let after = &self.new.shots[index];
                if self.resources.contains(&owner) || !same_shot_artwork(before, after) {
                    authored.push(b.project);
                } else if before.camera_cuts != after.camera_cuts {
                    compare_cuts(before, after, b.project[0], &mut authored);
                }
                thumbnail.extend_from_slice(&authored);
                // Until the OpenUSD resolver can supply all transitive dependencies,
                // its sampled image remains uncertain even on a manual reopen.
                if crate::camera::contains_scene3d(&after.graphics) {
                    thumbnail.push(b.project);
                }
                if before.name != after.name {
                    authored.push(b.project);
                }
            }
            (Some(InputOwner::Overlay(former)), Some(owner @ InputOwner::Overlay(index))) => {
                let before = &self.old.overlays[former];
                let after = &self.new.overlays[index];
                let artwork_changed = before.graphics != after.graphics
                    || before.inpoint != after.inpoint
                    || self.resources.contains(&owner);
                if artwork_changed || before.enabled != after.enabled {
                    authored.push(b.project);
                }
                if artwork_changed {
                    thumbnail.push(b.project);
                }
                if before.enabled != after.enabled
                    && let Some((parent, _)) = b.path.rsplit_once('/')
                {
                    // Visibility changes the composite of an ancestor. The
                    // placement's own tile still samples its artwork.
                    self.add_thumbnail_ranges(parent, &[b.project]);
                }
            }
            (Some(InputOwner::Audio(former)), Some(owner @ InputOwner::Audio(index))) => {
                if self.resources.contains(&owner)
                    || self.old.audio[former] != self.new.audio[index]
                {
                    authored.push(b.project);
                }
            }
            _ => {}
        }
        if a.name != b.name {
            authored.push(b.project);
        }
        if !authored.is_empty() {
            self.occurrences.insert(b.path.clone(), authored);
        }
        if !thumbnail.is_empty() {
            // ClipThumbnails renders a V1 together with its descendants. All
            // editorial ancestors in a film are V1 compositions. A sibling
            // overlay samples its own neutral-backed view and stays clean.
            self.add_thumbnail_ranges(&b.path, &thumbnail);
        }
    }

    fn add_thumbnail_ranges(&mut self, mut path: &str, ranges: &[[u32; 2]]) {
        loop {
            self.thumbnails
                .entry(path.into())
                .or_default()
                .extend_from_slice(ranges);
            match path.rsplit_once('/') {
                Some((parent, _)) => path = parent,
                None => break,
            }
        }
    }
}
