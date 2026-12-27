//! FFmpeg stream admission, indexed movie timing and decoding through the CLI or native library.
use super::PresentationIndex;
use crate::{
    FrameRate,
    render_policy::{RenderDiagnostic, RenderFailure, RenderSourceLocation, SOURCE_COLOR_ASSUMED},
};
use anyhow::{Context, Result, ensure};
use nothing_picture::{Alpha, Format};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(not(feature = "native-decode"))]
use std::{
    io::Read,
    process::{Child, ChildStdout, Stdio},
};
#[cfg(feature = "host-audio")]
use {super::IndexedVideo, nothing_format::ncf::ExactTime, nothing_picture::Pixels};
#[cfg(all(feature = "host-audio", feature = "native-decode"))]
use {
    super::{probe::OpeningHeader, process::StreamingProbe},
    serde::de::{DeserializeSeed, Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor},
    std::{
        fmt,
        io::{BufRead, BufReader},
        sync::{
            Arc,
            mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
        },
        thread,
        time::Duration,
    },
};

pub(super) struct Movie {
    pub(super) path: PathBuf,
    stamp: crate::project_watch::FileStamp,
    /// The filters that make sRGB of every picture, in the size that is asked
    /// for. Without them pictures stay as the movie holds them, and the graphics
    /// card finds out their colors. No processor does that in time for large ones.
    pub(super) filter: Option<String>,
    pub(super) color_notice: Option<RenderDiagnostic>,
    pub(super) decode_threads: u8,
    pub(super) keyframes: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameProbeMode {
    Full,
    /// The probe consumes only decoded metadata. Keep H.264 slice decoding
    /// and error detection, and skip its in-loop pixel filter.
    SkipLoopFilter,
}

impl FrameProbeMode {
    const FILTER_OPTION: &str = "skip_loop_filter:v:0";

    fn option_unavailable(self, output: &std::process::Output) -> bool {
        if self != Self::SkipLoopFilter || output.status.success() {
            return false;
        }
        // Match an option parser failure before the input opens. A decoder or
        // authored source failure must keep its original diagnostic.
        let stderr = String::from_utf8_lossy(&output.stderr);
        matches!(
            stderr.lines().find(|line| !line.trim().is_empty()),
            Some(
                "Failed to set value 'all' for option 'skip_loop_filter:v:0': Option not found"
                    | "Unrecognized option 'skip_loop_filter:v:0'."
            )
        )
    }
}

#[cfg(not(feature = "native-decode"))]
pub(super) struct MovieCursor {
    child: Child,
    stdout: ChildStdout,
    next: u32,
}

#[cfg(not(feature = "native-decode"))]
impl Drop for MovieCursor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Movie {
    pub(super) fn open(
        path: &Path,
        requested: Option<[u32; 2]>,
        fps: FrameRate,
        mode: FrameProbeMode,
    ) -> Result<(Self, PresentationIndex, [u32; 2])> {
        let path = path
            .canonicalize()
            .with_context(|| format!("open {}", path.display()))?;
        let stamp = crate::project_watch::stamp(&path).context("read movie identity")?;
        let probe = blocking_frame_probe(&path, &stamp, mode)?;
        Self::admit(path, stamp, probe, requested, fps)
    }

    fn admit(
        path: PathBuf,
        stamp: crate::project_watch::FileStamp,
        probe: Probe,
        requested: Option<[u32; 2]>,
        fps: FrameRate,
    ) -> Result<(Self, PresentationIndex, [u32; 2])> {
        let stream = probe.streams.first().context("input has no video stream")?;
        let [width, height] = requested.unwrap_or([stream.width, stream.height]);
        super::check_aspect_ratio([stream.width, stream.height], [width, height])?;
        ensure!(
            square_pixels(stream.sample_aspect_ratio.as_deref()),
            "non-square pixels require display geometry mapping"
        );
        ensure!(
            upright(&stream.side_data_list),
            "rotated video requires display geometry mapping"
        );
        let (transfer, color_notice) = stream.resolve_color(&probe.frames, &path)?;
        ensure!(
            probe
                .frames
                .iter()
                .all(|f| (f.width, f.height) == (stream.width, stream.height)),
            "source geometry changes within stream"
        );
        let index = PresentationIndex::from_probe(&probe.frames, stream, fps)?;
        let movie = Self::with_transfer(
            path,
            stamp,
            [stream.width, stream.height],
            [width, height],
            transfer,
            color_notice,
        );
        let movie = Self {
            keyframes: probe
                .frames
                .iter()
                .enumerate()
                .filter(|(_, frame)| frame.key_frame != 0)
                .map(|(i, _)| i as u32)
                .collect(),
            ..movie
        };
        Ok((movie, index, [width, height]))
    }

    fn with_transfer(
        path: PathBuf,
        stamp: crate::project_watch::FileStamp,
        [source_width, source_height]: [u32; 2],
        [width, height]: [u32; 2],
        transfer: SourceTransfer,
        color_notice: Option<RenderDiagnostic>,
    ) -> Self {
        let same_size = (source_width, source_height) == (width, height);
        let resize = format!("scale={width}:{height}:flags=lanczos");
        let is_even = width % 2 == 0 && height % 2 == 0;
        let is_plain = transfer == SourceTransfer::Bt709Limited { is_420: true };
        let stays = same_size && is_even && is_plain;
        let filter = (!stays).then(|| match transfer {
            SourceTransfer::Srgb if same_size => "format=rgba".to_owned(),
            SourceTransfer::Srgb => format!("format=rgba,{resize}"),
            // The transfer already is sRGB. Decode the limited-range matrix
            // directly to full-range RGB; primaries are 709/sRGB throughout.
            SourceTransfer::SrgbLimited { matrix } => {
                format!("{resize}:in_color_matrix={matrix}:in_range=tv:out_range=pc,format=rgba")
            }
            SourceTransfer::Bt709Limited { .. } if same_size => bt709_to_srgb(width, height),
            // Reconstruct full chroma at target size before transfer conversion.
            SourceTransfer::Bt709Limited { .. } if width < source_width => {
                let convert = bt709_to_srgb(width, height);
                format!("{resize},format=yuv444p12,{convert}")
            }
            SourceTransfer::Bt709Limited { .. } => {
                let convert = bt709_to_srgb(source_width, source_height);
                format!("{convert},{resize}")
            }
        });
        Self {
            path,
            stamp,
            keyframes: Vec::new(),
            filter,
            color_notice,
            // UHD random access benefits from parallel decoding of long GOP preroll.
            decode_threads: if u64::from(source_width) * u64::from(source_height) >= 3840 * 2160 {
                8
            } else {
                4
            },
        }
    }

    /// How the pictures come out.
    pub(super) fn format(&self) -> Format {
        match self.filter {
            Some(_) => Format::Color(Alpha::Opaque),
            None => Format::Video,
        }
    }

    /// The keyframe that decoding starts from for this picture. A demuxer looks
    /// for decode times, and with reordered packets the next keyframe can be due
    /// before this picture shows. So seek to this one, never to the picture.
    pub(super) fn keyframe_of(&self, ordinal: u32) -> u32 {
        let after = self.keyframes.partition_point(|&key| key <= ordinal);
        self.keyframes[..after].last().copied().unwrap_or(0)
    }

