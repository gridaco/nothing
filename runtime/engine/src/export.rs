//! Offline SDR delivery. Audio is addressed in samples on a stereo 48 kHz bus.
//! Pictures come from the same Engine call used for full-quality inspection.
use crate::{
    Engine, Frame, FrameRate, Project, project::storage::staged_in,
    render_policy::RenderDiagnostic, render_runtime::RenderPainter,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
};
use tempfile::NamedTempFile;

pub const SAMPLE_RATE: u32 = 48_000;
const BYTES_PER_SAMPLE_FRAME: usize = 8;
const BLOCK: usize = 8192;

// Encode sRGB into 12-bit Y'CbCr 709 before reducing its range and subsampling.
// Keep the sRGB transfer and tag it, so players that follow the tag and players
// that ignore it both show the preview. The Rec. 709 camera curve crushes shadows,
// and its tag over sRGB values changes the appearance of midtones.
const DELIVERY_COLOR: &str = "scale=out_color_matrix=bt709:out_range=full,format=yuv444p12,colorspace=iall=bt709:itrc=srgb:irange=pc:all=bt709:trc=srgb:range=tv:format=yuv420p";

#[derive(Clone, PartialEq, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AudioClip {
    pub source: PathBuf,
    pub start_sample: u64,
    pub source_in_sample: u64,
    pub samples: u64,
    #[serde(default = "unity")]
    pub gain: f32,
    /// Animated placements on the path to this source. The scalar above
    /// contains only the other, constant multipliers. NCF owns these keys.
    #[serde(skip)]
    pub gain_curves: Vec<Arc<nothing_format::ncf::SequenceGain>>,
    /// The reader clears it for a sound on a track that is switched off. The
    /// sound keeps its place in the edit and is left out of the mix.
    #[serde(
        skip_deserializing,
        default = "enabled",
        skip_serializing_if = "is_enabled"
    )]
    pub enabled: bool,
}

fn enabled() -> bool {
    true
}

fn is_enabled(enabled: &bool) -> bool {
    *enabled
}

fn unity() -> f32 {
    1.0
}

/// Quantize an absolute frame boundary once. Subtract boundaries to get interval lengths.
pub fn sample_boundary(fps: FrameRate, frame: u32) -> Result<u64> {
    ensure!(fps.0 > 0 && fps.1 > 0, "invalid audio frame rate");
    let scaled = u128::from(frame) * u128::from(fps.1) * u128::from(SAMPLE_RATE);
    u64::try_from((scaled + u128::from(fps.0 / 2)) / u128::from(fps.0))
        .context("timeline exceeds the sample clock")
}

pub(crate) fn validate_audio(clips: &[AudioClip], fps: FrameRate, frames: u32) -> Result<()> {
    let end = sample_boundary(fps, frames)?;
    for clip in clips {
        ensure!(
            clip.gain.is_finite() && clip.gain >= 0.0,
            "invalid audio gain"
        );
        ensure!(clip.samples > 0, "audio clip has no samples");
        ensure!(
            clip.start_sample
                .checked_add(clip.samples)
                .is_some_and(|n| n <= end),
            "audio clip exceeds the project"
        );
        clip.source_in_sample
            .checked_add(clip.samples)
            .context("audio source range overflow")?;
    }
    Ok(())
}

fn check_source_range(clip: &AudioClip, available: u64) -> Result<()> {
    ensure!(
        clip.source_in_sample
            .checked_add(clip.samples)
            .is_some_and(|end| end <= available),
        "audio trim exceeds {} ({} available samples)",
        clip.source.display(),
        available
    );
    Ok(())
}

/// Counts use the same decoder and sample-rate conversion as export. The initial check
/// decodes each new source once. Subsequent trim and gain changes only read file metadata.
#[derive(Default)]
pub(crate) struct AudioSourceLengths {
    sources: HashMap<PathBuf, SourceLength>,
}

#[derive(Clone)]
struct SourceLength {
    bytes: u64,
    modified: std::time::SystemTime,
    samples: u64,
}

