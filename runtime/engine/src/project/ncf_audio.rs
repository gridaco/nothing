//! Map the first NCF audio profile onto the native stereo PCM bus.
use super::FrameRate;
use crate::export::{AudioClip, SAMPLE_RATE, sample_boundary};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::{self, ExactTime, NcfDocument, UnqualifiedAttributes};
use roxmltree::Node;
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) struct Window {
    pub fps: FrameRate,
    pub frames: [u32; 2],
    pub inpoint: u32,
    pub enabled: bool,
    pub project_frames: u32,
}

pub(crate) fn is_audio_reference(path: &Path) -> bool {
    path.extension()
        .is_some_and(|name| name.eq_ignore_ascii_case("wav"))
}

/// A movie soundtrack still needs a static mute, including when the base is zero.
pub(crate) fn gain_animation<'a, 'i>(sequence: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    let mut track = None;
    for child in sequence.children() {
        if child.has_tag_name("morph-target") && child.has_unqualified_attribute("gain") {
            return Some(child);
        }
        if child.has_tag_name("animate")
            && child.unqualified_attribute("attributeName") == Some("gain")
        {
            track = Some(child);
        }
    }
    track
}

pub(crate) fn clips(
    document: &NcfDocument,
    window: Window,
    load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
) -> Result<Vec<AudioClip>> {
    let FrameRate(p, q) = window.fps;
    let end = sample_boundary(window.fps, window.project_frames)?;
    let [start, stop] = window.frames.map(|frame| ncf::frame_time(frame, p, q));
    let clock = Clock {
        offset: ncf::frame_time(window.inpoint, p, q) - &start,
        start,
        stop,
        gain: 1.,
        curves: 0,
        rig_gain: None,
    };
    let mut planner = Planner {
        load,
        active: BTreeSet::new(),
        lengths: HashMap::new(),
        curves: Vec::new(),
        clips: Vec::new(),
        end,
        enabled: window.enabled,
    };
    planner.scene(document, &clock)?;
    Ok(planner.clips)
}

struct Clock {
    /// The current source clock reads project time plus this offset.
    offset: ExactTime,
    start: ExactTime,
    stop: ExactTime,
    gain: f64,
    /// Number of active gain curves down to and including this placement.
    curves: usize,
    rig_gain: Option<String>,
}

struct Planner<'a> {
    load: &'a mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
    active: BTreeSet<PathBuf>,
    lengths: HashMap<PathBuf, u64>,
    curves: Vec<Arc<ncf::SequenceGain>>,
    clips: Vec<AudioClip>,
    end: u64,
    enabled: bool,
}

