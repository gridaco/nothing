//! Compare two validated authoring snapshots at the granularity of final picture and mix.
use super::{AuthoringDocument, FrameRate, Project, Shot};
use crate::{
    export::AudioClip,
    project_watch::{InputOwner, ProjectInputs},
};
use anyhow::{Context, Result};
use serde::Serialize;
use std::collections::BTreeSet;
mod timeline;
pub use timeline::{OccurrenceRanges, TimelineChange};

/// Impact of accepting an authoring revision, independent of the edit's origin or presenter.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevisionChange {
    pub from_revision: u64,
    pub to_revision: u64,
    pub damage: ProjectDamage,
    pub timeline: TimelineChange,
}

impl RevisionChange {
    pub fn after(previous: u64, damage: ProjectDamage) -> Result<Self> {
        Ok(Self {
            from_revision: previous,
            to_revision: previous.checked_add(1).context("revision exhausted")?,
            damage,
            timeline: TimelineChange::Unknown,
        })
    }

    pub fn whole_project_after(previous: u64) -> Result<Self> {
        Self::after(previous, ProjectDamage::all())
    }
}

/// Potentially changed output over half-open project-frame ranges. Audio ranges
/// include the entire picture interval containing each affected sample.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OutputDamage {
    None,
    All,
    Ranges { ranges: Vec<[u32; 2]> },
}