impl AudioSourceLengths {
    pub(crate) fn validate(&mut self, clips: &[AudioClip]) -> Result<()> {
        let mut next = HashMap::new();
        for clip in clips {
            let length = match next.entry(clip.source.clone()) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let file = std::fs::metadata(&clip.source)
                        .with_context(|| format!("inspect audio {}", clip.source.display()))?;
                    ensure!(
                        file.is_file(),
                        "expected audio file {}",
                        clip.source.display()
                    );
                    let bytes = file.len();
                    let modified = file.modified()?;
                    let known = self
                        .sources
                        .get(&clip.source)
                        .filter(|prior| prior.bytes == bytes && prior.modified == modified);
                    let length = match known {
                        Some(prior) => prior.clone(),
                        None => SourceLength {
                            bytes,
                            modified,
                            samples: PcmSource::open(&clip.source)?.samples,
                        },
                    };
                    e.insert(length)
                }
            };
            check_source_range(clip, length.samples)?;
        }
        self.sources = next;
        Ok(())
    }
}

struct PcmSource {
    file: File,
    samples: u64,
}

impl PcmSource {
    fn open(path: &Path) -> Result<Self> {
        let file = tempfile::tempfile()?;
        #[cfg(feature = "host-audio")]
        crate::media::process::check()?;
        let result = crate::media::process::wait(
            crate::media::process::tool("ffmpeg", "ffmpeg")?
                .args(["-nostdin", "-v", "error", "-xerror", "-i"])
                .arg(path)
                .args([
                    "-map", "0:a:0", "-vn", "-ar", "48000", "-ac", "2", "-f", "f32le", "pipe:1",
                ])
                .stdout(file.try_clone()?)
                .stderr(Stdio::piped())
                .spawn()?,
        )?;
        ensure!(
            result.status.success(),
            "decode audio {}: {}",
            path.display(),
            String::from_utf8_lossy(&result.stderr)
        );
        let size = file.metadata()?.len();
        ensure!(
            size % BYTES_PER_SAMPLE_FRAME as u64 == 0,
            "incomplete decoded sample frame"
        );
        Ok(Self {
            file,
            samples: size / BYTES_PER_SAMPLE_FRAME as u64,
        })
    }
}

/// How many samples of the mix clock a file supplies, by the decode the mix reads.
pub(crate) fn source_samples(path: &Path) -> Result<u64> {
    Ok(PcmSource::open(path)?.samples)
}

/// What writing a mix learned about its sounds.
pub struct Mix {
    /// How many samples each source can supply.
    pub sources: HashMap<PathBuf, u64>,
    /// The loudest sample of each stretch of each clip, in the order of the
    /// project's sounds and with the clip's gain. A clip on a track that is
    /// switched off has one too, though the mix leaves it out.
    pub waveforms: Vec<Vec<f32>>,
}

/// One peak for about every hundredth of a second, and no more than a clip can show.
fn waveform_bins(samples: u64) -> u64 {
    samples.div_ceil(480).clamp(1, 1024)
}