impl Planner<'_> {
    fn scene(&mut self, document: &NcfDocument, clock: &Clock) -> Result<()> {
        let path = document.path();
        let key = path.canonicalize().unwrap_or_else(|_| path.to_owned());
        ensure!(
            self.active.insert(key.clone()) && self.active.len() <= 128,
            "{}: recursive or excessively nested NCF audio scenes",
            path.display()
        );
        let xml = document.xml();
        let scene = xml.root_element();
        let rate = ncf::scene_rate(scene)?;
        let result = self.children(document, scene, clock, rate.as_ref());
        self.active.remove(&key);
        result
    }

    fn children(
        &mut self,
        document: &NcfDocument,
        parent: Node,
        clock: &Clock,
        rate: Option<&ExactTime>,
    ) -> Result<()> {
        // Only inline cuts introduce clocks. A group or plane shares the
        // enclosing clock regardless of the number of artwork levels.
        let mut stack = vec![(parent.children(), false)];
        let mut cuts = Vec::new();
        while let Some((children, is_cut)) = stack.last_mut() {
            let Some(node) = children.find(Node::is_element) else {
                if *is_cut {
                    cuts.pop();
                }
                stack.pop();
                continue;
            };
            match node.tag_name().name() {
                "group" | "shape" | "plane" => stack.push((node.children(), false)),
                "sequence" => {
                    let current = cuts.last().unwrap_or(clock);
                    let inline = self
                        .sequence(
                            document,
                            node,
                            current,
                            rate.context("NCF audio requires a scene frame-rate")?,
                        )
                        .with_context(|| ncf::location(document.path(), node))?;
                    if let Some(inner) = inline {
                        cuts.push(inner);
                        stack.push((node.children(), true));
                    }
                }
                _ => (),
            }
        }
        Ok(())
    }

    fn sequence(
        &mut self,
        document: &NcfDocument,
        node: Node,
        parent: &Clock,
        rate: &ExactTime,
    ) -> Result<Option<Clock>> {
        let cut = ncf::placement(node, rate)?;
        let begin = &cut.begin - &parent.offset;
        let stop = (&begin + &cut.duration).min(parent.stop.clone());
        let start = begin.max(parent.start.clone());
        if start >= stop {
            return Ok(None);
        }
        // A placement's own gain runs on its parent's clock. Only its
        // contents see the new source offset. Pop finished sibling paths.
        self.curves.truncate(parent.curves);
        let mut gain = parent.gain;
        let mut rig_gain = parent.rig_gain.clone();
        if let Some(track) = gain_animation(node) {
            if track.has_tag_name("morph-target") {
                rig_gain.get_or_insert_with(|| ncf::location(document.path(), track));
            } else {
                let curve = ncf::SequenceGain::prepare(node, rate, &parent.offset, SAMPLE_RATE)?;
                self.curves.push(Arc::new(curve));
            }
        } else {
            gain *= node
                .unqualified_attribute("gain")
                .map(ncf::finite)
                .transpose()?
                .unwrap_or(1.);
        }
        let clock = Clock {
            offset: &parent.offset + &cut.source_start - &cut.begin,
            start,
            stop,
            gain,
            curves: self.curves.len(),
            rig_gain,
        };
        let Some(href) = node.unqualified_attribute("href") else {
            return Ok(Some(clock));
        };
        let path = document.resolve_reference(href)?;
        if path
            .extension()
            .is_some_and(|name| name.eq_ignore_ascii_case("nothing"))
        {
            let scene = (self.load)(&path)?;
            self.scene(&scene, &clock)?;
        } else if is_audio_reference(&path) {
            self.wav(std::path::absolute(path)?, &cut, &clock)?;
        } else if crate::media::probe::is_sound_reference(&path) {
            anyhow::bail!("only audio-only PCM WAV sources are supported in NCF sequences");
        }
        Ok(None)
    }

    fn wav(&mut self, path: PathBuf, cut: &ncf::Placement, clock: &Clock) -> Result<()> {
        if let Some(track) = &clock.rig_gain {
            anyhow::bail!("{track}: rig-driven gain is outside the native NCF audio profile");
        }
        let rate = ExactTime::from_integer(SAMPLE_RATE.into());
        let phase = &clock.offset * &rate;
        ensure!(
            phase.is_integer(),
            "NCF audio source {} does not align with the project’s 48 kHz sample grid",
            path.display()
        );
        let available = match self.lengths.entry(path.clone()) {
            std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                *entry.insert(crate::media::probe::ncf_pcm_wav_samples(&path)?)
            }
        };
        ensure!(
            cut.source_start >= ExactTime::default()
                && (&cut.source_start + &cut.duration) * &rate
                    <= ExactTime::from_integer(available.into()),
            "NCF audio cut exceeds the source interval of {} ({available} samples)",
            path.display()
        );
        // n/R belongs to [a, b) exactly for n in [ceil(a*R), ceil(b*R)).
        let first = (&clock.start * &rate).ceil();
        let last = (&clock.stop * &rate).ceil();
        if first >= last {
            return Ok(());
        }
        let start_sample = sample_number(&first)?;
        let stop_sample = sample_number(&last)?;
        ensure!(
            stop_sample <= self.end,
            "the final NCF sample exceeds the rounded project audio boundary"
        );
        let gain = clock.gain as f32;
        ensure!(
            gain.is_finite() && gain >= 0. && (gain > 0. || clock.gain == 0.),
            "combined NCF gain does not fit the native mix"
        );
        self.clips.push(AudioClip {
            source: path,
            start_sample,
            source_in_sample: sample_number(&(first + phase))?,
            samples: stop_sample - start_sample,
            gain,
            gain_curves: self.curves.clone(),
            enabled: self.enabled,
        });
        Ok(())
    }
}

