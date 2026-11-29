use super::{compare_cuts, merge_ranges, same_shot_artwork};
use crate::{
    AuthoringDocument, Project,
    inspect::{Inspection, Layout, Placement},
    project::Lane,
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

/// The placements a scope matches among themselves.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Picture,
    Overlay,
    Sound,
}

impl Kind {
    fn of(track: &str) -> Option<Self> {
        match crate::project::lane(track)? {
            Lane::Picture => Some(Self::Picture),
            Lane::Overlay(_) => Some(Self::Overlay),
            Lane::Sound(_) => Some(Self::Sound),
            Lane::Camera => None,
        }
    }
}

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

/// What happened to an overlay or a sound between two revisions, where its
/// content is the same file.
#[derive(Clone, Copy, PartialEq)]
enum Shift {
    /// The same interval on the same track.
    None,
    /// Another end. The start and the address stay.
    Tail,
    /// Another start with the same end: what it shows stays on its film frames.
    Front,
    /// The same length at another start or on another track.
    Slide,
}

fn shift(a: &Placement, b: &Placement) -> Option<Shift> {
    let leaf = a.children.is_empty() && b.children.is_empty();
    let length = |p: &Placement| p.local[1] - p.local[0];
    Some(if a.track == b.track && a.local == b.local {
        Shift::None
    } else if !leaf {
        return None;
    } else if a.path == b.path {
        Shift::Tail
    } else if a.track == b.track && a.local[1] == b.local[1] {
        Shift::Front
    } else if length(a) == length(b) {
        Shift::Slide
    } else {
        return None;
    })
}

/// Pair the placements of one kind across two revisions. One that kept its
/// track, name and interval is itself. `also` lists what else makes two of
/// them the same placement, tried in order.
fn pair<'a, 'b>(
    old: &[&'a Placement],
    new: &[&'b Placement],
    also: &[&dyn Fn(&Placement, &Placement) -> bool],
) -> Option<Vec<(&'a Placement, &'b Placement)>> {
    if old.len() != new.len() {
        return None;
    }
    let mut free: Vec<Option<&Placement>> = old.iter().copied().map(Some).collect();
    let mut pairs: Vec<Option<&Placement>> = vec![None; new.len()];
    let kept: &dyn Fn(&Placement, &Placement) -> bool =
        &|a, b| a.track == b.track && a.name == b.name && a.local == b.local;
    for same in [kept].iter().chain(also) {
        for (pair, b) in pairs.iter_mut().zip(new) {
            if pair.is_none() {
                *pair = free
                    .iter_mut()
                    .find(|a| a.is_some_and(|a| same(a, b)))
                    .and_then(Option::take);
            }
        }
    }
    pairs
        .into_iter()
        .zip(new.iter().copied())
        .map(|(a, b)| Some((a?, b)))
        .collect()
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
        // Match each kind on its own. A slide may carry a row past rows of the
        // other kinds, and to another track of its own.
        let length = |p: &Placement| p.local[1] - p.local[0];
        let same_name: &dyn Fn(&Placement, &Placement) -> bool = &|a, b| a.name == b.name;
        for kind in [Kind::Picture, Kind::Overlay, Kind::Sound] {
            let of = |p: &&Placement| Kind::of(&p.track) == Some(kind);
            let before: Vec<&Placement> = old.iter().filter(of).collect();
            let after: Vec<&Placement> = new.iter().filter(of).collect();
            let same_order = before.len() == after.len()
                && before.iter().zip(&after).all(|(a, b)| a.name == b.name);
            let pairs = if kind == Kind::Picture && same_order {
                // A trim, a roll or a ripple changes lengths and starts and keeps the
                // shots in their order, so each is the one in its place.
                Some(before.iter().copied().zip(after.iter().copied()).collect())
            } else if kind == Kind::Picture {
                // A reordered shot keeps its length.
                pair(
                    &before,
                    &after,
                    &[
                        &|a, b| same_name(a, b) && length(a) == length(b),
                        &|a, b| same_name(a, b) && a.local[0] == b.local[0],
                        &|a, b| same_name(a, b) && a.local[1] == b.local[1],
                    ],
                )
            } else {
                // On its track a row keeps its order. Across tracks it keeps its length.
                pair(
                    &before,
                    &after,
                    &[
                        &|a, b| same_name(a, b) && a.path == b.path,
                        &|a, b| same_name(a, b) && a.track == b.track && a.local[1] == b.local[1],
                        &|a, b| same_name(a, b) && a.track == b.track && length(a) == length(b),
                        &|a, b| same_name(a, b) && length(a) == length(b),
                    ],
                )
            };
            let Some(pairs) = pairs else {
                return false;
            };
            let picture = kind != Kind::Sound;
            for (a, b) in pairs {
                // Within matched parents, the track, name and local interval are the address.
                let shifted = a.local != b.local || a.track != b.track;
                let change = if kind == Kind::Picture {
                    Some(Shift::Slide)
                } else {
                    shift(a, b)
                };
                let owner = |p: &Placement| p.owner.as_ref().map(std::mem::discriminant);
                if a.name != b.name
                    || a.definition != b.definition
                    || owner(a) != owner(b)
                    || shifted && (moved || change.is_none())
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
                let parent = b.path.rsplit_once('/').map(|(parent, _)| parent);
                if shifted {
                    self.occurrences
                        .entry(b.path.clone())
                        .or_default()
                        .push(b.project);
                }
                match change {
                    _ if !shifted => {
                        if moved && picture {
                            self.thumbnails
                                .entry(b.path.clone())
                                .or_default()
                                .push(b.project);
                        }
                    }
                    Some(Shift::Tail) if picture => {
                        // The samples it keeps are the same. Only a longer overlay has
                        // new ones, and each ancestor composite changes over the tail.
                        let [before, after] = [a.project[1], b.project[1]];
                        if after > before {
                            self.thumbnails
                                .entry(b.path.clone())
                                .or_default()
                                .push([before, after]);
                        }
                        if let Some(parent) = parent {
                            let tail = [before.min(after), before.max(after)];
                            self.add_thumbnail_ranges(parent, &[tail]);
                        }
                    }
                    Some(Shift::Front) if picture => {
                        // It has another address, so its own samples are new there.
                        // Each ancestor composite changes over the frames it gave up or took.
                        self.thumbnails
                            .entry(b.path.clone())
                            .or_default()
                            .push(b.project);
                        if let Some(parent) = parent {
                            let [before, after] = [a.project[0], b.project[0]];
                            let head = [before.min(after), before.max(after)];
                            self.add_thumbnail_ranges(parent, &[head]);
                        }
                    }
                    _ if picture => {
                        // Its samples are new at this address. Each ancestor
                        // composite changes where the placement was and where it is.
                        self.add_thumbnail_ranges(&b.path, &[b.project]);
                        if let Some(parent) = parent {
                            self.add_thumbnail_ranges(parent, &[a.project]);
                        }
                    }
                    _ => {}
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