/// Write a new raw stereo f32le mix for a playback instrument or the offline encoder.
/// Source PCM is spooled once per asset, with bounded working memory for mixing and seeking.
pub fn write_pcm(project: &Project, out: &Path) -> Result<Mix> {
    project.validate()?;
    let mut sources = HashMap::new();
    for clip in &project.audio {
        let src = match sources.entry(&clip.source) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(PcmSource::open(&clip.source)?)
            }
        };
        check_source_range(clip, src.samples)?;
    }

    let end = sample_boundary(project.fps, project.duration()?)?;
    let mut staging = staged_in(parent_dir(out))?;
    let mut bytes = vec![0u8; BLOCK * BYTES_PER_SAMPLE_FRAME];
    let mut mix = vec![0.0_f64; BLOCK * 2];
    let mut waveforms: Vec<Vec<f32>> = project
        .audio
        .iter()
        .map(|clip| vec![0.0; waveform_bins(clip.samples) as usize])
        .collect();
    let mut start = 0;
    while start < end {
        #[cfg(feature = "host-audio")]
        crate::media::process::check()?;
        let count = (end - start).min(BLOCK as u64) as usize;
        mix[..count * 2].fill(0.0);
        let stop = start + count as u64;
        for (clip, peaks) in project.audio.iter().zip(&mut waveforms) {
            let first = start.max(clip.start_sample);
            let last = stop.min(clip.start_sample + clip.samples);
            if first >= last {
                continue;
            }
            let source = &mut sources
                .get_mut(&clip.source)
                .context("missing PCM source")?
                .file;
            let source_sample = clip.source_in_sample + (first - clip.start_sample);
            source.seek(SeekFrom::Start(
                source_sample * BYTES_PER_SAMPLE_FRAME as u64,
            ))?;
            let slice = &mut bytes[..(last - first) as usize * BYTES_PER_SAMPLE_FRAME];
            source.read_exact(slice)?;
            let offset = (first - start) as usize * 2;
            let bins = peaks.len() as u64;
            let into_clip = first - clip.start_sample;
            for (i, frame) in slice.as_chunks::<8>().0.iter().enumerate() {
                let sample = first + i as u64;
                let mut gain = f64::from(clip.gain);
                for curve in &clip.gain_curves {
                    gain *= curve.at_sample(sample);
                }
                ensure!(
                    (gain as f32).is_finite() && (gain == 0. || gain as f32 > 0.),
                    "{}: combined gain at sample {sample} does not fit the native mix",
                    clip.source.display()
                );
                let bin = ((into_clip + i as u64) * bins / clip.samples) as usize;
                for (channel, bytes) in frame.as_chunks::<4>().0.iter().enumerate() {
                    let value = f64::from(f32::from_le_bytes(*bytes)) * gain;
                    peaks[bin] = peaks[bin].max(value.abs() as f32);
                    if clip.enabled {
                        mix[offset + 2 * i + channel] += value;
                    }
                }
            }
        }
        let encoded = &mut bytes[..count * BYTES_PER_SAMPLE_FRAME];
        for (dst, value) in encoded.as_chunks_mut::<4>().0.iter_mut().zip(&mix) {
            *dst = (*value as f32).clamp(-1.0, 1.0).to_le_bytes();
        }
        staging.write_all(encoded)?;
        start = stop;
    }
    staging
        .persist_noclobber(out)
        .with_context(|| format!("publish PCM {}", out.display()))?;
    Ok(Mix {
        sources: sources
            .into_iter()
            .map(|(path, source)| (path.clone(), source.samples))
            .collect(),
        waveforms,
    })
}

fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

#[derive(Debug, Serialize)]
pub struct ExportDiagnostic {
    pub diagnostic: RenderDiagnostic,
    /// Half-open ranges of output frame indexes.
    pub ranges: Vec<[u32; 2]>,
}

#[derive(Debug, Serialize)]
pub struct ExportReport {
    pub frames: u32,
    pub audio_sample_frames: u64,
    pub audio_sample_rate: u32,
    /// SHA-256 over all input RGBA frames fed to the encoder before chroma/transfer conversion.
    pub rgba_sha256: String,
    pub painter: Option<RenderPainter>,
    pub diagnostics: Vec<ExportDiagnostic>,
}

pub fn write_mp4(engine: &mut Engine, out: &Path) -> Result<ExportReport> {
    write_mp4_with_progress(engine, out, None, |_| Ok(()))
}

/// Use the accepted mix when the caller already prepared this revision's audio.
/// The checkpoint can stop the encode between pictures or before publication.
pub(crate) fn write_mp4_with_progress(
    engine: &mut Engine,
    out: &Path,
    prepared_audio: Option<&Path>,
    mut checkpoint: impl FnMut(u32) -> Result<()>,
) -> Result<ExportReport> {
    write_movie(engine, out, prepared_audio, &mut checkpoint)
        .map_err(|error| crate::render_policy::into_failure(error, "delivery_failed", "delivery"))
}

fn write_movie(
    engine: &mut Engine,
    out: &Path,
    prepared_audio: Option<&Path>,
    mut checkpoint: impl FnMut(u32) -> Result<()>,
) -> Result<ExportReport> {
    let [width, height] = engine.project.size;
    ensure!(
        width % 2 == 0 && height % 2 == 0,
        "4:2:0 export needs even dimensions"
    );
    ensure!(!out.exists(), "output already exists: {}", out.display());
    let fps = engine.project.fps;
    let frames = engine.project.duration()?;
    let samples = sample_boundary(fps, frames)?;
    checkpoint(0)?;
    let work;
    let audio = if let Some(path) = prepared_audio {
        path.to_path_buf()
    } else {
        work = tempfile::tempdir()?;
        let path = work.path().join("timeline.f32le");
        write_pcm(&engine.project, &path).map_err(|error| {
            crate::render_policy::into_failure(error, "audio_prepare_failed", "prepare")
        })?;
        path
    };
    let ((movie, digest), painter, diagnostics) = render_delivery(
        |number| {
            checkpoint(number)?;
            // Movie delivery requires a Final from path-traced scenes.
            engine.render_final(number).map(|(frame, _)| frame)
        },
        |render| {
            encode_attempt([width, height], fps, frames, &audio, out, |number| {
                Ok(render(number)?.rgba)
            })
        },
    )?;
    checkpoint(frames)?;
    movie
        .persist_noclobber(out)
        .with_context(|| format!("publish {}", out.display()))?;
    Ok(ExportReport {
        frames,
        audio_sample_frames: samples,
        audio_sample_rate: SAMPLE_RATE,
        rgba_sha256: digest,
        painter,
        diagnostics,
    })
}