fn sample_number(time: &ExactTime) -> Result<u64> {
    u64::try_from(time.to_integer()).context("NCF sample address exceeds the native audio clock")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(path: &Path, samples: u32) -> Result<()> {
        let bytes = samples * 4;
        let mut file = Vec::new();
        file.extend(b"RIFF");
        file.extend((36 + bytes).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16_u32.to_le_bytes());
        file.extend(1_u16.to_le_bytes()); // PCM format
        file.extend(2_u16.to_le_bytes()); // stereo
        file.extend(SAMPLE_RATE.to_le_bytes());
        file.extend((4 * SAMPLE_RATE).to_le_bytes());
        file.extend(4_u16.to_le_bytes());
        file.extend(16_u16.to_le_bytes());
        file.extend(b"data");
        file.extend(bytes.to_le_bytes());
        file.resize(file.len() + bytes as usize, 0);
        Ok(std::fs::write(path, file)?)
    }

    fn window() -> Window {
        Window {
            fps: FrameRate(24, 1),
            frames: [2, 4],
            inpoint: 0,
            enabled: false,
            project_frames: 6,
        }
    }

    #[test]
    fn referenced_clocks_clip_exact_half_open_audio_and_multiply_parent_gains() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        let nested = root.join("nested");
        std::fs::create_dir(&nested)?;
        let tone = nested.join("tone.wav");
        wav(&tone, 10)?;
        let outer = NcfDocument::parse(
            root.join("master.nothing"),
            r#"
<scene frame-rate="24">
  <group opacity="0">
    <sequence href="nested/child.nothing" begin="1/96000s" dur="7/96000s"
              source-start="1/96000s" gain="0.5"/>
  </group>
</scene>"#
                .into(),
        )?;
        let path = nested.join("child.nothing");
        let child = Arc::new(NcfDocument::parse(
            path.clone(),
            r#"
<scene frame-rate="48000">
  <sequence href="tone.wav" begin="1f" dur="5/96000s" source-start="4/48000s" gain="0.25"/>
</scene>"#
                .into(),
        )?);
        let plan = clips(&outer, window(), &mut |reference| {
            assert_eq!(reference, path);
            Ok(Arc::clone(&child))
        })?;
        assert_eq!(
            plan,
            vec![AudioClip {
                source: tone,
                start_sample: 4001,
                source_in_sample: 4,
                samples: 3,
                gain: 0.125,
                gain_curves: vec![],
                enabled: false,
            }]
        );
        Ok(())
    }

    #[test]
    fn deep_groups_restore_the_parent_audio_clock_after_an_inline_cut() -> Result<()> {
        let directory = tempfile::tempdir()?;
        wav(&directory.path().join("tone.wav"), 4000)?;
        let document = NcfDocument::parse(
            directory.path().join("master.nothing"),
            format!(
                r#"<scene frame-rate="24">
                  <sequence begin="0f" dur="1f" source-start="0s" gain="0.5">
                    {}<sequence href="tone.wav" begin="0f" dur="1f" source-start="0s"/>{}
                  </sequence>
                  <sequence href="tone.wav" begin="1f" dur="1f" source-start="0s"/>
                </scene>"#,
                "<group>".repeat(8192),
                "</group>".repeat(8192),
            ),
        )?;
        let plan = clips(&document, window(), &mut |_| unreachable!())?;
        assert_eq!(plan.len(), 2);
        assert_eq!((plan[0].start_sample, plan[0].gain), (4000, 0.5));
        assert_eq!((plan[1].start_sample, plan[1].gain), (6000, 1.0));
        Ok(())
    }

    #[test]
    fn a_perspective_plane_keeps_its_audio_on_the_enclosing_clock() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let tone = directory.path().join("tone.wav");
        wav(&tone, 4000)?;
        let document = NcfDocument::parse(
            directory.path().join("master.nothing"),
            r#"<scene width="32" height="18" frame-rate="24" camera="shot">
  <camera id="shot" projection="perspective"/>
  <plane translate-z="1200">
    <sequence href="tone.wav" begin="1f" dur="1f" source-start="0s"/>
  </plane>
</scene>"#
                .into(),
        )?;
        document.validate()?;
        assert_eq!(
            clips(&document, window(), &mut |_| unreachable!())?,
            vec![AudioClip {
                source: tone,
                start_sample: 6000,
                source_in_sample: 0,
                samples: 2000,
                gain: 1.,
                gain_curves: vec![],
                enabled: false,
            }]
        );
        Ok(())
    }

    #[test]
    fn a_non_aligned_source_phase_is_located_on_its_cut() -> Result<()> {
        let document = NcfDocument::parse(
            "master.nothing",
            r#"
<scene frame-rate="24">
  <sequence href="tone.wav" begin="0s" dur="1f" source-start="1/96000s"/>
</scene>"#
                .into(),
        )?;
        let error = clips(&document, window(), &mut |_| unreachable!()).unwrap_err();
        let message = format!("{error:#}");
        assert!(
            message.contains("master.nothing:3:3 <sequence>"),
            "{message}"
        );
        assert!(message.contains("does not align"), "{message}");
        Ok(())
    }

    #[test]
    fn animated_gain_on_a_referenced_composition_uses_the_parent_clock() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        wav(&root.join("tone.wav"), 1000)?;
        let document = NcfDocument::parse(
            root.join("master.nothing"),
            r#"
<scene frame-rate="24">
  <sequence href="child.nothing" begin="0s" dur="1f" source-start="0s">
    <animate attributeName="gain">
      <key frame="0" value="0" ease="linear"/>
      <key frame="1" value="1"/>
    </animate>
  </sequence>
</scene>"#
                .into(),
        )?;
        let child = Arc::new(NcfDocument::parse(
            root.join("child.nothing"),
            r#"
<scene frame-rate="48">
  <sequence href="tone.wav" begin="0s" dur="1f" source-start="0s"/>
</scene>"#
                .into(),
        )?);
        let plan = clips(&document, window(), &mut |_| Ok(Arc::clone(&child)))?;
        assert_eq!(plan.len(), 1);
        let clip = &plan[0];
        assert_eq!((clip.start_sample, clip.samples), (4000, 1000));
        assert_eq!(clip.gain_curves.len(), 1);
        let gain = &clip.gain_curves[0];
        assert_eq!(gain.at_sample(4000), 0.);
        assert_eq!(gain.at_sample(4001), 1. / 2000.);
        assert_eq!(gain.at_sample(4999), 999. / 2000.);
        assert!(!clip.enabled);
        Ok(())
    }

    #[test]
    fn mixed_pcm_and_waveforms_use_each_placements_gain_at_every_sample() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        let src = root.join("source.wav");
        wav(&src, 6000)?;
        let mut wav = std::fs::read(&src)?;
        for frame in wav[44..].as_chunks_mut::<4>().0 {
            frame[..2].copy_from_slice(&8192_i16.to_le_bytes());
            frame[2..].copy_from_slice(&(-4096_i16).to_le_bytes());
        }
        std::fs::write(src, wav)?;
        std::fs::write(
            root.join("child.nothing"),
            r#"
<scene frame-rate="48">
  <sequence href="source.wav" begin="2f" dur="6f" source-start="0s" gain="0.25">
    <animate attributeName="gain">
      <key frame="2" value="1" ease="linear"/>
      <key time="1/8s" value="0.5"/>
    </animate>
  </sequence>
</scene>"#,
        )?;
        let master = root.join("master.nothing");
        let source = r#"
