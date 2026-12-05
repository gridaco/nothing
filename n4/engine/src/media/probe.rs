//! What a file holds, read without placing it: for the list of a film's media
//! and for the length and size a drop needs.
use super::{IndexedVideo, animation::Animation, still::Still};
use crate::FrameRate;
use anyhow::{Context, Result, ensure};
use n4_format::ncf::ExactTime;
use serde::Deserialize;
use std::{path::Path, process::Command};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// A moving picture: a movie file, or an animated GIF or WebP.
    Movie,
    Image,
    Sound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Probe {
    pub holds: Holds,
    /// The size of a picture in pixels.
    pub size: Option<[u32; 2]>,
    /// The length in frames at the film's rate. For a movie file and a sound
    /// this is what the container states, which a decode can fall short of.
    pub frames: Option<u32>,
    /// Whether a movie carries sound.
    pub sound: bool,
}

const MOVIES: [&str; 6] = ["mp4", "mov", "m4v", "webm", "mkv", "avi"];
const SOUNDS: [&str; 9] = [
    "wav", "mp3", "m4a", "aac", "flac", "aif", "aiff", "ogg", "opus",
];
const IMAGES: [&str; 3] = ["png", "jpg", "jpeg"];
const EITHER: [&str; 2] = ["gif", "webp"];

/// What the extension of a file says it holds, before the file is opened.
pub fn recognized(path: &Path) -> bool {
    let Some(extension) = extension(path) else {
        return false;
    };
    [&MOVIES[..], &SOUNDS, &IMAGES, &EITHER]
        .iter()
        .any(|kind| kind.contains(&extension.as_str()))
}

fn extension(path: &Path) -> Option<String> {
    Some(path.extension()?.to_str()?.to_ascii_lowercase())
}

#[derive(Deserialize)]
struct Streams {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    format: Format,
}

#[derive(Deserialize)]
struct Stream {
    codec_type: String,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    duration: Option<String>,
    duration_ts: Option<i64>,
    sample_rate: Option<String>,
    channels: Option<u32>,
    start_pts: Option<i64>,
    time_base: Option<String>,
}

#[derive(Default, Deserialize)]
struct Format {
    duration: Option<String>,
    format_name: Option<String>,
}

fn streams(path: &Path) -> Result<Streams> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type,codec_name,width,height,duration,duration_ts,sample_rate,channels,start_pts,time_base:format=duration,format_name",
            "-of",
            "json",
            "-i",
        ])
        .arg(path)
        .output()
        .context("start ffprobe to read the media")?;
    ensure!(
        output.status.success(),
        "ffprobe failed on {}: {}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).context("read what ffprobe found")
}

pub(crate) fn is_sound_reference(path: &Path) -> bool {
    extension(path).is_some_and(|extension| SOUNDS.contains(&extension.as_str()))
}

/// A PCM WAV with exactly one stereo stream on the native audio grid.
pub(crate) fn ncf_pcm_wav_samples(path: &Path) -> Result<u64> {
    let found = streams(path)?;
    let name = || path.display();
    ensure!(
        found.format.format_name.as_deref() == Some("wav"),
        "{} is not a WAV file",
        name()
    );
    let [sound] = found.streams.as_slice() else {
        anyhow::bail!("{} must contain exactly one audio stream", name());
    };
    ensure!(
        sound.codec_type == "audio"
            && sound
                .codec_name
                .as_deref()
                .is_some_and(|name| name.starts_with("pcm_"))
            && sound.channels == Some(2)
            && sound.sample_rate.as_deref() == Some("48000")
            && sound.time_base.as_deref() == Some("1/48000")
            && sound.start_pts.unwrap_or(0) == 0,
        "{} needs a zero-origin stereo 48 kHz PCM stream",
        name()
    );
    sound
        .duration_ts
        .and_then(|samples| u64::try_from(samples).ok())
        .with_context(|| format!("{} does not declare its sample extent", name()))
}