/// The frame at which a delivery stopped.
#[derive(Debug)]
struct DeliveryFrame {
    /// In the project.
    number: u32,
    /// In the output.
    index: u32,
}

impl std::fmt::Display for DeliveryFrame {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "render frame {}", self.number)
    }
}

/// Failed render samples have a known output index even though no movie was published.
pub fn failure_diagnostics(error: &anyhow::Error) -> Vec<ExportDiagnostic> {
    let ranges = error
        .downcast_ref::<DeliveryFrame>()
        .map(|frame| vec![[frame.index, frame.index + 1]])
        .unwrap_or_default();
    crate::render_policy::diagnostics(error)
        .into_iter()
        .map(|diagnostic| ExportDiagnostic {
            diagnostic,
            ranges: ranges.clone(),
        })
        .collect()
}

/// Render every frame of an output once, and note which diagnostics belong to
/// which frames. The staging callback asks for the project's frames in the order
/// of the output. It owns its temporary output and discards it on error.
pub fn render_delivery<T>(
    mut render: impl FnMut(u32) -> Result<Frame>,
    stage: impl FnOnce(&mut dyn FnMut(u32) -> Result<Frame>) -> Result<T>,
) -> Result<(T, Option<RenderPainter>, Vec<ExportDiagnostic>)> {
    let mut painter = None;
    let mut diagnostics: Vec<ExportDiagnostic> = Vec::new();
    let mut rendered = 0;
    let delivery = stage(&mut |number| {
        let index = rendered;
        rendered += 1;
        let frame = render(number)
            .map_err(|error| {
                crate::render_policy::into_failure(error, "delivery_sample_failed", "render")
            })
            .context(DeliveryFrame { number, index })?;
        painter = frame.render.painter;
        for diagnostic in &frame.diagnostics {
            if let Some(entry) = diagnostics
                .iter_mut()
                .find(|entry| entry.diagnostic == *diagnostic)
            {
                let last = entry
                    .ranges
                    .last_mut()
                    .expect("diagnostic starts with a range");
                if last[1] == index {
                    last[1] += 1;
                } else if last[1] < index {
                    entry.ranges.push([index, index + 1]);
                }
            } else {
                diagnostics.push(ExportDiagnostic {
                    diagnostic: diagnostic.clone(),
                    ranges: vec![[index, index + 1]],
                });
            }
        }
        Ok(frame)
    })?;
    Ok((delivery, painter, diagnostics))
}