    pub(super) fn check_revision(&self) -> Result<()> {
        ensure!(
            crate::project_watch::stamp(&self.path).as_ref() == Some(&self.stamp),
            "movie changed after indexing {}",
            self.path.display()
        );
        Ok(())
    }
}

fn frame_probe(path: &Path, mode: FrameProbeMode) -> std::io::Result<Command> {
    let mut command = super::process::tool("ffprobe", "ffprobe")?;
    command.args(["-v", "error", "-select_streams", "v:0", "-show_streams", "-show_frames",
        "-show_entries",
        "stream=codec_name,width,height,coded_width,coded_height,time_base,avg_frame_rate,start_pts,duration_ts,sample_aspect_ratio,color_range,color_space,color_transfer,color_primaries,pix_fmt:stream_side_data=rotation:frame=pts,key_frame,duration,width,height,color_range,color_space,color_transfer,color_primaries,pix_fmt",
        "-of", "json"]);
    if mode == FrameProbeMode::SkipLoopFilter {
        command
            .arg(format!("-{}", FrameProbeMode::FILTER_OPTION))
            .arg("all");
    }
    command.arg("-i").arg(path);
    Ok(command)
}

fn blocking_frame_probe(
    path: &Path,
    stamp: &crate::project_watch::FileStamp,
    mode: FrameProbeMode,
) -> Result<Probe> {
    let run = |mode| {
        frame_probe(path, mode)
            .and_then(|mut command| super::process::output(&mut command))
            .context("start ffprobe to index the video")
    };
    let mut output = run(mode)?;
    if output.stdout.is_empty() && mode.option_unavailable(&output) {
        check_probe_revision(path, stamp)?;
        output = run(FrameProbeMode::Full)?;
    }
    check_probe_output(path, stamp, &output)?;
    serde_json::from_slice(&output.stdout).context("read ffprobe frame index")
}

fn check_probe_output(
    path: &Path,
    stamp: &crate::project_watch::FileStamp,
    output: &std::process::Output,
) -> Result<()> {
    ensure!(
        output.status.success(),
        "ffprobe failed on {}: {}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    check_probe_revision(path, stamp)
}

fn check_probe_revision(path: &Path, stamp: &crate::project_watch::FileStamp) -> Result<()> {
    ensure!(
        crate::project_watch::stamp(path).as_ref() == Some(stamp),
        "movie changed while indexing {}",
        path.display()
    );
    Ok(())
}

fn square_pixels(aspect: Option<&str>) -> bool {
    matches!(aspect, None | Some("N/A" | "1:1"))
}

fn upright(side_data: &[SideData]) -> bool {
    !side_data
        .iter()
        .any(|side| side.rotation.is_some_and(|rotation| rotation % 360 != 0))
}

#[cfg(feature = "host-audio")]
#[derive(Clone)]
pub(crate) struct MovieSample {
    pub(crate) frame: Pixels,
    pub(crate) color_notice: Option<RenderDiagnostic>,
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
struct OpeningFrame {
    ordinal: usize,
    size: [u32; 2],
    transfer: SourceTransfer,
    color_notice: Option<RenderDiagnostic>,
    seek: Option<i64>,
}

/// An unaccepted movie on the opening worker. The decoder can use a proven
/// PTS in its available prefix. Only the completed scan makes an IndexedVideo.
#[cfg(all(feature = "host-audio", feature = "native-decode"))]
pub(crate) struct MovieScan {
    source: PathBuf,
    path: PathBuf,
    stamp: crate::project_watch::FileStamp,
    header: OpeningHeader,
    records: Option<Receiver<Frame>>,
    parser: Option<thread::JoinHandle<(bool, Result<Vec<Stream>>)>>,
    child: Option<StreamingProbe>,
    frames: Vec<Frame>,
    increasing: bool,
    last_sample: Option<(usize, MovieSample)>,
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
impl MovieScan {
    pub(super) fn start(source: &Path) -> Result<Option<Self>> {
        if !super::probe::is_movie_reference(source) {
            return Ok(None);
        }
        let path = source
            .canonicalize()
            .with_context(|| format!("open {}", source.display()))?;
        let stamp = crate::project_watch::stamp(&path).context("read movie identity")?;
        let header = super::probe::opening_header(&path)?;
        check_probe_revision(&path, &stamp)?;
        let mut command = frame_probe(&path, header.mode)?;
        let (child, stdout) =
            StreamingProbe::spawn(&mut command).context("start ffprobe to index the video")?;
        // Let the parser read ahead slightly. A parked movie's tail must not
        // occupy the cores while the renderer seeks another opening sample.
        let (send, records) = mpsc::sync_channel(8);
        let parser = thread::Builder::new()
            .name("probe-movie-frames".into())
            .spawn(move || {
                let mut stdout = BufReader::new(stdout);
                let has_output = match stdout.fill_buf() {
                    Ok(bytes) => !bytes.is_empty(),
                    Err(error) => return (true, Err(error.into())),
                };
                let result = (|| {
                    let mut json = serde_json::Deserializer::from_reader(&mut stdout);
                    let streams = ScanRecords(&send).deserialize(&mut json)?;
                    json.end()?;
                    Ok(streams)
                })();
                if result.is_err() {
                    // Read through the child's exit so malformed JSON does not
                    // cause a broken pipe and mask the original parser error.
                    let _ = std::io::copy(&mut stdout, &mut std::io::sink());
                }
                (has_output, result)
            })?;
        Ok(Some(Self {
            source: source.to_owned(),
            path,
            stamp,
            header,
            records: Some(records),
            parser: Some(parser),
            child: Some(child),
            frames: Vec::new(),
            increasing: true,
            last_sample: None,
        }))
    }

    pub(crate) fn has_soundtrack(&self) -> bool {
        self.header.sound
    }

    fn opening_frame(&mut self, time: &ExactTime) -> Result<Option<OpeningFrame>> {
        super::process::check()?;
        let Some(time_base) = self
            .header
            .time_base
            .as_deref()
            .and_then(|value| positive_ratio(value).ok())
        else {
            return Ok(None);
        };
        // MOV-family tracks provide a header time base and display transform.
        // Other inputs and nonstandard geometry finish the authoritative scan.
        if !self.header.iso_media
            || self.header.codec.as_deref() != Some("h264")
            || !square_pixels(self.header.fields.sample_aspect_ratio.as_deref())
            || !upright(&self.header.fields.side_data_list)
        {
            return Ok(None);
        }
        let Some(relative) = opening_ticks(time, time_base) else {
            return Ok(None);
        };
        let ordinal = loop {
            if !self.increasing {
                return Ok(None);
            }
            if let Some(ordinal) = opening_ordinal(&self.frames, relative) {
                break ordinal;
            }
            if !self.receive_frame()? {
                super::process::check()?;
                return Ok(None);
            }
        };
        self.check_revision()?;
        let frame = &self.frames[ordinal];
        let size = [frame.width, frame.height];
        if [self.header.width, self.header.height] != size.map(Some)
            || size.iter().any(|&axis| axis > crate::MAX_SURFACE_DIMENSION)
        {
            return Ok(None);
        }
        let coded_size = [
            self.header.fields.coded_width.unwrap_or(0),
            self.header.fields.coded_height.unwrap_or(0),
        ];
        // A cropped display below the HD threshold can only qualify with the
        // definitive coded geometry. Avoid that ambiguity in an opening sample.
        let coded_size = if is_hd(size) { coded_size } else { [0; 2] };
        let Some((transfer, color_notice)) =
            frame
                .color
                .profile(self.header.codec.as_deref(), coded_size, &self.path)
        else {
            return Ok(None);
        };
        let Some(key) = self.frames[..=ordinal]
            .iter()
            .rposition(|frame| frame.key_frame != 0)
        else {
            return Ok(None);
        };
        if key != 0 && self.frames[0].key_frame == 0 {
            return Ok(None);
        }
        if super::validate_profile(frame.width, frame.height, FrameRate(1, 1)).is_err() {
            return Ok(None);
        }
        Ok(Some(OpeningFrame {
            ordinal,
            size,
            transfer,
            color_notice,
            seek: (key != 0).then_some(self.frames[key].pts),
        }))
    }

    pub(crate) fn sample_size(&mut self, time: &ExactTime) -> Result<Option<[u32; 2]>> {
        Ok(self.opening_frame(time)?.map(|frame| frame.size))
    }

    pub(crate) fn sample(&mut self, time: &ExactTime) -> Result<Option<MovieSample>> {
        let Some(OpeningFrame {
            ordinal,
            size,
            transfer,
            color_notice,
            seek,
        }) = self.opening_frame(time)?
        else {
            return Ok(None);
        };
        if let Some((last, sample)) = &self.last_sample
            && *last == ordinal
        {
            return Ok(Some(sample.clone()));
        }
        let movie = Movie::with_transfer(
            self.path.clone(),
            self.stamp.clone(),
            size,
            size,
            transfer,
            None,
        );
        let format = movie.format();
        let bytes = super::frame_bytes(format, size)?;
        let Ok(bytes) = movie.decode_opening(self.frames[ordinal].pts, seek, bytes) else {
            return Ok(None);
        };
        self.check_revision()?;
        super::process::check()?;
        let frame = Pixels::new(size, format, Arc::new(bytes));
        let sample = MovieSample {
            frame: frame.context("the decoder gave a picture of another size")?,
            color_notice,
        };
        self.last_sample = Some((ordinal, sample.clone()));
        Ok(Some(sample))
    }

    pub(crate) fn release_sample(&mut self) {
        self.last_sample = None;
    }

    #[cfg(test)]
    pub(crate) fn has_sample(&self) -> bool {
        self.last_sample.is_some()
    }

    pub(crate) fn finish(mut self) -> Result<IndexedVideo> {
        while self.receive_frame()? {}
        let output = self
            .child
            .take()
            .expect("active movie probe")
            .finish()
            .context("start ffprobe to index the video")?;
        let parsed = self.parser.take().expect("active frame parser").join();
        if self.header.mode.option_unavailable(&output)
            && parsed.as_ref().is_ok_and(|(has_output, _)| !has_output)
        {
            self.check_revision()?;
            let probe = blocking_frame_probe(&self.path, &self.stamp, FrameProbeMode::Full)?;
            self.check_revision()?;
            return self.admit(probe);
        }
        check_probe_output(&self.path, &self.stamp, &output)?;
        self.check_revision()?;
        let (_, streams) = parsed.map_err(|_| anyhow::anyhow!("frame index parser stopped"))?;
        let probe = Probe {
            streams: streams.context("read ffprobe frame index")?,
            frames: std::mem::take(&mut self.frames),
        };
        self.admit(probe)
    }

    fn admit(&self, probe: Probe) -> Result<IndexedVideo> {
        let fps = FrameRate(1, 1);
        let admitted = Movie::admit(self.path.clone(), self.stamp.clone(), probe, None, fps)?;
        IndexedVideo::from_movie(&self.source, admitted, None, fps)
    }

    fn check_revision(&self) -> Result<()> {
        ensure!(
            crate::project_watch::stamp(&self.source).as_ref() == Some(&self.stamp)
                && crate::project_watch::stamp(&self.path).as_ref() == Some(&self.stamp),
            "movie changed while indexing {}",
            self.path.display()
        );
        Ok(())
    }

    fn receive_frame(&mut self) -> Result<bool> {
        let records = self.records.as_ref().expect("active frame records");
        let frame = loop {
            match records.recv_timeout(Duration::from_millis(100)) {
                Ok(frame) => break frame,
                Err(RecvTimeoutError::Disconnected) => return Ok(false),
                Err(RecvTimeoutError::Timeout) => {
                    super::process::check()?;
                    self.check_revision()?;
                }
            }
        };
        self.increasing &= self
            .frames
            .last()
            .is_none_or(|previous| previous.pts < frame.pts);
        self.frames.push(frame);
        Ok(true)
    }
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
impl Drop for MovieScan {
    fn drop(&mut self) {
        drop(self.records.take());
        drop(self.child.take());
        if let Some(parser) = self.parser.take() {
            let _ = parser.join();
        }
    }
}

#[cfg(all(feature = "host-audio", not(feature = "native-decode")))]
pub(crate) enum MovieScan {}

#[cfg(all(feature = "host-audio", not(feature = "native-decode")))]
impl MovieScan {
    pub(super) fn start(_: &Path) -> Result<Option<Self>> {
        Ok(None)
    }
    pub(crate) fn has_soundtrack(&self) -> bool {
        match *self {}
    }
    pub(crate) fn sample(&mut self, _: &ExactTime) -> Result<Option<MovieSample>> {
        match *self {}
    }
    pub(crate) fn sample_size(&mut self, _: &ExactTime) -> Result<Option<[u32; 2]>> {
        match *self {}
    }
    pub(crate) fn release_sample(&mut self) {
        match *self {}
    }
    pub(crate) fn finish(self) -> Result<IndexedVideo> {
        match self {}
    }
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
fn opening_ticks(time: &ExactTime, (num, den): (i128, i128)) -> Option<i128> {
    if time < &ExactTime::from_integer(0.into()) {
        return None;
    }
    let ticks_per_second = ExactTime::new(den.into(), num.into());
    i128::try_from((time * ticks_per_second).to_integer()).ok()
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
fn opening_ordinal(frames: &[Frame], relative: i128) -> Option<usize> {
    let origin = i128::from(frames.first()?.pts);
    // The next returned presentation timestamp certifies the hold, without
    // assuming an end time for a partially indexed movie.
    if i128::from(frames.last()?.pts) - origin <= relative {
        return None;
    }
    frames
        .partition_point(|frame| i128::from(frame.pts) - origin <= relative)
        .checked_sub(1)
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
struct ScanRecords<'a>(&'a SyncSender<Frame>);

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
impl<'de> DeserializeSeed<'de> for ScanRecords<'_> {
    type Value = Vec<Stream>;

    fn deserialize<D: serde::Deserializer<'de>>(self, json: D) -> Result<Self::Value, D::Error> {
        json.deserialize_map(self)
    }
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
impl<'de> Visitor<'de> for ScanRecords<'_> {
    type Value = Vec<Stream>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an ffprobe frame index")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Self::Value, A::Error> {
        let mut frames = false;
        let mut streams = None;
        while let Some(field) = fields.next_key::<String>()? {
            match field.as_str() {
                "frames" => {
                    if frames {
                        return Err(A::Error::duplicate_field("frames"));
                    }
                    fields.next_value_seed(FrameRecords(self.0))?;
                    frames = true;
                }
                "streams" => {
                    if streams.is_some() {
                        return Err(A::Error::duplicate_field("streams"));
                    }
                    streams = Some(fields.next_value()?);
                }
                _ => {
                    fields.next_value::<IgnoredAny>()?;
                }
            }
        }
        if !frames {
            return Err(A::Error::missing_field("frames"));
        }
        streams.ok_or_else(|| A::Error::missing_field("streams"))
    }
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
struct FrameRecords<'a>(&'a SyncSender<Frame>);

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
impl<'de> DeserializeSeed<'de> for FrameRecords<'_> {
    type Value = ();

    fn deserialize<D: serde::Deserializer<'de>>(self, json: D) -> Result<(), D::Error> {
        json.deserialize_seq(self)
    }
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
impl<'de> Visitor<'de> for FrameRecords<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ffprobe frame records")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut frames: A) -> Result<(), A::Error> {
        while let Some(frame) = frames.next_element()? {
            self.0.send(frame).map_err(A::Error::custom)?;
        }
        Ok(())
    }
}

impl Movie {
    #[cfg(not(feature = "native-decode"))]
    pub(super) fn decode(
        &self,
        index: &PresentationIndex,
        bytes: usize,
        ordinal: u32,
        _preroll: usize,
        active: &mut Option<MovieCursor>,
    ) -> Result<Vec<u8>> {
        let pts = *index
            .pts
            .get(ordinal as usize)
            .context("source ordinal out of bounds")?;
        if !active.as_ref().is_some_and(|cursor| {
            // A short forward scrub can consume an in-flight decode. A seek
            // farther away should skip codec preroll via the demuxer's index.
            ordinal.checked_sub(cursor.next).is_some_and(|gap| gap <= 2)
        }) {
            // Drop the old decoder before opening another. FFmpeg starts at the
            // keyframe, decodes preroll, then gives nothing before the picture with
            // this exact source PTS. Only delivered frames cross the pipe.
            *active = None;
            let mut cmd = super::process::tool("ffmpeg", "ffmpeg")?;
            cmd.args([
                "-nostdin",
                "-v",
                "error",
                "-xerror",
                "-copyts",
                "-noautorotate",
                "-filter_threads",
                "3",
                "-threads:v",
            ])
            .arg(self.decode_threads.to_string());
            let (num, den) = index.time_base;
            let start = self.keyframe_of(ordinal);
            // Seek a microsecond early so conversion to FFmpeg's input time unit
            // cannot round past the keyframe. Keep the first/negative-origin case
            // on the default demuxer start position.
            let micros = i128::from(index.pts[start as usize]) * num * 1_000_000 / den - 1;
            if start > 0 && micros > 0 {
                cmd.args(["-noaccurate_seek", "-seek_timestamp", "1", "-ss"])
                    .arg(format!("{micros}us"));
            }
            let mut filters = format!("select='eq(pts,{pts})+gt(selected_n,0)'");
            let mut pixels = "yuv420p";
            if let Some(filter) = &self.filter {
                filters.extend([",", filter]);
                pixels = "rgba";
            }
            let mut child = cmd
                .arg("-i")
                .arg(&self.path)
                .args(["-map", "0:v:0", "-vf", &filters])
                .args([
                    "-fps_mode",
                    "passthrough",
                    "-threads:v",
                    "1",
                    "-pix_fmt",
                    pixels,
                    "-f",
                    "rawvideo",
                    "pipe:1",
                ])
                .stdout(Stdio::piped())
                .spawn()
                .context("start ffmpeg video decoder")?;
            let stdout = child.stdout.take().context("open ffmpeg video output")?;
            *active = Some(MovieCursor {
                child,
                stdout,
                next: ordinal,
            });
        }
        let cursor = active.as_mut().context("missing decode cursor")?;
        let mut frame = vec![0; bytes];
        while cursor.next <= ordinal {
            if let Err(e) = cursor.stdout.read_exact(&mut frame) {
                *active = None;
                return Err(e).with_context(|| {
                    format!(
                        "read {} at display frame {ordinal} (PTS {pts})",
                        self.path.display()
                    )
                });
            }
            cursor.next += 1;
        }
        Ok(frame)
    }
}

impl PresentationIndex {
    fn from_probe(frames: &[Frame], stream: &Stream, fps: FrameRate) -> Result<Self> {
        let pts: Vec<_> = frames.iter().map(|f| f.pts).collect();
        let &first = pts.first().context("video has no displayed frames")?;
        let &last = pts.last().context("video has no displayed frames")?;
        ensure!(
            pts.windows(2).all(|pair| pair[0] < pair[1]),
            "non-increasing presentation times"
        );
        ensure!(pts.len() <= u32::MAX as usize, "too many source frames");
        let (num, den) = positive_ratio(&stream.time_base)?;
        let relative = |t: i64| i128::from(t) - i128::from(first);
        let declared_end = frames
            .last()
            .and_then(|f| f.duration)
            .filter(|&d| d > 0)
            .map(|d| relative(last) + i128::from(d))
            .or_else(|| Some(relative(stream.start_pts?) + i128::from(stream.duration_ts?)))
            .filter(|&e| e > relative(last));
        let cfr = positive_ratio(&stream.avg_frame_rate)
            .ok()
            .filter(|&(rn, rd)| {
                let scale = num * rn;
                let near_grid =
                    |t: i128, i: usize| 2 * (t * scale - i as i128 * den * rd).abs() <= scale;
                pts.iter()
                    .enumerate()
                    .all(|(i, &p)| near_grid(relative(p), i))
                    // The container may round both the final PTS and its
                    // duration to ticks. Their sum can be one tick off the grid.
                    && declared_end.is_none_or(|end|
                        (end * scale - pts.len() as i128 * den * rd).abs() <= scale)
            });
        let (duration_num, duration_den) = match cfr {
            Some((rn, rd)) => (pts.len() as i128 * rd, rn),
            None => (
                declared_end.context("VFR movie needs a final frame duration")? * num,
                den,
            ),
        };
        let ticks = super::project_tick_count((duration_num, duration_den), fps)?;
        Ok(Self {
            pts: pts.into(),
            time_base: (num, den),
            cfr,
            fps,
            ticks,
            sample_end: declared_end.map_or((duration_num, duration_den), |end| (end * num, den)),
        })
    }
}

#[derive(Deserialize)]
struct Probe {
    streams: Vec<Stream>,
    frames: Vec<Frame>,
}

#[derive(Deserialize)]
struct Stream {
    codec_name: Option<String>,
    width: u32,
    height: u32,
    #[serde(default)]
    coded_width: u32,
    #[serde(default)]
    coded_height: u32,
    time_base: String,
    avg_frame_rate: String,
    start_pts: Option<i64>,
    duration_ts: Option<i64>,
    sample_aspect_ratio: Option<String>,
    #[serde(flatten)]
    color: Color,
    #[serde(default)]
    side_data_list: Vec<SideData>,
}

impl Stream {
    fn resolve_color(
        &self,
        frames: &[Frame],
        path: &Path,
    ) -> Result<(SourceTransfer, Option<RenderDiagnostic>)> {
        let color = &self.color;
        if let Some((ordinal, frame)) = frames.iter().enumerate().find(|(_, f)| &f.color != color) {
            return Err(RenderFailure(vec![color_diagnostic(
                path,
                "inconsistent_source_color",
                format!(
                    "Color metadata or pixel format at frame {ordinal} differs from the stream. Stream {color:?}, frame {:?}.",
                    frame.color
                ),
            )])
            .into());
        }
        let tag_count = color.tag_count();
        if let Some(profile) = color.profile(
            self.codec_name.as_deref(),
            [self.coded_width, self.coded_height],
            path,
        ) {
            return Ok(profile);
        }
        let (code, reason) = match tag_count {
            0 => ("missing_source_color", "Source has no color tags"),
            1..=3 => (
                "incomplete_source_color",
                "Source has incomplete color tags",
            ),
            _ => (
                "unsupported_source_color",
                "Unsupported source color profile",
            ),
        };
        Err(RenderFailure(vec![color_diagnostic(
            path,
            code,
            format!("{reason}. {color:?}"),
        )])
        .into())
    }
}

fn is_hd([width, height]: [u32; 2]) -> bool {
    width.min(height) >= 720 && width.max(height) >= 1280
}

fn color_diagnostic(path: &Path, code: &str, message: String) -> RenderDiagnostic {
    let mut diagnostic = RenderDiagnostic::new(code, "prepare", message);
    diagnostic.source = Some(RenderSourceLocation {
        file: path.to_owned(),
        line: None,
        column: None,
    });
    diagnostic
}

#[derive(Deserialize)]
pub(super) struct SideData {
    rotation: Option<i32>,
}

#[derive(Deserialize)]
struct Frame {
    key_frame: u8,
    #[serde(flatten)]
    color: Color,
    pts: i64,
    duration: Option<i64>,
    width: u32,
    height: u32,
}

/// `colorspace` applies the source EOTF and destination OETF. Keep 12-bit 4:4:4
/// through this conversion; then use the declared matrix and range to obtain RGB.
/// [`nothing_picture::video_color`] is the same for a pixel.
const BT709_TO_SRGB: &str = "colorspace=iall=bt709:irange=tv:all=bt709:trc=srgb:range=pc:format=yuv444p12,scale=in_color_matrix=bt709:in_range=full:out_range=full,format=rgba";

/// `BT709_TO_SRGB` for pictures of this size. `colorspace` takes even sizes only,
/// so an odd one gets another column or row before it and loses it afterwards.
fn bt709_to_srgb(width: u32, height: u32) -> String {
    let [even_width, even_height] = [width, height].map(|side| side.next_multiple_of(2));
    if [even_width, even_height] == [width, height] {
        return BT709_TO_SRGB.to_owned();
    }
    // With halved chroma, `pad` would leave out the last column or row.
    format!(
        "format=yuv444p12,pad={even_width}:{even_height},{BT709_TO_SRGB},crop={width}:{height}:0:0"
    )
}

#[derive(Clone, Copy, PartialEq)]
enum SourceTransfer {
    Srgb,
    SrgbLimited {
        matrix: &'static str,
    },
    Bt709Limited {
        /// Whether every two by two pixels share how blue and how red they are.
        is_420: bool,
    },
}

#[derive(Default, Debug, PartialEq, Deserialize)]
struct Color {
    pix_fmt: String,
    color_space: Option<String>,
    color_transfer: Option<String>,
    color_primaries: Option<String>,
    color_range: Option<String>,
}

impl Color {
    fn profile(
        &self,
        codec: Option<&str>,
        coded_size: [u32; 2],
        path: &Path,
    ) -> Option<(SourceTransfer, Option<RenderDiagnostic>)> {
        if let Some(transfer) = self.transfer() {
            return Some((transfer, None));
        }
        if self.tag_count() == 0
            && codec == Some("h264")
            && self.pix_fmt == "yuv420p"
            && is_hd(coded_size)
        {
            // H.264 infers limited range. Nothing supplies Rec.709 for the other absent fields.
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            return Some((
                SourceTransfer::Bt709Limited { is_420: true },
                Some(color_diagnostic(
                    path,
                    SOURCE_COLOR_ASSUMED,
                    format!("{name} has no color tags. Nothing is using limited-range Rec.709."),
                )),
            ));
        }
        None
    }