impl OutputDamage {
    pub fn contains(&self, frame: u32) -> bool {
        match self {
            Self::None => false,
            Self::All => true,
            Self::Ranges { ranges } => {
                let i = ranges.partition_point(|&[_, end]| end <= frame);
                ranges.get(i).is_some_and(|&[start, _]| start <= frame)
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::None)
    }

    fn from_ranges(mut ranges: Vec<[u32; 2]>, duration: u32) -> Self {
        merge_ranges(&mut ranges);
        match ranges.as_slice() {
            [] => Self::None,
            [[0, end]] if *end == duration => Self::All,
            _ => Self::Ranges { ranges },
        }
    }
}

/// Sort ranges, join those that touch, and leave out empty ones. A use that shows
/// only a part of a composition can cut off both the old and the new end of a row.
fn merge_ranges(ranges: &mut Vec<[u32; 2]>) {
    ranges.retain(|[start, end]| start < end);
    ranges.sort_unstable();
    ranges.dedup_by(|next, previous| {
        if next[0] <= previous[1] {
            previous[1] = previous[1].max(next[1]);
            true
        } else {
            false
        }
    });
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProjectDamage {
    pub picture: OutputDamage,
    pub audio: OutputDamage,
}

impl ProjectDamage {
    pub fn all() -> Self {
        Self {
            picture: OutputDamage::All,
            audio: OutputDamage::All,
        }
    }
    pub fn between(
        previous: &AuthoringDocument,
        previous_inputs: &ProjectInputs,
        candidate: &AuthoringDocument,
        candidate_inputs: &ProjectInputs,
    ) -> Self {
        Self::classify(
            &previous.project,
            previous_inputs,
            &candidate.project,
            candidate_inputs,
        )
        .0
    }

    /// Keep the changed dependency owners so the timeline can explain this comparison.
    fn classify(
        old: &Project,
        previous_inputs: &ProjectInputs,
        new: &Project,
        candidate_inputs: &ProjectInputs,
    ) -> (Self, Option<BTreeSet<InputOwner>>) {
        let Ok(duration) = new.duration() else {
            return (Self::all(), None);
        };
        if old.fps != new.fps || !previous_inputs.observed() || !candidate_inputs.observed() {
            return (Self::all(), None);
        }

        let mut changed = previous_inputs.changed_resources(candidate_inputs);
        changed.extend(candidate_inputs.changed_resources(previous_inputs));
        // A film of another length is drawn and mixed again in full. Its timeline
        // can still say which placements moved, as after a ripple.
        if old.duration().ok() != Some(duration) {
            return (Self::all(), Some(changed));
        }
        let damage = Self {
            picture: picture_damage(old, new, &changed, duration),
            audio: audio_damage(old, new, &changed, duration),
        };
        (damage, Some(changed))
    }
}

impl RevisionChange {
    /// Each manifest must be the one captured while loading its document.
    pub fn between(
        revision: u64,
        previous: &AuthoringDocument,
        previous_inputs: &ProjectInputs,
        candidate: &AuthoringDocument,
        candidate_inputs: &ProjectInputs,
    ) -> Result<Self> {
        let (damage, resources) = ProjectDamage::classify(
            &previous.project,
            previous_inputs,
            &candidate.project,
            candidate_inputs,
        );
        let mut change = Self::after(revision, damage)?;
        if let Some(changed) = resources {
            change.timeline = timeline::compare(previous, candidate, &changed)?;
        }
        Ok(change)
    }
}

fn picture_damage(
    old: &Project,
    new: &Project,
    changed: &BTreeSet<InputOwner>,
    duration: u32,
) -> OutputDamage {
    let Project {
        size,
        exposure,
        shots,
        overlays,
        allow_shaders,
        fps: _,
        audio: _,
    } = new;
    if old.size != *size
        || old.exposure != *exposure
        || old.allow_shaders != *allow_shaders
        || old.shots.len() != shots.len()
        || old.overlays.len() != overlays.len()
    {
        return OutputDamage::All;
    }

    let mut ranges = Vec::new();
    let (mut old_start, mut new_start) = (0, 0);
    for (index, (before, after)) in old.shots.iter().zip(shots).enumerate() {
        let old_end = old_start + before.duration;
        let new_end = new_start + after.duration;
        if old_start != new_start || old_end != new_end
            || changed.contains(&InputOwner::Shot(index))
            // The USD resolver may consult layers and textures outside the direct manifest.
            || after.scene_3d().is_some()
            || !same_shot_artwork(before, after)
        {
            ranges.extend([[old_start, old_end], [new_start, new_end]]);
        } else if before.camera_cuts != after.camera_cuts {
            compare_cuts(before, after, new_start, &mut ranges);
        }
        old_start = old_end;
        new_start = new_end;
    }
    for (index, (before, after)) in old.overlays.iter().zip(overlays).enumerate() {
        let resource = changed.contains(&InputOwner::Overlay(index));
        if (before.enabled || after.enabled) && (before != after || resource) {
            // Artwork runs on the placement's own clock from its first frame, so
            // another end changes the picture only where the placement stops or goes on.
            let only_end = !resource
                && before.detail == after.detail
                && before.start == after.start
                && before.inpoint == after.inpoint
                && before.enabled == after.enabled
                && before.scene == after.scene;
            if only_end {
                let ends = [before.duration, after.duration];
                ranges.push([
                    before.start + ends[0].min(ends[1]),
                    before.start + ends[0].max(ends[1]),
                ]);
            } else {
                ranges.extend([
                    [before.start, before.start + before.duration],
                    [after.start, after.start + after.duration],
                ]);
            }
        }
    }
    OutputDamage::from_ranges(ranges, duration)
}

fn same_shot_artwork(before: &Shot, after: &Shot) -> bool {
    let Shot {
        cameras,
        camera,
        camera_cuts: _,
        source,
        duration: _,
        inpoint,
        background,
        graphic,
    } = after;
    before.cameras == *cameras
        && before.camera == *camera
        && before.source == *source
        && before.inpoint == *inpoint
        && before.background == *background
        && before.graphic == *graphic
}

fn compare_cuts(before: &Shot, after: &Shot, origin: u32, ranges: &mut Vec<[u32; 2]>) {
    // A validated cut list tiles its shot. Selection is constant between any
    // two cut ends from the two revisions, even if the selected camera is animated.
    let mut boundaries = vec![0, after.duration];
    boundaries.extend(
        before
            .camera_cuts
            .iter()
            .chain(&after.camera_cuts)
            .map(|cut| cut.end),
    );
    boundaries.sort_unstable();
    boundaries.dedup();
    for ends in boundaries.windows(2) {
        let start = ends[0];
        // Both shots share an in-point here, and their clocks start at it.
        if before.camera_at(start + before.inpoint) != after.camera_at(start + after.inpoint) {
            ranges.push([origin + start, origin + ends[1]]);
        }
    }
}

fn audio_damage(
    old: &Project,
    new: &Project,
    changed: &BTreeSet<InputOwner>,
    duration: u32,
) -> OutputDamage {
    let mut ranges = Vec::new();
    for index in 0..old.audio.len().max(new.audio.len()) {
        let before = old.audio.get(index);
        let after = new.audio.get(index);
        if before != after || changed.contains(&InputOwner::Audio(index)) {
            ranges.extend(
                before
                    .into_iter()
                    .chain(after)
                    .map(|clip| audio_span(clip, new.fps, duration)),
            );
        }
    }
    OutputDamage::from_ranges(ranges, duration)
}

fn audio_span(clip: &AudioClip, fps: FrameRate, duration: u32) -> [u32; 2] {
    let first = clip.start_sample;
    let last = first + (clip.samples - 1);
    [
        fps.frame_at_sample(first, duration),
        fps.frame_at_sample(last, duration) + 1,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    type Snapshot = (AuthoringDocument, ProjectInputs);

    fn compare(a: &Snapshot, b: &Snapshot) -> ProjectDamage {
        ProjectDamage::between(&a.0, &a.1, &b.0, &b.1)
    }

    fn ranges(spans: &[[u32; 2]]) -> OutputDamage {
        OutputDamage::Ranges {
            ranges: spans.to_vec(),
        }
    }

    fn timeline(a: &Snapshot, b: &Snapshot) -> TimelineChange {
        RevisionChange::between(0, &a.0, &a.1, &b.0, &b.1)
            .unwrap()
            .timeline
    }

    fn entry(path: &str, ranges: &[[u32; 2]]) -> OccurrenceRanges {
        OccurrenceRanges {
            path: path.into(),
            ranges: ranges.into(),
        }
    }

    fn poster(path: &Path, red: u8) -> Result<()> {
        let mut image = png::Encoder::new(fs::File::create(path)?, 1, 1);
        image.set_color(png::ColorType::Rgba);
        let mut writer = image.write_header()?;
        writer.write_image_data(&[red, 0, 0, 255])?;
        Ok(())
    }

    /// A composition folder in the film, whose rows place the film's own files.
    fn nest(root: &Path, name: &str, rows: &str) -> Result<std::path::PathBuf> {
        let index = root.join(name).join("composition.timeline");
        fs::create_dir_all(root.join(name))?;
        fs::write(&index, format!("composition fps 30/1 size 64x36\n{rows}"))?;
        Ok(index)
    }

    #[test]
    fn nested_shared_detail_and_same_path_media_edits_preserve_gaps() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        fs::create_dir_all(root)?;
        let master = root.join("composition.timeline");
        let title = root.join("title.nothing");
        let blank = r##"<scene background="#FFFFFFFF"/>"##;
        fs::write(root.join("blank.nothing"), blank)?;
        fs::write(
            &title,
            r##"<scene background="#000000FF"><shape><rect width="10" height="5"/><fill><paint><image href="poster.png"/></paint></fill></shape></scene>"##,
        )?;
        poster(&root.join("poster.png"), 10)?;
        fs::write(
            &master,
            "composition fps 30/1 size 64x36\n[0,5) V1 blank.nothing\n[5,10) V1 title.nothing\n[10,21) V1 nested\n[21,26) V1 blank.nothing\n",
        )?;
        nest(
            root,
            "nested",
            "[0,6) V1 ../blank.nothing\n[6,11) V1 ../title.nothing\n",
        )?;
        let a = ProjectInputs::load(root)?;
        fs::write(root.join("blank.nothing"), format!("  {blank}\n"))?;
        let formatted = ProjectInputs::load(root)?;
        assert_eq!(
            timeline(&a, &formatted),
            TimelineChange::Known {
                occurrences: vec![],
                thumbnails: vec![]
            }
        );
        assert_eq!(
            compare(&a, &formatted),
            ProjectDamage {
                picture: OutputDamage::None,
                audio: OutputDamage::None
            }
        );

        let sparse = ProjectDamage {
            picture: ranges(&[[5, 10], [16, 21]]),
            audio: OutputDamage::None,
        };
        fs::write(
            &title,
            fs::read_to_string(&title)?.replace("#000000", "#003355"),
        )?;
        let painted = ProjectInputs::load(root)?;
        assert_eq!(compare(&formatted, &painted), sparse);
        let outer = entry("V1:title.nothing@5", &[[5, 10]]);
        let inner = entry("V1:nested@10/V1:title.nothing@6", &[[16, 21]]);
        let changed = TimelineChange::Known {
            occurrences: vec![inner.clone(), outer.clone()],
            thumbnails: vec![entry("V1:nested@10", &[[16, 21]]), inner, outer],
        };
        assert_eq!(timeline(&formatted, &painted), changed);
        poster(&root.join("new-image"), 20)?;
        fs::rename(root.join("new-image"), root.join("poster.png"))?;
        let replaced = ProjectInputs::load(root)?;
        assert_eq!(compare(&painted, &replaced), sparse);
        assert_eq!(timeline(&painted, &replaced), changed);
        assert!(!sparse.picture.contains(10));
        assert!(sparse.picture.contains(16));
        Ok(())
    }

    #[test]
    fn direct_picture_and_sound_uses_have_independent_output_ranges() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::write(root.join("media.mov"), "one")?;
        fs::write(
            root.join("blank.nothing"),
            r##"<scene background="#FFFFFFFF"/>"##,
        )?;
        fs::write(
            root.join("composition.timeline"),
            "composition fps 30000/1001 size 64x36\n[0,4) V1 media.mov\n[1,3) A1 media.mov\n[4,10) V1 blank.nothing\n[7,9) A1 media.mov\n",
        )?;
        let original = ProjectInputs::load(root)?;
        let mut gain = original.0.project.clone();
        for clip in &mut gain.audio {
            clip.gain = 0.5;
        }
        let mix_ranges = ranges(&[[1, 3], [7, 9]]);
        assert_eq!(
            audio_damage(&original.0.project, &gain, &BTreeSet::new(), 10),
            mix_ranges
        );
        fs::write(root.join("media.mov"), "new AV")?;
        let media = ProjectInputs::load(root)?;
        assert_eq!(
            compare(&original, &media),
            ProjectDamage {
                picture: ranges(&[[0, 4]]),
                audio: mix_ranges
            }
        );
        Ok(())
    }

    #[test]
    fn unaligned_samples_round_outward_at_rational_frame_boundaries() -> Result<()> {
        let rate = FrameRate(30_000, 1001);
        let boundary = crate::export::sample_boundary(rate, 257)?;
        let mut clip = AudioClip {
            source: "score".into(),
            start_sample: boundary - 1,
            source_in_sample: 0,
            samples: 2,
            gain: 1.0,
            gain_curves: vec![],
            enabled: true,
        };
        assert_eq!(audio_span(&clip, rate, 300), [256, 258]);
        clip.samples = 1;
        assert_eq!(audio_span(&clip, rate, 300), [256, 257]);
        clip.start_sample = boundary;
        assert_eq!(audio_span(&clip, rate, 300), [257, 258]);
        Ok(())
    }

    #[test]
    fn a_slid_overlay_keeps_other_thumbnails_and_clock_changes_drop_everything() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir_all(root)?;
        fs::write(
            root.join("bed.nothing"),
            r##"<scene background="#FFFFFFFF"/>"##,
        )?;
        fs::write(
            root.join("card.nothing"),
            r##"<scene><shape><rect width="10" height="5"/><fill><paint><solid color="#001122FF"/></paint></fill></shape></scene>"##,
        )?;
        let master = root.join("composition.timeline");
        let initial =
            "composition fps 30/1 size 64x36\n[0,20) V1 bed.nothing\n[2,5) V2 card.nothing\n";
        fs::write(&master, initial)?;
        let old = ProjectInputs::load(root)?;
        let moved = initial.replace("[2,5)", "[9,12)");
        fs::write(&master, &moved)?;
        let new = ProjectInputs::load(root)?;
        // The overlay is the same placement at a new address. The base picture's
        // own samples never included it.
        let slid = entry("V2:card.nothing@9", &[[9, 12]]);
        assert_eq!(
            timeline(&old, &new),
            TimelineChange::Known {
                occurrences: vec![slid.clone()],
                thumbnails: vec![slid],
            }
        );
        assert!(timeline(&old, &new).preserves_thumbnail("V1:bed.nothing@0", 12));
        assert!(!timeline(&old, &new).preserves_thumbnail("V2:card.nothing@9", 10));
        // Moved and resized at once is no longer the same placement.
        fs::write(&master, initial.replace("[2,5)", "[9,13)"))?;
        assert_eq!(
            timeline(&old, &ProjectInputs::load(root)?),
            TimelineChange::Unknown
        );
        // A longer tail damages only the frames it adds, in the picture and in its own samples.
        fs::write(&master, initial.replace("[2,5)", "[2,9)"))?;
        let longer = ProjectInputs::load(root)?;
        assert_eq!(
            timeline(&old, &longer),
            TimelineChange::Known {
                occurrences: vec![entry("V2:card.nothing@2", &[[2, 9]])],
                thumbnails: vec![entry("V2:card.nothing@2", &[[5, 9]])],
            }
        );
        assert_eq!(compare(&old, &longer).picture, ranges(&[[5, 9]]));
        // A shorter one keeps every sample it still has.
        assert_eq!(
            timeline(&longer, &old),
            TimelineChange::Known {
                occurrences: vec![entry("V2:card.nothing@2", &[[2, 5]])],
                thumbnails: vec![],
            }
        );
        assert_eq!(compare(&longer, &old).picture, ranges(&[[5, 9]]));
        fs::write(&master, &moved)?;
        assert_eq!(
            compare(&old, &new),
            ProjectDamage {
                picture: ranges(&[[2, 5], [9, 12]]),
                audio: OutputDamage::None
            }
        );
        fs::write(&master, moved.replace("30/1", "24/1"))?;
        assert_eq!(
            compare(&new, &ProjectInputs::load(root)?),
            ProjectDamage::all()
        );
        Ok(())
    }