fn encode_attempt(
    [width, height]: [u32; 2],
    fps: FrameRate,
    frames: u32,
    audio: &Path,
    out: &Path,
    mut render_rgba: impl FnMut(u32) -> Result<Arc<Vec<u8>>>,
) -> Result<(NamedTempFile, String)> {
    let mut encoder = crate::media::process::tool("ffmpeg-nothing-export", "ffmpeg")?;
    let movie = staged_in(parent_dir(out))?;
    let mut errors = tempfile::tempfile()?;
    let mut child = encoder
        .args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-xerror",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            &format!("{width}x{height}"),
            "-framerate",
            &format!("{}/{}", fps.0, fps.1),
            "-i",
            "pipe:0",
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-i",
        ])
        .arg(audio)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-vf",
            DELIVERY_COLOR,
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "17",
            "-color_range",
            "tv",
            "-colorspace",
            "bt709",
            "-color_trc",
            "iec61966-2-1",
            "-color_primaries",
            "bt709",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ])
        .arg(movie.path())
        // Hash the original RGBA packets from the one mapped video stream.
        .args([
            "-map", "0:v:0", "-c:v", "copy", "-f", "hash", "-hash", "sha256", "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(errors.try_clone()?)
        .spawn()
        .with_context(|| {
            format!(
                "start FFmpeg delivery encoder {}",
                Path::new(encoder.get_program()).display()
            )
        })?;
    let fed = (|| -> Result<std::io::Result<()>> {
        let mut pipe = child.stdin.take().context("encoder input closed")?;
        for number in 0..frames {
            let rgba = render_rgba(number)?;
            if let Err(error) = pipe.write_all(&rgba) {
                return Ok(Err(error));
            }
        }
        Ok(Ok(()))
    })();
    if !matches!(fed, Ok(Ok(()))) {
        let _ = child.kill();
    }
    let output = child.wait_with_output()?;
    errors.rewind()?;
    let mut diagnostic = String::new();
    errors.read_to_string(&mut diagnostic)?;
    // A frame that can't be rendered isn't the encoder's fault.
    fed?.with_context(|| format!("encode frame stream: {diagnostic}"))?;
    ensure!(
        output.status.success(),
        "FFmpeg delivery failed: {diagnostic}"
    );
    let digest = std::str::from_utf8(&output.stdout)?
        .trim()
        .strip_prefix("SHA256=")
        .context("encoder did not return RGBA stream digest")?;
    ensure!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid RGBA digest"
    );
    Ok((movie, digest.into()))
}

#[test]
fn delivery_digest_matches_the_raw_rgba_input() -> Result<()> {
    let work = tempfile::tempdir()?;
    let audio = work.path().join("silent.f32le");
    let fps = FrameRate(24, 1);
    let frames = 2;
    let samples = sample_boundary(fps, frames)? as usize;
    std::fs::write(&audio, vec![0; samples * BYTES_PER_SAMPLE_FRAME])?;
    let colors = [[255, 0, 0, 255], [0, 0, 255, 255]];
    let (_, digest) = encode_attempt(
        [16, 16],
        fps,
        frames,
        &audio,
        &work.path().join("movie.mp4"),
        |number| Ok(Arc::new(colors[number as usize].repeat(16 * 16))),
    )?;
    assert_eq!(
        digest,
        "47c115548380fad8ce9a00f975f3a9d2adfb9471f19743c9b5ec39840f92dda0"
    );
    Ok(())
}

/// An encoder that fails says why, whether it still takes frames or not.
#[test]
fn an_encoder_that_fails_is_named_with_its_words() -> Result<()> {
    let work = tempfile::tempdir()?;
    let audio = work.path().join("silent.f32le");
    std::fs::write(&audio, vec![0; BYTES_PER_SAMPLE_FRAME])?;
    // It can't halve the colors of an odd height.
    let size = [16, 15];
    for frames in [1, 400] {
        let error = encode_attempt(
            size,
            FrameRate(24, 1),
            frames,
            &audio,
            &work.path().join("movie.mp4"),
            |_| Ok(Arc::new(vec![255; 16 * 15 * 4])),
        )
        .expect_err("the height is odd");
        let words = format!("{error:#}");
        let is_named = ["encode frame stream: ", "FFmpeg delivery failed: "]
            .iter()
            .any(|name| words.starts_with(name));
        ensure!(is_named && words.contains("16x15"), "{words}");
    }
    Ok(())
}