    fn tag_count(&self) -> usize {
        [
            self.color_space.as_ref(),
            self.color_transfer.as_ref(),
            self.color_primaries.as_ref(),
            self.color_range.as_ref(),
        ]
        .into_iter()
        .flatten()
        .count()
    }

    fn transfer(&self) -> Option<SourceTransfer> {
        let space = self.color_space.as_deref();
        let trc = self.color_transfer.as_deref();
        let primaries = self.color_primaries.as_deref();
        let range = self.color_range.as_deref();
        match (self.pix_fmt.as_str(), space, trc, primaries, range) {
            (
                "bgr0" | "rgb0" | "rgb24" | "bgr24",
                Some("gbr") | None,
                Some("iec61966-2-1") | None,
                Some("bt709") | None,
                Some("pc") | None,
            ) => Some(SourceTransfer::Srgb),
            (
                "yuv420p" | "yuv422p" | "yuv444p",
                Some("smpte170m"),
                Some("iec61966-2-1"),
                Some("bt709"),
                Some("tv"),
            ) => Some(SourceTransfer::SrgbLimited { matrix: "bt601" }),
            // Nothing's own exports carry these tags.
            (
                "yuv420p" | "yuv422p" | "yuv444p",
                Some("bt709"),
                Some("iec61966-2-1"),
                Some("bt709"),
                Some("tv"),
            ) => Some(SourceTransfer::SrgbLimited { matrix: "bt709" }),
            (
                "yuv420p" | "yuv422p" | "yuv444p",
                Some("bt709"),
                Some("bt709"),
                Some("bt709"),
                Some("tv"),
            ) => Some(SourceTransfer::Bt709Limited {
                is_420: self.pix_fmt == "yuv420p",
            }),
            _ => None,
        }
    }
}

fn positive_ratio(s: &str) -> Result<(i128, i128)> {
    let (a, b) = s.split_once('/').context("missing rational denominator")?;
    let (a, b) = (a.parse::<i32>()?, b.parse::<i32>()?);
    ensure!(a > 0 && b > 0, "invalid rate or time base: {s}");
    Ok((i128::from(a), i128::from(b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::{IndexedVideo, VideoReader};
    use nothing_picture::Pixels;
    use std::{io::Write, process::Stdio, sync::Arc};

    #[test]
    #[cfg(all(feature = "host-audio", feature = "native-decode"))]
    fn opening_selection_waits_for_the_successor_of_a_held_frame() {
        let frame = |pts| Frame {
            pts,
            key_frame: 0,
            color: Color::default(),
            duration: None,
            width: 1,
            height: 1,
        };
        let mut prefix = vec![frame(-5), frame(1)];
        assert_eq!(opening_ordinal(&prefix, 7), None);
        prefix.push(frame(3));
        assert_eq!(opening_ordinal(&prefix, 7), Some(1));
        assert_eq!(opening_ordinal(&prefix, 8), None);
    }

    #[test]
    fn untagged_hd_h264_matches_tagged_limited_rec709() -> Result<()> {
        use crate::render_policy;

        let dir = tempfile::tempdir()?;
        let untagged = dir.path().join("untagged.mp4");
        let tagged = dir.path().join("rec709.mp4");
        let output = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=1280x720:rate=2",
                "-frames:v",
                "2",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&untagged)
            .output()?;
        ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        // Declare the interpretation on the same encoded samples so the pixel comparison
        // isolates color handling from the encoder.
        let output = Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&untagged)
            .args([
                "-c:v", "copy", "-bsf:v",
                "h264_metadata=colour_primaries=1:transfer_characteristics=1:matrix_coefficients=1:video_full_range_flag=0",
            ])
            .arg(&tagged)
            .output()?;
        ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        for (width, height) in [(1280, 720), (640, 360)] {
            let assumed = IndexedVideo::open(&untagged, width, height, FrameRate(2, 1))?;
            let declared = IndexedVideo::open(&tagged, width, height, FrameRate(2, 1))?;
            let mut reader = VideoReader::default();
            reader.begin_frame([&assumed, &declared]);
            let (decoded, diagnostics) = render_policy::capture(|| -> Result<()> {
                for ordinal in [0, 1, 0] {
                    let (actual, _) = reader.read(&assumed, ordinal)?;
                    let (expected, _) = reader.read(&declared, ordinal)?;
                    assert!(actual == expected, "frame {ordinal} at {width}x{height}");
                }
                Ok(())
            });
            decoded?;
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].code, SOURCE_COLOR_ASSUMED);
            assert_eq!(
                diagnostics[0].source.as_ref().unwrap().file,
                untagged.canonicalize()?
            );
        }
        Ok(())
    }