fn frames(seconds: Option<&String>, fps: FrameRate) -> Option<u32> {
    let seconds: f64 = seconds?.parse().ok()?;
    let frames = (seconds * f64::from(fps.0) / f64::from(fps.1)).floor();
    (frames.is_finite() && frames >= 1.).then_some(frames.min(f64::from(u32::MAX)) as u32)
}

/// Nothing for a file whose extension is not one of a movie, an image or a sound.
pub fn probe(path: &Path, fps: FrameRate) -> Result<Option<Probe>> {
    let Some(extension) = extension(path) else {
        return Ok(None);
    };
    let extension = extension.as_str();
    if IMAGES.contains(&extension) {
        return Ok(Some(Probe {
            holds: Holds::Image,
            size: Some(crate::render::image::dimensions(path)?),
            frames: None,
            sound: false,
        }));
    }
    if EITHER.contains(&extension) {
        // One image is a still. Several are footage with a length.
        if let Ok(Some(still)) = Still::open(path) {
            return Ok(Some(Probe {
                holds: Holds::Image,
                size: Some(still.size()),
                frames: None,
                sound: false,
            }));
        }
        let animation = Animation::open(path)?.context("not a GIF or a WebP")?;
        return Ok(Some(Probe {
            holds: Holds::Movie,
            size: Some(animation.size()),
            frames: Some(animation.index(fps)?.ticks),
            sound: false,
        }));
    }
    if SOUNDS.contains(&extension) {
        let found = streams(path)?;
        ensure!(
            found.streams.iter().any(|s| s.codec_type == "audio"),
            "{} has no sound",
            path.display()
        );
        return Ok(Some(Probe {
            holds: Holds::Sound,
            size: None,
            frames: frames(found.format.duration.as_ref(), fps),
            sound: true,
        }));
    }
    if MOVIES.contains(&extension) {
        let found = streams(path)?;
        let picture = found
            .streams
            .iter()
            .find(|s| s.codec_type == "video")
            .with_context(|| format!("{} has no picture", path.display()))?;
        let size = picture.width.zip(picture.height).map(|(w, h)| [w, h]);
        return Ok(Some(Probe {
            holds: Holds::Movie,
            size,
            frames: frames(
                picture.duration.as_ref().or(found.format.duration.as_ref()),
                fps,
            ),
            sound: found.streams.iter().any(|s| s.codec_type == "audio"),
        }));
    }
    Ok(None)
}

#[derive(Clone)]
pub(crate) struct MovieExtent {
    /// The number of project frame starts the index can sample.
    pub frames: u32,
    /// The source interval ends here, possibly partway through a project frame.
    pub duration: ExactTime,
}

pub(crate) fn movie_extent(path: &Path, size: [u32; 2], fps: FrameRate) -> Result<MovieExtent> {
    let index = IndexedVideo::open(path, size[0], size[1], fps)?;
    Ok(MovieExtent {
        frames: index.frame_count(),
        duration: index.duration_seconds(),
    })
}

/// How many whole frames of the film a sound supplies, by the decode the mix reads.
pub fn sound_frames(path: &Path, fps: FrameRate) -> Result<u32> {
    let samples = crate::export::source_samples(path)?;
    let scaled = u128::from(samples) * u128::from(fps.0)
        / (u128::from(crate::export::SAMPLE_RATE) * u128::from(fps.1));
    let mut frames = u32::try_from(scaled).unwrap_or(u32::MAX);
    // A frame boundary is the nearest sample, which can lie one past the last.
    while frames > 0 && crate::export::sample_boundary(fps, frames)? > samples {
        frames -= 1;
    }
    Ok(frames)
}

/// Whether a picture of `size` fills a frame of `film` without being stretched.
pub fn same_shape(size: [u32; 2], film: [u32; 2]) -> bool {
    super::check_aspect_ratio(size, film).is_ok()
}