#[test]
fn delivery_keeps_the_previews_colors() -> Result<()> {
    let work = tempfile::tempdir()?;
    let audio = work.path().join("silent.f32le");
    let fps = FrameRate(24, 1);
    let colors: [[u8; 3]; 5] = [
        [10, 10, 10],
        [20, 22, 39],
        [40, 40, 40],
        [128, 128, 128],
        [196, 165, 107],
    ];
    let frames = colors.len() as u32;
    let samples = sample_boundary(fps, frames)? as usize;
    std::fs::write(&audio, vec![0; samples * BYTES_PER_SAMPLE_FRAME])?;
    let (movie, _) = encode_attempt(
        [64, 64],
        fps,
        frames,
        &audio,
        &work.path().join("movie.mp4"),
        |number| {
            let [r, g, b] = colors[number as usize];
            Ok(Arc::new([r, g, b, 255].repeat(64 * 64)))
        },
    )?;
    // A player that ignores the transfer tag shows these bytes as they are.
    let plain = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(movie.path())
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .output()?;
    ensure!(
        plain.status.success(),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
    // Nothing's own reader follows the tag, so an export can return as footage.
    let source = crate::media::IndexedVideo::open(movie.path(), 64, 64, fps)?;
    let mut reader = crate::media::VideoReader::default();
    let center = 4 * (32 * 64 + 32);
    for (number, color) in colors.iter().enumerate() {
        let (followed, _) = reader.read(&source, number as u32)?;
        let ignored = &plain.stdout[number * 4 * 64 * 64..];
        for shown in [&followed.rgba[center..], &ignored[center..]] {
            assert!(
                shown.iter().zip(color).all(|(a, b)| a.abs_diff(*b) <= 2),
                "{color:?} was delivered as {:?}",
                &shown[..3]
            );
        }
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::{
        RENDER_TEST_ARTWORK_FAILURE, RENDER_TEST_READBACK_LOSSES,
        render_policy::RenderPolicy,
        render_runtime::RenderBackend,
        render_snapshot::{SnapshotSource, SourceSnapshot},
    };

    #[test]
    fn a_movie_is_published_whole_or_not_at_all() -> Result<()> {
        let work = tempfile::tempdir()?;
        let scene = work.path().join("source.nothing");
        std::fs::write(
            &scene,
            r##"<scene width="16" height="16" frame-rate="24">
                <sequence begin="0f" dur="2f" source-start="0s">
                    <shape><rect width="16" height="16"/>
                    <fill><paint><solid color="#00FF00FF"/></paint></fill></shape>
                </sequence>
            </scene>"##,
        )?;
        let source = SourceSnapshot::open(&scene, &SnapshotSource::Project)?;
        let mut engine =
            source.prepare_with_policy(RenderBackend::Metal, RenderPolicy::BestEffort)?;
        let clean = write_mp4(&mut engine, &work.path().join("clean.mp4"))?;
        assert_eq!(clean.painter, Some(RenderPainter::Gpu));
        assert!(clean.diagnostics.is_empty());

        // A device that is lost on the way changes nothing in the movie.
        let path = work.path().join("movie.mp4");
        let mut requested = Vec::new();
        let report = write_mp4_with_progress(&mut engine, &path, None, |number| {
            assert!(!path.exists());
            if number == 1 {
                RENDER_TEST_READBACK_LOSSES.set(1);
            }
            requested.push(number);
            Ok(())
        })?;
        assert_eq!(requested, [0, 0, 1, 2]);
        assert_eq!(report.rgba_sha256, clean.rgba_sha256);
        assert_eq!(report.diagnostics.len(), 1);
        assert_eq!(
            report.diagnostics[0].diagnostic.recovery.as_deref(),
            Some("device_recreated")
        );
        assert_eq!(report.diagnostics[0].ranges, [[1, 2]]);
        // Others can open the film like any new file.
        let permissions = |file: &Path| std::fs::metadata(file).map(|file| file.permissions());
        assert_eq!(permissions(&path)?, permissions(&scene)?);

        // A frame that can't be painted ends it, under either policy.
        for policy in [RenderPolicy::BestEffort, RenderPolicy::Strict] {
            let mut engine = source.prepare_with_policy(RenderBackend::Metal, policy)?;
            let path = work.path().join("failed.mp4");
            RENDER_TEST_ARTWORK_FAILURE.set(Some(1));
            let error = write_mp4(&mut engine, &path).expect_err("a frame failed");
            let diagnostics = failure_diagnostics(&error);
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].ranges, [[1, 2]]);
            assert_eq!(diagnostics[0].diagnostic.code, "gpu_artwork_failed");
            // The encoder did nothing wrong, so it isn't named.
            let words = format!("{error:#}");
            assert!(words.starts_with("render frame 1: [gpu_"), "{words}");
            assert!(!path.exists());
        }

        let published = std::fs::read(&path)?;
        assert!(write_mp4(&mut engine, &path).is_err());
        assert_eq!(std::fs::read(&path)?, published);

        let cancelled = work.path().join("cancelled.mp4");
        let error = write_mp4_with_progress(&mut engine, &cancelled, None, |number| {
            ensure!(number == 0, "cancel after the first staged frame");
            Ok(())
        })
        .expect_err("the checkpoint cancels delivery");
        assert!(format!("{error:#}").contains("cancel after the first staged frame"));
        assert!(!cancelled.exists());
        Ok(())
    }
}