    #[test]
    fn tagged_srgb_with_a_limited_matrix_keeps_its_transfer() -> Result<()> {
        // Planar Y'CbCr: black, sRGB midgray, white, and a red primary, which
        // the two matrices encode differently.
        for (matrix, red) in [("smpte170m", [81, 90, 240]), ("bt709", [63, 102, 240])] {
            let dir = tempfile::tempdir()?;
            let raw = dir.path().join("patches.yuv");
            let movie = dir.path().join("patches.mp4");
            let mut planes = Vec::new();
            for codes in [
                [16, 126, 235, red[0]],
                [128, 128, 128, red[1]],
                [128, 128, 128, red[2]],
            ] {
                let row: Vec<u8> = codes.into_iter().flat_map(|v| [v; 16]).collect();
                planes.extend(row.repeat(16));
            }
            std::fs::write(&raw, planes)?;
            let output = Command::new("ffmpeg")
                .args([
                    "-v", "error", "-f", "rawvideo", "-pix_fmt", "yuv444p", "-s", "64x16", "-r",
                    "1", "-i",
                ])
                .arg(&raw)
                .args(["-c:v", "libx264", "-crf", "0", "-preset", "ultrafast"])
                .arg("-x264-params")
                .arg(format!(
                    "colorprim=bt709:transfer=iec61966-2-1:colormatrix={matrix}"
                ))
                .args(["-color_range", "tv"])
                .arg(&movie)
                .output()?;
            ensure!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            for (w, h) in [(64, 16), (32, 8)] {
                let source = IndexedVideo::open(&movie, w, h, FrameRate(1, 1))?;
                let rgba = VideoReader::default().read(&source, 0)?.0.rgba();
                for (i, rgb) in [[0, 0, 0], [128, 128, 128], [255, 255, 255], [254, 0, 0]]
                    .iter()
                    .enumerate()
                {
                    let offset = 4 * ((w * h / 2 + w / 8) as usize + i * w as usize / 4);
                    assert!(
                        rgba[offset..offset + 3]
                            .iter()
                            .zip(rgb)
                            .all(|(a, b)| a.abs_diff(*b) <= 2),
                        "{matrix} at {w}×{h}, patch {i}: {:?}",
                        &rgba[offset..offset + 3]
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn limited_rec709_patches_are_converted_to_full_range_srgb() -> Result<()> {
        // Known 8-bit limited Y'CbCr patches: black, neutral midtone, white and
        // a saturated warm patch. Reference bytes below are from the BT.709
        // Y'CbCr matrix, inverse transfer and forward sRGB transfer, rounded to u8.
        let mut raw = vec![];
        for plane_row in [
            [16, 126, 235, 120],
            [128, 128, 128, 90],
            [128, 128, 128, 160],
        ] {
            raw.extend(plane_row.repeat(4));
        }
        let mut process = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "rawvideo",
                "-pixel_format",
                "yuv444p",
                "-video_size",
                "4x4",
                "-i",
                "pipe:0",
                "-vf",
                BT709_TO_SRGB,
                "-frames:v",
                "1",
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        process
            .stdin
            .take()
            .context("open ffmpeg test input")?
            .write_all(&raw)?;
        let out = process.wait_with_output()?;
        ensure!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.stdout.len(), 4 * 4 * 4);
        for row in out.stdout.as_chunks::<16>().0 {
            let expected = [[0u8; 3], [140; 3], [255; 3], [186, 125, 57]];
            for (pixel, channels) in row.as_chunks::<4>().0.iter().zip(expected) {
                assert_eq!(pixel[3], 255);
                for (value, reference) in pixel[..3].iter().zip(channels) {
                    assert!(value.abs_diff(reference) <= 1, "{pixel:?} vs {channels:?}");
                }
            }
        }
        Ok(())
    }

    /// Pictures that keep their size come without filters, and thumbnails of
    /// the same movie with them.
    #[test]
    fn a_picture_has_the_same_colors_without_filters() -> Result<()> {
        // Every blue with every red, each in 64 steps of brightness.
        const SIDE: usize = 2048;
        const FOURTH: usize = SIDE * SIDE / 4;
        let bright = (0..SIDE * SIDE).map(|at| {
            let [x, y] = [at % SIDE, at / SIDE];
            let other = y / 2 * (SIDE / 2) + x / 2;
            ((other >> 16) * 16 + y % 2 * 8 + x % 2 * 4 + other % 4) as u8
        });
        let blue = (0..FOURTH).map(|at| at as u8);
        let red = (0..FOURTH).map(|at| (at >> 8) as u8);
        let bytes: Vec<u8> = bright.chain(blue).chain(red).collect();
        let dir = tempfile::tempdir()?;
        let raw = dir.path().join("colors.yuv");
        std::fs::write(&raw, &bytes)?;
        let output = Command::new("ffmpeg")
            .args(["-v", "error", "-f", "rawvideo", "-pix_fmt", "yuv420p"])
            .args(["-s", &format!("{SIDE}x{SIDE}"), "-i"])
            .arg(&raw)
            .args(["-vf", BT709_TO_SRGB, "-pix_fmt", "rgba"])
            .args(["-f", "rawvideo", "pipe:1"])
            .output()?;
        let trouble = String::from_utf8_lossy(&output.stderr);
        ensure!(output.status.success(), "{trouble}");
        let picture = Pixels::new([SIDE as u32; 2], Format::Video, Arc::new(bytes)).unwrap();
        let colors = picture.rgba();
        assert_eq!(colors.len(), output.stdout.len());
        let apart = colors.iter().zip(&output.stdout);
        let apart = apart.map(|(one, other)| one.abs_diff(*other));
        // In its last step FFmpeg rounds in another way on other processors.
        let allowed = u8::from(!cfg!(target_arch = "aarch64"));
        assert!(apart.max() <= Some(allowed));
        Ok(())
    }

    #[test]
    fn a_movie_is_whole_however_it_is_stored_and_shown() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for ([width, height], stored, shown) in [
            // As the timeline shows a screen of 2560 by 1600.
            ([160, 100], "yuv420p", &[[120, 75]][..]),
            ([1280, 720], "yuv420p", &[[853, 480], [240, 135]]),
            // A movie of an odd size, smaller, as it is, and larger.
            (
                [161, 91],
                "yuv420p",
                &[[80, 45], [161, 91], [322, 182], [483, 273]],
            ),
            // They hold more colors than the usual movie does.
            ([160, 90], "yuv422p", &[[160, 90]]),
            ([160, 90], "yuv444p", &[[160, 90]]),
        ] {
            // The patches of a test above as upright stripes.
            let raw = dir.path().join("stripes.yuv");
            let movie = dir.path().join(format!("{width} {stored}.mkv"));
            let mut planes = Vec::new();
            for codes in [
                [16, 126, 235, 120],
                [128, 128, 128, 90],
                [128, 128, 128, 160],
            ] {
                let row: Vec<u8> = (0..width).map(|x| codes[4 * x / width]).collect();
                planes.extend(row.repeat(height));
            }
            std::fs::write(&raw, planes)?;
            let output = Command::new("ffmpeg")
                .args(["-v", "error", "-f", "rawvideo", "-pix_fmt", "yuv444p"])
                .args(["-s", &format!("{width}x{height}"), "-r", "1", "-i"])
                .arg(&raw)
                .args(["-c:v", "ffv1", "-pix_fmt", stored, "-vf"])
                .arg("setparams=range=tv:colorspace=bt709:color_trc=bt709:color_primaries=bt709")
                .arg(&movie)
                .output()?;
            ensure!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            for &[w, h] in shown {
                let source = IndexedVideo::open(&movie, w as u32, h as u32, FrameRate(1, 1))?;
                let (picture, _) = VideoReader::default().read(&source, 0)?;
                assert_eq!(picture.size().map(|side| side as usize), [w, h]);
                // Resizing mixes the colors only where two stripes meet.
                let mixed = 8 * w.div_ceil(width);
                let rgba = picture.rgba();
                for (at, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
                    let [x, y] = [at % w, at / w];
                    let stripe = 4 * x / w;
                    if (
                        4 * x.saturating_sub(mixed) / w,
                        4 * (x + mixed).min(w - 1) / w,
                    ) != (stripe, stripe)
                    {
                        continue;
                    }
                    let expected = [[0, 0, 0], [140; 3], [255; 3], [186, 125, 57]][stripe];
                    assert!(
                        pixel[3] == 255
                            && pixel[..3]
                                .iter()
                                .zip(expected)
                                .all(|(a, b)| a.abs_diff(b) <= 2),
                        "{width}x{height} {stored} shown at {w}x{h}: {pixel:?} at {x}, {y}"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn seek_vfr_b_frames_at_a_nonzero_origin_after_downscaling() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        let video = IndexedVideo::open(&path, 320, 180, FrameRate(30, 1))?;
        let mut reader = VideoReader::with_limits(2 * video.frame_bytes, 0);
        assert_eq!(video.frame_count(), 102);
        // The immutable barcode is source ordinal n. The fixture schedules it
        // at tick n+floor(n/7). Seek on either side of long holds and GOP cuts.
        for (tick, expected) in [
            (0, 0),
            (6, 6),
            (7, 6),
            (8, 7),
            (26, 23),
            (27, 24),
            (28, 25),
            (100, 88),
            (101, 89),
            (27, 24),
            (1, 1),
        ] {
            let actual = video.resolve(tick)?;
            assert_eq!(actual, expected);
            let rgba = reader.read(&video, actual)?.0.rgba();
            let barcode = (0..7).fold(0, |id, bit| {
                let red = rgba[4 * (172 * 320 + 8 + 8 * bit)];
                id | (u32::from(red > 128) << bit)
            });
            assert_eq!(barcode, expected, "source tick {tick}");
        }
        assert!(video.resolve(102).is_err());
        assert!(reader.read(&video, 1)?.1);
        assert!(!reader.read(&video, 2)?.1);
        assert!(reader.read(&video, 1)?.1);
        assert!(!reader.read(&video, 3)?.1);
        assert!(
            !reader.read(&video, 2)?.1,
            "least recent frame should be evicted"
        );
        assert_eq!(reader.bytes, 2 * video.frame_bytes);
        let thumbnail = IndexedVideo::open(&path, 160, 90, FrameRate(30, 1))?;
        let (other_size, hit) = reader.read(&thumbnail, 2)?;
        assert!(
            !hit,
            "the same path opened at a different size needs different pixels"
        );
        assert_eq!(other_size.size(), [160, 90]);
        reader.retain_sources(|_| false);
        assert!(reader.cursors.is_empty());
        assert_eq!(reader.bytes, 0);
        Ok(())
    }

    #[test]
    fn a_picture_after_a_long_hold_is_not_replaced_by_the_next_keyframe() -> Result<()> {
        // Twelve grays with a keyframe every six. Picture 4 stays ten frames
        // longer, so the next keyframe is due before picture 5 shows.
        let codes: Vec<u8> = (0..12).map(|n| 16 + 18 * n).collect();
        let dir = tempfile::tempdir()?;
        let raw = dir.path().join("grays.yuv");
        let movie = dir.path().join("grays.mp4");
        let mut planes = Vec::new();
        for &code in &codes {
            planes.extend([code; 64 * 64]);
            planes.extend([128; 2 * 32 * 32]);
        }
        std::fs::write(&raw, planes)?;
        let output = Command::new("ffmpeg")
            .args([
                "-v", "error", "-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", "64x64", "-r", "25",
                "-i",
            ])
            .arg(&raw)
            .args(["-vf", r"settb=1/25,setpts=N+10*gte(N\,5)"])
            .args(["-fps_mode", "passthrough", "-enc_time_base", "1/25"])
            .args(["-c:v", "libx264", "-g", "6", "-bf", "2", "-x264-params"])
            .arg(
                "scenecut=0:b-adapt=0:open-gop=0:\
                 colorprim=bt709:transfer=iec61966-2-1:colormatrix=bt709",
            )
            .args(["-color_range", "tv"])
            .arg(&movie)
            .output()?;
        ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let source = IndexedVideo::open(&movie, 64, 64, FrameRate(25, 1))?;
        assert_eq!(source.frame_count(), 22);
        for (ordinal, code) in codes.into_iter().enumerate() {
            // A reader of its own has to find the picture's place each time.
            let picture = VideoReader::default().read(&source, ordinal as u32)?.0;
            let shown = picture.rgba()[0];
            let gray = (f32::from(code - 16) * 255.0 / 219.0).round() as u8;
            assert!(
                shown.abs_diff(gray) <= 2,
                "picture {ordinal} is {shown}, not {gray}"
            );
        }
        Ok(())
    }

    /// Local media-only measurements. Excludes GPU, device presentation and
    /// audio. The OS file cache is uncontrolled. Supply a 16:9 SDR original.
    #[test]
    #[ignore = "manual 1080p decoder measurement with an external sample"]
    fn measure_media_requests() -> Result<()> {
        use std::time::Instant;
        let file = std::env::var_os("N4_MEDIA_SAMPLE").context("set N4_MEDIA_SAMPLE")?;
        let start = Instant::now();
        let video = IndexedVideo::open(Path::new(&file), 1920, 1080, FrameRate(30, 1))?;
        println!("index_ms={:.2}", start.elapsed().as_secs_f64() * 1000.);
        let len = u32::try_from(video.index.pts.len())?;
        ensure!(len > 120, "sample is too short");
        let mut targets = Vec::new();
        // Distinct reproducible locations spread over the source duration.
        for i in 0..30u32 {
            targets.push(u32::try_from(
                (u64::from(len - 1) * u64::from((i * 17) % 30)) / 30,
            )?);
        }
        let mut reader = VideoReader::default();
        for phase in ["first_visit", "revisit"] {
            let mut latencies = Vec::new();
            let mut hits = 0;
            for &ordinal in &targets {
                let start = Instant::now();
                let (pixels, hit) = reader.read(&video, ordinal)?;
                hits += u32::from(hit);
                std::hint::black_box(&pixels);
                latencies.push(start.elapsed().as_micros());
            }
            assert_eq!(
                hits,
                if phase == "revisit" {
                    targets.len() as u32
                } else {
                    0
                }
            );
            println!("{phase}_rgba_hits={hits}");
            println!("{phase}_us={latencies:?}");
            latencies.sort_unstable();
            println!("{phase}_p95_ms={:.2}", latencies[28] as f64 / 1000.);
        }
        let start = Instant::now();
        for ordinal in 0..120 {
            std::hint::black_box(reader.read(&video, ordinal)?);
        }
        println!(
            "sequential_120_fps={:.2}",
            120. / start.elapsed().as_secs_f64()
        );
        Ok(())
    }

    #[test]
    fn presentation_ticks_hold_until_next_pts_and_exclude_the_end() -> Result<()> {
        let stream = Stream {
            codec_name: None,
            width: 2,
            height: 2,
            coded_width: 2,
            coded_height: 2,
            avg_frame_rate: "30/1".into(),
            time_base: "1/1000".into(),
            start_pts: Some(-100),
            duration_ts: None,
            sample_aspect_ratio: None,
            color: Color::default(),
            side_data_list: vec![],
        };
        let frames = |times: &[i64], duration: i64| -> Vec<Frame> {
            times
                .iter()
                .map(|&pts| Frame {
                    key_frame: 0,
                    color: Color::default(),
                    pts,
                    duration: Some(duration),
                    width: 2,
                    height: 2,
                })
                .collect()
        };
        let grid = PresentationIndex::from_probe(
            &frames(&[-100, -67, -33, 0], 33),
            &stream,
            FrameRate(30, 1),
        )?;
        assert_eq!(grid.cfr, Some((30, 1)));
        assert_eq!(grid.resolve(2)?, 2);
        assert!(grid.resolve(4).is_err());
        let seconds =
            |n, d| nothing_format::ncf::ExactTime::new(i128::from(n).into(), i128::from(d).into());
        // An exact-time scene placement reads actual container boundaries,
        // including when the legacy verified CFR grid rounds them differently.
        assert_eq!(grid.resolve_at(&seconds(2, 30))?, 1);
        assert_eq!(grid.resolve_at(&seconds(67, 1000))?, 2);
        assert_eq!(grid.duration_seconds(), seconds(133, 1000));
        assert!(grid.resolve_at(&grid.duration_seconds()).is_err());
        let variable = PresentationIndex::from_probe(
            &frames(&[-100, -80, -29, 3], 10),
            &stream,
            FrameRate(30, 1),
        )?;
        assert!(variable.cfr.is_none());
        assert_eq!(variable.ticks, 4);
        assert_eq!(
            (
                variable.resolve(0)?,
                variable.resolve(1)?,
                variable.resolve(2)?,
                variable.resolve(3)?
            ),
            (0, 1, 1, 2)
        );
        assert!(variable.resolve(4).is_err());
        assert_eq!(variable.resolve_at(&seconds(70999, 1_000_000))?, 1);
        assert_eq!(variable.resolve_at(&seconds(71, 1000))?, 2);
        assert_eq!(variable.resolve_at(&seconds(112, 1000))?, 3);
        assert!(variable.resolve_at(&seconds(113, 1000)).is_err());
        assert!(variable.resolve_at(&seconds(-1, 48_000)).is_err());
        Ok(())
    }

    #[test]
    fn proxy_requires_identical_physical_and_resolved_boundaries_through_eof() -> Result<()> {
        let index = |times: &[i64], last: i64, time_base: &str, rate: &str| {
            let stream = Stream {
                codec_name: None,
                width: 2,
                height: 2,
                coded_width: 2,
                coded_height: 2,
                avg_frame_rate: rate.into(),
                time_base: time_base.into(),
                start_pts: None,
                duration_ts: None,
                sample_aspect_ratio: None,
                color: Color::default(),
                side_data_list: vec![],
            };
            let frames = times
                .iter()
                .map(|&pts| Frame {
                    key_frame: 0,
                    color: Color::default(),
                    pts,
                    duration: Some(last),
                    width: 2,
                    height: 2,
                })
                .collect::<Vec<_>>();
            PresentationIndex::from_probe(&frames, &stream, FrameRate(30, 1))
        };
        let vfr = index(&[-100, -80, -29, 3], 10, "1/1000", "30/1")?;
        let equivalent = index(&[511, 571, 724, 820], 30, "1/3000", "0/0")?;
        vfr.check_proxy(&equivalent)?;
        let changed_pts = index(&[511, 572, 724, 820], 30, "1/3000", "0/0")?;
        assert!(vfr.check_proxy(&changed_pts).is_err());
        let longer_tail = index(&[511, 571, 724, 820], 31, "1/3000", "0/0")?;
        assert_eq!(longer_tail.ticks, vfr.ticks);
        assert!(vfr.check_proxy(&longer_tail).is_err());

        let cfr = index(&[0, 33, 67, 100], 33, "1/1000", "30/1")?;
        let changed_grid = index(&[0, 33, 67, 100], 33, "1/1000", "0/0")?;
        assert_ne!(cfr.resolve(2)?, changed_grid.resolve(2)?);
        assert!(cfr.check_proxy(&changed_grid).is_err());
        let changed_cfr_tail = index(&[0, 33, 67, 100], 34, "1/1000", "30/1")?;
        assert_eq!(changed_cfr_tail.cfr, cfr.cfr);
        assert!(cfr.check_proxy(&changed_cfr_tail).is_err());
        Ok(())
    }
}
