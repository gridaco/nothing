//! What a file holds, read without placing it: for the list of a film's media
//! and for the length and size a drop needs.
use super::{
    IndexedVideo,
    animation::Animation,
    movie::FrameProbeMode,
    still::{self, Still},
};
use crate::FrameRate;
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::ExactTime;
use serde::Deserialize;
use std::path::Path;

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

/// Refuse special files before an NCF reader can block inside an ordinary file open.
/// An absent or inaccessible source keeps the diagnostic from its normal reader.
pub(crate) fn check_regular_file(path: &Path) -> Result<()> {
    ensure!(
        path.metadata().map_or(true, |metadata| metadata.is_file()),
        "{} is not a regular file",
        path.display()
    );
    Ok(())
}

#[derive(Deserialize)]
struct Streams {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    format: Format,
    #[serde(default)]
    program_version: serde_json::Value,
    #[serde(default)]
    library_versions: serde_json::Value,
}

impl Streams {
    fn frame_probe_mode(&self, codec: Option<&str>) -> FrameProbeMode {
        // Ask the metadata probe for its own version. This keeps the capability
        // bound to the executable that identified the stream, including when a
        // host supplies a different ffprobe on PATH.
        let qualified_program = self.program_version["version"]
            .as_str()
            .is_some_and(|version| {
                let mut parts = version.split('.');
                parts.next() == Some("9") && parts.next() == Some("1")
            });
        let qualified_codec_library = self.library_versions.as_array().is_some_and(|versions| {
            versions.iter().any(|library| {
                library["name"].as_str() == Some("libavcodec")
                    && library["major"].as_u64() == Some(63)
                    && library["minor"].as_u64() == Some(24)
            })
        });
        if codec == Some("h264") && qualified_program && qualified_codec_library {
            FrameProbeMode::SkipLoopFilter
        } else {
            FrameProbeMode::Full
        }
    }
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
    #[cfg(all(feature = "host-audio", feature = "native-decode"))]
    #[serde(flatten)]
    opening: OpeningFields,
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
#[derive(Deserialize)]
pub(super) struct OpeningFields {
    pub(super) coded_width: Option<u32>,
    pub(super) coded_height: Option<u32>,
    pub(super) sample_aspect_ratio: Option<String>,
    #[serde(default)]
    pub(super) side_data_list: Vec<super::movie::SideData>,
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
pub(super) struct OpeningHeader {
    pub(super) codec: Option<String>,
    pub(super) width: Option<u32>,
    pub(super) height: Option<u32>,
    pub(super) time_base: Option<String>,
    pub(super) fields: OpeningFields,
    pub(super) iso_media: bool,
    pub(super) sound: bool,
    pub(super) mode: FrameProbeMode,
}

#[derive(Default, Deserialize)]
struct Format {
    duration: Option<String>,
    format_name: Option<String>,
}

const STREAM_ENTRIES: &str = "stream=codec_type,codec_name,width,height,duration,duration_ts,sample_rate,channels,start_pts,time_base:format=duration,format_name";
const VERSION_ENTRIES: &str = ":program_version=version:library_version=name,major,minor";

fn streams(path: &Path) -> Result<Streams> {
    read_streams(path, STREAM_ENTRIES, false)
}

fn read_streams(path: &Path, entries: &str, include_version: bool) -> Result<Streams> {
    let entries = if include_version {
        std::borrow::Cow::Owned(format!("{entries}{VERSION_ENTRIES}"))
    } else {
        std::borrow::Cow::Borrowed(entries)
    };
    let output = super::process::output(
        super::process::tool("ffprobe", "ffprobe")?
            .args([
                "-v",
                "error",
                "-show_entries",
                &entries,
                "-of",
                "json",
                "-i",
            ])
            .arg(path),
    )
    .context("start ffprobe to read the media")?;
    ensure!(
        output.status.success(),
        "ffprobe failed on {}: {}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).context("read what ffprobe found")
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
pub(super) fn is_movie_reference(path: &Path) -> bool {
    extension(path).is_some_and(|ext| MOVIES.contains(&ext.as_str()))
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
pub(super) fn opening_header(path: &Path) -> Result<OpeningHeader> {
    let mut found = read_streams(
        path,
        "stream=codec_type,codec_name,width,height,coded_width,coded_height,time_base,sample_aspect_ratio:stream_side_data=rotation:format=format_name",
        true,
    )?;
    let sound = found
        .streams
        .iter()
        .any(|stream| stream.codec_type == "audio");
    let video = found
        .streams
        .iter()
        .position(|stream| stream.codec_type == "video")
        .with_context(|| format!("{} has no picture", path.display()))?;
    let video = found.streams.swap_remove(video);
    let mode = found.frame_probe_mode(video.codec_name.as_deref());
    Ok(OpeningHeader {
        codec: video.codec_name,
        width: video.width,
        height: video.height,
        time_base: video.time_base,
        fields: video.opening,
        iso_media: found.format.format_name.as_deref() == Some("mov,mp4,m4a,3gp,3g2,mj2"),
        sound,
        mode,
    })
}

pub(crate) fn is_sound_reference(path: &Path) -> bool {
    extension(path).is_some_and(|extension| SOUNDS.contains(&extension.as_str()))
}

/// A PCM WAV with exactly one stereo stream on the native audio grid.
pub(crate) fn ncf_pcm_wav_samples(path: &Path) -> Result<u64> {
    check_regular_file(path)?;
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
#[cfg(feature = "host-audio")]
pub fn probe(path: &Path, fps: FrameRate) -> Result<Option<Probe>> {
    Ok(probe_media(path, fps, false)?.map(|(metadata, _)| metadata))
}

pub(crate) fn probe_admission(
    path: &Path,
    fps: FrameRate,
) -> Result<Option<(Probe, FrameProbeMode)>> {
    probe_media(path, fps, true)
}

fn probe_media(
    path: &Path,
    fps: FrameRate,
    admit: bool,
) -> Result<Option<(Probe, FrameProbeMode)>> {
    let full = |probe| Ok(Some((probe, FrameProbeMode::Full)));
    let Some(extension) = extension(path) else {
        return Ok(None);
    };
    let extension = extension.as_str();
    if IMAGES.contains(&extension) {
        return full(Probe {
            holds: Holds::Image,
            size: Some(still::size(path)?),
            frames: None,
            sound: false,
        });
    }
    if EITHER.contains(&extension) {
        // One image is a still. Several are footage with a length.
        if let Ok(Some(still)) = Still::open(path) {
            return full(Probe {
                holds: Holds::Image,
                size: Some(still.size()),
                frames: None,
                sound: false,
            });
        }
        let animation = Animation::open(path)?.context("not a GIF or a WebP")?;
        return full(Probe {
            holds: Holds::Movie,
            size: Some(animation.size()),
            frames: Some(animation.index(fps)?.ticks),
            sound: false,
        });
    }
    if SOUNDS.contains(&extension) {
        let found = streams(path)?;
        ensure!(
            found.streams.iter().any(|s| s.codec_type == "audio"),
            "{} has no sound",
            path.display()
        );
        return full(Probe {
            holds: Holds::Sound,
            size: None,
            frames: frames(found.format.duration.as_ref(), fps),
            sound: true,
        });
    }
    if MOVIES.contains(&extension) {
        let found = read_streams(path, STREAM_ENTRIES, admit)?;
        let picture = found
            .streams
            .iter()
            .find(|s| s.codec_type == "video")
            .with_context(|| format!("{} has no picture", path.display()))?;
        let size = picture.width.zip(picture.height).map(|(w, h)| [w, h]);
        let mode = found.frame_probe_mode(picture.codec_name.as_deref());
        return Ok(Some((
            Probe {
                holds: Holds::Movie,
                size,
                frames: frames(
                    picture.duration.as_ref().or(found.format.duration.as_ref()),
                    fps,
                ),
                sound: found.streams.iter().any(|s| s.codec_type == "audio"),
            },
            mode,
        )));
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

impl MovieExtent {
    pub(crate) fn from_index(index: &IndexedVideo) -> Self {
        Self {
            frames: index.frame_count(),
            duration: index.duration_seconds(),
        }
    }
}

pub(crate) fn movie_extent(path: &Path, size: [u32; 2], fps: FrameRate) -> Result<MovieExtent> {
    let index = IndexedVideo::open(path, size[0], size[1], fps)?;
    Ok(MovieExtent::from_index(&index))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn an_image_is_as_large_as_it_shows_even_if_no_scene_can_show_it() -> Result<()> {
        let image = |width, exif: Option<&[u8]>| -> Result<Vec<u8>> {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, width, 2);
            encoder.set_color(png::ColorType::Grayscale);
            let mut writer = encoder.write_header()?;
            if let Some(exif) = exif {
                writer.write_chunk(png::chunk::eXIf, exif)?;
            }
            writer.write_image_data(&vec![0; width as usize * 2])?;
            writer.finish()?;
            Ok(bytes)
        };
        let folder = tempfile::tempdir()?;
        let probe = |name: &str, bytes: &[u8]| -> Result<Probe> {
            let path = folder.path().join(name);
            fs::write(&path, bytes)?;
            Ok(probe_admission(&path, FrameRate(24, 1))?
                .expect("an image")
                .0)
        };
        let expected = |size| Probe {
            holds: Holds::Image,
            size: Some(size),
            frames: None,
            sound: false,
        };
        assert_eq!(probe("plain.png", &image(3, None)?)?, expected([3, 2]));
        // This one is stored lying on its side.
        let turned = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let turned = image(3, Some(turned))?;
        assert_eq!(probe("turned.png", &turned)?, expected([2, 3]));
        // Its name is wrong and its end is missing.
        let cut = &turned[..turned.len() - 12];
        assert_eq!(probe("photo.jpg", cut)?, expected([2, 3]));

        let widest = crate::MAX_SURFACE_DIMENSION;
        assert_eq!(
            probe("wide.png", &image(widest, None)?)?,
            expected([widest, 2])
        );
        assert!(probe("wider.png", &image(widest + 1, None)?).is_err());
        let error = probe("words.png", b"not an image").unwrap_err();
        assert!(format!("{error:#}").contains("words.png"), "{error:#}");
        Ok(())
    }

    #[test]
    fn only_the_qualified_runtime_and_actual_h264_stream_skip_deblocking() -> Result<()> {
        let metadata = |version, minor| -> Result<Streams> {
            Ok(serde_json::from_value(serde_json::json!({
                "program_version": { "version": version },
                "library_versions": [{ "name": "libavcodec", "major": 63, "minor": minor }],
            }))?)
        };
        assert_eq!(
            metadata("9.1", 24)?.frame_probe_mode(Some("h264")),
            FrameProbeMode::SkipLoopFilter,
        );
        assert_eq!(
            metadata("9.1.2", 24)?.frame_probe_mode(Some("h264")),
            FrameProbeMode::SkipLoopFilter,
        );
        for (version, minor, codec) in [
            ("9.2", 24, Some("h264")),
            ("9.1", 25, Some("h264")),
            ("9.1", 24, Some("hevc")),
            ("9.1", 24, None),
        ] {
            assert_eq!(
                metadata(version, minor)?.frame_probe_mode(codec),
                FrameProbeMode::Full
            );
        }
        assert_eq!(
            serde_json::from_str::<Streams>("{}")?.frame_probe_mode(Some("h264")),
            FrameProbeMode::Full
        );
        Ok(())
    }
}