<scene width="48" height="40" frame-rate="24">
  <sequence begin="1f" dur="4f" source-start="1/48s" gain="0">
    <animate attributeName="gain" fill="freeze">
      <key frame="1" value="0" ease="linear"/>
      <key frame="5" value="1"/>
    </animate>
    <sequence href="child.nothing" begin="0f" dur="5f" source-start="0s" gain="0.5"/>
  </sequence>
  <sequence href="source.wav" begin="4f" dur="1f" source-start="0s" gain="0.25"/>
</scene>"#;
        std::fs::write(&master, source)?;
        let index = root.join("composition.timeline");
        std::fs::write(
            &index,
            "composition fps 32/1 size 48x40\n[0,8) V1 master.nothing\n[8,16) V1 master.nothing in 2\n",
        )?;
        let accepted = crate::Project::load(&index)?;
        // A revision changes only the two takes with an animated ancestor.
        std::fs::write(
            &master,
            source.replace(r#"frame="5" value="1""#, r#"frame="5" value="0.5""#),
        )?;
        let revision = crate::Project::load(&index)?;
        assert_eq!(accepted.audio.len(), 4);
        assert_ne!(accepted.audio[0], revision.audio[0]);
        assert_eq!(accepted.audio[1], revision.audio[1]);
        assert_ne!(accepted.audio[2], revision.audio[2]);
        assert_eq!(accepted.audio[3], revision.audio[3]);
        for (project, scale) in [(&accepted, 1.), (&revision, 0.5)] {
            let out = root.join(format!("mix-{scale}.pcm"));
            let mixed = crate::export::write_pcm(project, &out)?;
            let pcm = std::fs::read(out)?;
            assert_eq!(pcm.len(), 24_000 * 8);
            let mut peak = 0_f32;
            for (sample, frame) in pcm.as_chunks::<8>().0.iter().enumerate() {
                // The second use starts at sample 12000 and skips 3000.
                let parent = if sample < 12000 {
                    sample
                } else {
                    sample - 9000
                };
                let take = if (3000..9000).contains(&parent) {
                    let ramp = (parent - 2000) as f64 / 8000. * scale;
                    // Child time is parent time minus 1000. At child
                    // sample 6000 the gain releases to its base of .25.
                    let local = if parent < 7000 {
                        1. - (parent - 3000) as f64 / 8000.
                    } else {
                        0.25
                    };
                    ramp * 0.5 * local
                } else {
                    0.
                };
                peak = peak.max((take * 0.25) as f32);
                let other = if (8000..10000).contains(&parent) {
                    0.25
                } else {
                    0.
                };
                let expected = [0.25, -0.125].map(|v| (v * (take + other)) as f32);
                let actual =
                    [0, 4].map(|at| f32::from_le_bytes(frame[at..at + 4].try_into().unwrap()));
                assert_eq!(actual, expected, "at sample {sample}");
            }
            for (index, waveform) in mixed.waveforms.iter().enumerate() {
                let expected = if index % 2 == 0 { peak } else { 0.0625 };
                assert_eq!(waveform.iter().copied().fold(0., f32::max), expected);
            }
        }
        Ok(())
    }

    #[test]
    fn rig_gain_targets_cannot_fall_back_to_a_static_audio_mix() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        wav(&root.join("silent.wav"), 4000)?;
        for (href, child) in [
            (r#" href="silent.wav""#, ""),
            (
                "",
                r#"<sequence href="silent.wav" begin="0s" dur="1f" source-start="0s"/>"#,
            ),
            ("", ""),
        ] {
            let document = NcfDocument::parse(
                root.join("gain.nothing"),
                format!(
                    r#"<scene frame-rate="24">
  <group>
    <morph id="fade" weight="0.5"/>
    <sequence begin="0s" dur="1f" source-start="0s" gain="0"{href}>
      <morph-target morph="fade" gain="1"/>
      {child}
    </sequence>
  </group>
</scene>"#
                ),
            )?;
            let xml = document.xml();
            let sequence = xml
                .descendants()
                .find(|n| n.has_tag_name("sequence"))
                .unwrap();
            let sample = ncf::motion::Sample::new(&xml, None, &[]).map_err(anyhow::Error::msg)?;
            assert_eq!(sample.scalar(sequence, "gain", Some(1.)).unwrap(), 0.5);
            let result = clips(&document, window(), &mut |_| unreachable!());
            if href.is_empty() && child.is_empty() {
                assert!(result?.is_empty());
            } else {
                let message = format!("{:#}", result.unwrap_err());
                assert!(
                    message.contains("gain.nothing:5:7 <morph-target>"),
                    "{message}"
                );
                assert!(message.contains("rig-driven gain"), "{message}");
            }
        }
        Ok(())
    }

    #[test]
    fn only_the_final_legacy_audio_boundary_can_refuse_the_extra_ncf_sample() -> Result<()> {
        let directory = tempfile::tempdir()?;
        wav(&directory.path().join("tone.wav"), 4000)?;
        let document = NcfDocument::parse(
            directory.path().join("master.nothing"),
            r#"
<scene frame-rate="30000/1001">
  <sequence href="tone.wav" begin="0s" dur="2f" source-start="0s"/>
</scene>"#
                .into(),
        )?;
        let window = |project_frames| Window {
            fps: FrameRate(30000, 1001),
            frames: [0, 2],
            inpoint: 0,
            enabled: true,
            project_frames,
        };
        let error = clips(&document, window(2), &mut |_| unreachable!()).unwrap_err();
        let message = format!("{error:#}");
        assert!(
            message.contains("master.nothing:3:3 <sequence>"),
            "{message}"
        );
        assert!(
            message.contains("rounded project audio boundary"),
            "{message}"
        );
        let plan = clips(&document, window(3), &mut |_| unreachable!())?;
        assert_eq!(plan[0].samples, 3204);
        Ok(())
    }
}