    #[test]
    fn a_nested_slide_past_other_lanes_damages_its_ancestor_where_it_was_and_is() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir_all(root)?;
        fs::write(root.join("tone.wav"), "pcm")?;
        fs::write(
            root.join("plate.nothing"),
            r##"<scene background="#FFFFFFFF"/>"##,
        )?;
        fs::write(
            root.join("card.nothing"),
            r##"<scene><shape><rect width="10" height="5"/><fill><paint><solid color="#112233FF"/></paint></fill></shape></scene>"##,
        )?;
        let master = root.join("composition.timeline");
        let initial = "composition fps 30/1 size 64x36\n[0,30) V1 parent\n[0,4) A1 tone.wav\n";
        fs::write(&master, initial)?;
        let parent = nest(
            root,
            "parent",
            "[0,10) V1 ../plate.nothing\n[2,6) V2 ../card.nothing\n[10,30) V1 ../plate.nothing\n",
        )?;
        let old = ProjectInputs::load(root)?;
        // The row is the parent's own. It moves behind the second shot of its scope.
        let moved = crate::project::move_placement(&fs::read(&parent)?, "V2:card.nothing@2", 20)?;
        assert_eq!(
            String::from_utf8(moved.bytes.clone())?,
            "composition fps 30/1 size 64x36\n[0,10) V1 ../plate.nothing\n[10,30) V1 ../plate.nothing\n[20,24) V2 ../card.nothing\n"
        );
        fs::write(&parent, &moved.bytes)?;
        let new = ProjectInputs::load(root)?;
        let leaf = entry("V1:parent@0/V2:card.nothing@20", &[[20, 24]]);
        assert_eq!(
            timeline(&old, &new),
            TimelineChange::Known {
                occurrences: vec![leaf.clone()],
                thumbnails: vec![entry("V1:parent@0", &[[2, 6], [20, 24]]), leaf],
            }
        );
        let sound = crate::project::move_placement(initial.as_bytes(), "A1:tone.wav@0", 12)?;
        fs::write(&master, &sound.bytes)?;
        assert_eq!(
            timeline(&new, &ProjectInputs::load(root)?),
            TimelineChange::Known {
                occurrences: vec![entry("A1:tone.wav@12", &[[12, 16]])],
                thumbnails: vec![],
            }
        );
        Ok(())
    }

    #[test]
    fn a_use_that_cuts_off_the_ends_of_a_trimmed_row_names_no_empty_range() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::write(
            root.join("plate.nothing"),
            r##"<scene background="#FFFFFFFF"/>"##,
        )?;
        fs::write(
            root.join("card.nothing"),
            r##"<scene><shape><rect width="10" height="5"/><fill><paint><solid color="#112233FF"/></paint></fill></shape></scene>"##,
        )?;
        // All of the act, its first half and its second half.
        fs::write(
            root.join("composition.timeline"),
            "composition fps 30/1 size 64x36\n[0,24) V1 act\n[24,36) V1 act\n[36,48) V1 act in 12\n",
        )?;
        let film = |card: &str| {
            let rows = format!("[0,24) V1 ../plate.nothing\n{card}\n");
            nest(root, "act", &rows)?;
            ProjectInputs::load(root)
        };
        let old = film("[4,16) V2 ../card.nothing")?;

        let longer = film("[4,20) V2 ../card.nothing")?;
        assert_eq!(
            timeline(&old, &longer),
            TimelineChange::Known {
                occurrences: vec![
                    entry("V1:act@0/V2:card.nothing@4", &[[4, 20]]),
                    entry("V1:act@24/V2:card.nothing@4", &[[28, 36]]),
                    entry("V1:act@36/V2:card.nothing@4", &[[36, 44]]),
                ],
                thumbnails: vec![
                    entry("V1:act@0", &[[16, 20]]),
                    entry("V1:act@0/V2:card.nothing@4", &[[16, 20]]),
                    entry("V1:act@36", &[[40, 44]]),
                    entry("V1:act@36/V2:card.nothing@4", &[[40, 44]]),
                ],
            }
        );
        assert_eq!(
            compare(&old, &longer).picture,
            ranges(&[[16, 20], [40, 44]])
        );

        // The last use shows neither the old nor the new start.
        let later = film("[6,20) V2 ../card.nothing in 2")?;
        let TimelineChange::Known { thumbnails, .. } = timeline(&longer, &later) else {
            panic!("the rows still match");
        };
        let named: Vec<_> = thumbnails.iter().map(|row| row.path.as_str()).collect();
        assert_eq!(
            named,
            [
                "V1:act@0",
                "V1:act@0/V2:card.nothing@6",
                "V1:act@24",
                "V1:act@24/V2:card.nothing@6",
                "V1:act@36/V2:card.nothing@6",
            ]
        );
        Ok(())
    }

    #[test]
    fn reordered_shots_keep_their_identity_and_name_only_what_changed_place() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir_all(root)?;
        poster(&root.join("poster.png"), 10)?;
        for (name, color) in [("a", "#111111"), ("b", "#222222"), ("c", "#333333")] {
            fs::write(
                root.join(format!("{name}.nothing")),
                format!(
                    r##"<scene background="{color}FF"><shape><rect width="10" height="5"/><fill><paint><image href="poster.png"/></paint></fill></shape></scene>"##
                ),
            )?;
        }
        fs::write(
            root.join("card.nothing"),
            r##"<scene><shape><rect width="10" height="5"/><fill><paint><solid color="#112233FF"/></paint></fill></shape></scene>"##,
        )?;
        let master = root.join("composition.timeline");
        let initial = "composition fps 30/1 size 64x36\n[0,30) V1 act\n[0,8) V2 card.nothing\n[30,40) V1 c.nothing\n[40,50) V1 a.nothing\n";
        fs::write(&master, initial)?;
        let rows = "[0,10) V1 ../a.nothing\n[2,6) V2 ../card.nothing\n[10,30) V1 ../b.nothing\n";
        let act = nest(root, "act", rows)?;
        let old = ProjectInputs::load(root)?;

        // Inside the act: the two shots trade places and the act's own samples change.
        let inner = crate::project::reorder_placement(&fs::read(&act)?, "V1:b.nothing@10", 0)?;
        fs::write(&act, &inner.bytes)?;
        let swapped = ProjectInputs::load(root)?;
        let a = entry("V1:act@0/V1:a.nothing@20", &[[20, 30]]);
        let b = entry("V1:act@0/V1:b.nothing@0", &[[0, 20]]);
        let change = timeline(&old, &swapped);
        assert_eq!(
            change,
            TimelineChange::Known {
                occurrences: vec![a.clone(), b.clone()],
                thumbnails: vec![entry("V1:act@0", &[[0, 30]]), a, b],
            }
        );
        // The overlay in the act kept its frames, and the shots after the act are untouched.
        assert!(change.preserves_thumbnail("V1:act@0/V2:card.nothing@2", 3));
        assert!(change.preserves_thumbnail("V1:c.nothing@30", 31));
        assert_eq!(
            compare(&old, &swapped),
            ProjectDamage {
                picture: ranges(&[[0, 30]]),
                audio: OutputDamage::None
            }
        );

        // At the root: the act moves behind `c`, and everything inside it has a new address.
        nest(root, "act", rows)?;
        let outer = crate::project::reorder_placement(initial.as_bytes(), "V1:act@0", 1)?;
        fs::write(&master, &outer.bytes)?;
        let moved = ProjectInputs::load(root)?;
        let TimelineChange::Known {
            occurrences,
            thumbnails,
        } = timeline(&old, &moved)
        else {
            panic!("a reorder is a known change");
        };
        assert_eq!(
            occurrences,
            [
                entry("V1:act@10", &[[10, 40]]),
                entry("V1:c.nothing@0", &[[0, 10]])
            ]
        );
        let sampled: Vec<_> = thumbnails
            .iter()
            .map(|record| record.path.as_str())
            .collect();
        assert_eq!(
            sampled,
            [
                "V1:act@10",
                "V1:act@10/V1:a.nothing@0",
                "V1:act@10/V1:b.nothing@10",
                "V1:act@10/V2:card.nothing@2",
                "V1:c.nothing@0"
            ]
        );
        // The last shot and the root overlay stay where they were.
        assert!(timeline(&old, &moved).preserves_thumbnail("V1:a.nothing@40", 41));
        assert!(timeline(&old, &moved).preserves_thumbnail("V2:card.nothing@0", 1));

        // A prepared scene keeps its accepted image independently of row order.
        poster(&root.join("poster.png"), 20)?;
        let replaced = timeline(&old, &ProjectInputs::load(root)?);
        assert!(!replaced.preserves_thumbnail("V1:a.nothing@40", 41));
        assert!(replaced.preserves_thumbnail("V2:card.nothing@0", 1));
        Ok(())
    }

    #[test]
    fn a_placement_trim_leaves_the_authored_scene_cut_intact() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir_all(root)?;
        fs::write(
            root.join("bed.nothing"),
            r##"<scene background="#FFFFFFFF"/>"##,
        )?;
        // The card's layer is timed for ten frames, inside a group that lives as long as its placement.
        fs::write(
            root.join("card.nothing"),
            r##"<scene frame-rate="30"><sequence begin="0f" dur="10f" source-start="0s"><shape><rect width="10" height="5"/><fill><paint><solid color="#001122FF"/></paint></fill></shape></sequence></scene>"##,
        )?;
        let master = root.join("composition.timeline");
        let full =
            "composition fps 30/1 size 64x36\n[0,20) V1 bed.nothing\n[2,12) V2 card.nothing\n";
        fs::write(&master, full)?;
        let old = ProjectInputs::load(root)?;
        let cut = crate::project::trim_placement(full.as_bytes(), "V2:card.nothing@2", 8)?;
        fs::write(&master, &cut.bytes)?;
        let new = ProjectInputs::load(root)?;
        assert_eq!(new.0.project.active_overlays(7).count(), 1);
        assert_eq!(new.0.project.active_overlays(8).count(), 0);
        assert_eq!(compare(&old, &new).picture, ranges(&[[8, 12]]));
        assert_eq!(
            old.0.ncf_source("card.nothing").unwrap().source(),
            new.0.ncf_source("card.nothing").unwrap().source()
        );
        Ok(())
    }

    #[test]
    fn another_in_point_is_a_known_change_over_the_whole_placement() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir_all(root)?;
        for name in ["bed", "tail"] {
            fs::write(
                root.join(format!("{name}.nothing")),
                r##"<scene background="#FFFFFFFF"/>"##,
            )?;
        }
        fs::write(
            root.join("card.nothing"),
            r##"<scene><shape><rect width="10" height="5"/><fill><paint><solid color="#001122FF"/></paint></fill></shape></scene>"##,
        )?;
        let master = root.join("composition.timeline");
        let initial = "composition fps 30/1 size 64x36\n[0,20) V1 bed.nothing\n[2,12) V2 card.nothing\n[20,30) V1 tail.nothing\n";
        fs::write(&master, initial)?;
        let old = ProjectInputs::load(root)?;
        fs::write(
            &master,
            initial.replace("V2 card.nothing", "V2 card.nothing in 4"),
        )?;
        let overlay = ProjectInputs::load(root)?;
        let card = entry("V2:card.nothing@2", &[[2, 12]]);
        assert_eq!(
            timeline(&old, &overlay),
            TimelineChange::Known {
                occurrences: vec![card.clone()],
                thumbnails: vec![card],
            }
        );
        assert_eq!(compare(&old, &overlay).picture, ranges(&[[2, 12]]));
        fs::write(
            &master,
            initial.replace("V1 tail.nothing", "V1 tail.nothing in 4"),
        )?;
        let shot = ProjectInputs::load(root)?;
        let tail = entry("V1:tail.nothing@20", &[[20, 30]]);
        assert_eq!(
            timeline(&old, &shot),
            TimelineChange::Known {
                occurrences: vec![tail.clone()],
                thumbnails: vec![tail],
            }
        );
        assert_eq!(compare(&old, &shot).picture, ranges(&[[20, 30]]));
        Ok(())
    }

    #[test]
    fn overlay_edit_invalidates_only_its_own_and_ancestor_thumbnails() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir_all(root)?;
        fs::write(
            root.join("composition.timeline"),
            "composition fps 30/1 size 64x36\n[0,20) V1 parent\n[0,20) V2 bug.nothing\n",
        )?;
        nest(
            root,
            "parent",
            "[0,20) V1 ../plate.nothing\n[2,12) V2 ../card.nothing\n",
        )?;
        fs::write(
            root.join("plate.nothing"),
            r##"<scene background="#FFFFFFFF"/>"##,
        )?;
        let card = root.join("card.nothing");
        let art = r##"<scene><shape><rect width="10" height="5"/><fill><paint><solid color="#112233FF"/></paint></fill></shape></scene>"##;
        fs::write(&card, art)?;
        fs::write(root.join("bug.nothing"), art)?;
        let old = ProjectInputs::load(root)?;
        fs::write(&card, art.replace("#112233", "#445566"))?;
        let new = ProjectInputs::load(root)?;
        let leaf = entry("V1:parent@0/V2:card.nothing@2", &[[2, 12]]);
        let result = timeline(&old, &new);
        assert_eq!(
            result,
            TimelineChange::Known {
                occurrences: vec![leaf.clone()],
                thumbnails: vec![entry("V1:parent@0", &[[2, 12]]), leaf],
            }
        );
        assert!(result.preserves_thumbnail("V2:bug.nothing@0", 2));
        assert!(result.preserves_thumbnail("V1:parent@0/V1:plate.nothing@0", 2));
        Ok(())
    }

    #[test]
    fn root_v2_toggle_preserves_nested_tracks_and_isolated_thumbnails() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let master = root.join("composition.timeline");
        let folder = root.to_path_buf();
        fs::create_dir_all(&folder)?;
        fs::write(
            folder.join("plate.nothing"),
            r##"<scene background="#FFFFFFFF"/>"##,
        )?;
        fs::write(
            folder.join("card.nothing"),
            r##"<scene><shape><rect width="10" height="5"/><fill><paint><solid color="#112233FF"/></paint></fill></shape></scene>"##,
        )?;
        let original = concat!(
            "composition fps 30/1 size 64x36  # heading\r\n",
            "# film note\r\n",
            "[0,5) V1 plate.nothing\r\n",
            "[2,5) V2 card.nothing\r\n",
            "[5,15) V1 nested\r\n",
            "[15,20) V1 plate.nothing\r\n",
            "[15,18) V2 card.nothing\r\n",
        );
        fs::write(&master, original)?;
        nest(
            root,
            "nested",
            "[0,10) V1 ../plate.nothing\n[0,10) V2 ../card.nothing\n",
        )?;
        let old = ProjectInputs::load(root)?;
        let off = crate::project::set_track_enabled(original.as_bytes(), "V2", false)?;
        let expected = original.replace("# film note", "track V2 off\r\n# film note");
        assert_eq!(off, expected.as_bytes());
        assert_eq!(fs::read(&master)?, original.as_bytes());
        let decorated = b"composition fps 24/1 size 10x10\r\ntrack V2\t off  # note\r\n";
        assert_eq!(
            crate::project::set_track_enabled(decorated, "V2", true)?,
            b"composition fps 24/1 size 10x10\r\ntrack V2\t on  # note\r\n"
        );
        // A second switch goes after the first, and each flips on its own line.
        let both = crate::project::set_track_enabled(&off, "A1", false)?;
        let expected =
            original.replace("# film note", "track V2 off\r\ntrack A1 off\r\n# film note");
        assert_eq!(both, expected.as_bytes());
        assert_eq!(
            crate::project::set_track_enabled(&both, "A1", true)?,
            expected.replace("A1 off", "A1 on").as_bytes()
        );
        assert!(crate::project::set_track_enabled(&off, "V1", false).is_err());
        let mut new = ProjectInputs::load_with_index(root, &off)?;
        new.1.check()?;
        assert_eq!(new.0.root_track_enabled("V2"), Some(false));
        let inspection = new.0.inspection()?;
        assert!(!inspection.placement("V2:card.nothing@2").unwrap().enabled);
        assert!(
            inspection
                .placement("V1:nested@5/V2:card.nothing@0")
                .unwrap()
                .enabled
        );
        assert_eq!(old.0.project.active_overlays(3).count(), 1);
        assert_eq!(new.0.project.active_overlays(3).count(), 0);
        assert_eq!(new.0.project.active_overlays(11).count(), 1);
        assert_eq!(
            compare(&old, &new),
            ProjectDamage {
                picture: ranges(&[[2, 5], [15, 18]]),
                audio: OutputDamage::None,
            }
        );
        assert_eq!(
            timeline(&old, &new),
            TimelineChange::Known {
                occurrences: vec![
                    entry("V2:card.nothing@15", &[[15, 18]]),
                    entry("V2:card.nothing@2", &[[2, 5]])
                ],
                thumbnails: vec![],
            }
        );
        fs::write(&master, &off)?;
        assert!(new.1.check().is_err());
        new.1.refresh_index_observation(root)?;
        new.1.check()?;
        let saved = ProjectInputs::load(root)?;
        assert_eq!(saved.0.project, new.0.project);
        Ok(())
    }
}
