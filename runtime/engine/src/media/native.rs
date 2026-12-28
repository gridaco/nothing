//! One in-process FFmpeg session per active decode cursor.
use super::{PresentationIndex, movie::Movie};
use anyhow::{Context, Result, bail};
use std::ffi::{CString, c_char, c_int, c_void};
use std::ptr::NonNull;

unsafe extern "C" {
    fn nothing_decoder_open(path: *const c_char, threads: c_int, out: *mut *mut c_void) -> c_int;
    #[cfg(test)]
    fn nothing_decoder_retained(decoder: *const c_void) -> usize;
    fn nothing_decoder_close(decoder: *mut c_void);
    fn nothing_decoder_read(
        decoder: *mut c_void,
        pts: i64,
        seek_pts: i64,
        cache_capacity: usize,
        filters: *const c_char,
        dest: *mut u8,
        bytes: c_int,
    ) -> c_int;
    fn av_strerror(error: c_int, buffer: *mut c_char, size: usize) -> c_int;
}

pub(super) struct MovieCursor {
    decoder: NonNull<c_void>,
    filters: Option<CString>,
    next: u32,
}

// FFmpeg sessions can move between threads. Calls and destruction require
// exclusive ownership; the session never keeps a pointer to Rust frame bytes.
unsafe impl Send for MovieCursor {}

impl MovieCursor {
    fn open(movie: &Movie) -> Result<Self> {
        let path = CString::new(movie.path.as_os_str().as_encoded_bytes())?;
        let filters = movie.filter.as_deref().map(CString::new).transpose()?;
        let mut raw = std::ptr::null_mut();
        av_result(unsafe {
            nothing_decoder_open(path.as_ptr(), movie.decode_threads.into(), &mut raw)
        })
        .with_context(|| format!("open video decoder for {}", movie.path.display()))?;
        Ok(Self {
            decoder: NonNull::new(raw).context("FFmpeg returned an empty decoder")?,
            filters,
            next: 0,
        })
    }

    fn read(
        &mut self,
        pts: i64,
        seek_pts: Option<i64>,
        preroll_capacity: usize,
        bytes: usize,
    ) -> Result<(Vec<u8>, bool)> {
        // Large frames take longer to clear than to fill.
        let mut frame = Vec::with_capacity(bytes);
        let size: c_int = bytes
            .try_into()
            .context("FFmpeg output exceeds frame size limit")?;
        let filters = self.filters.as_ref();
        let result = unsafe {
            nothing_decoder_read(
                self.decoder.as_ptr(),
                pts,
                seek_pts.unwrap_or(i64::MIN),
                preroll_capacity,
                filters.map_or(std::ptr::null(), |filters| filters.as_ptr()),
                frame.as_mut_ptr(),
                size,
            )
        };
        av_result(result)?;
        // Without an error it wrote every one of them.
        unsafe { frame.set_len(bytes) };
        Ok((frame, result != 0))
    }

    pub(super) fn is_near(&self, source: &Movie, ordinal: u32) -> bool {
        let keys = &source.keyframes;
        let current_gop = keys.partition_point(|&k| k < self.next);
        let target_gop = keys.partition_point(|&k| k <= ordinal);
        current_gop.abs_diff(target_gop) <= 1
    }
}

impl Drop for MovieCursor {
    fn drop(&mut self) {
        unsafe { nothing_decoder_close(self.decoder.as_ptr()) };
    }
}

fn av_result(result: c_int) -> Result<()> {
    if result < 0 {
        let mut error = [0_i8; 128];
        unsafe { av_strerror(result, error.as_mut_ptr(), error.len()) };
        let description = unsafe { std::ffi::CStr::from_ptr(error.as_ptr()) };
        bail!("FFmpeg {} ({result})", description.to_string_lossy());
    }
    Ok(())
}

impl Movie {
    #[cfg(feature = "host-audio")]
    pub(super) fn decode_opening(
        &self,
        pts: i64,
        seek_pts: Option<i64>,
        bytes: usize,
    ) -> Result<Vec<u8>> {
        let mut cursor = MovieCursor::open(self)?;
        (cursor.read(pts, seek_pts, 0, bytes)).map(|(frame, _)| frame)
    }

    pub(super) fn decode(
        &self,
        index: &PresentationIndex,
        bytes: usize,
        ordinal: u32,
        preroll_capacity: usize,
        active: &mut Option<MovieCursor>,
    ) -> Result<Vec<u8>> {
        let pts = *index
            .pts
            .get(ordinal as usize)
            .context("source ordinal out of bounds")?;
        if active.is_none() {
            *active = Some(MovieCursor::open(self)?);
        }
        let cursor = active.as_mut().context("missing video decoder")?;
        // Forward within the same GOP: consume intervening pictures in the codec.
        // Jump past a random-access point or reverse: demux seek and flush refs.
        let start = self.keyframe_of(ordinal);
        let seek_pts =
            (ordinal < cursor.next || start > cursor.next).then(|| index.pts[start as usize]);
        let (frame, cached) = match cursor.read(pts, seek_pts, preroll_capacity, bytes) {
            Ok(picture) => picture,
            Err(error) => {
                *active = None;
                return Err(error).with_context(|| {
                    format!(
                        "read {} at display frame {ordinal} (PTS {pts})",
                        self.path.display()
                    )
                });
            }
        };
        if !cached {
            cursor.next = ordinal + 1;
        }
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        FrameRate,
        media::{IndexedVideo, MAX_DECODE_CURSORS, VideoReader},
    };
    use anyhow::ensure;
    use std::{path::Path, process::Command};

    fn movie(source: &IndexedVideo) -> &Movie {
        let super::super::Backend::Movie(movie) = &source.backend else {
            panic!("expected movie")
        };
        movie
    }

    /// The filters and the format with which FFmpeg's tool gives the same bytes.
    fn for_the_tool(source: &IndexedVideo) -> [&str; 2] {
        match &movie(source).filter {
            Some(filter) => [filter, "rgba"],
            None => ["null", "yuv420p"],
        }
    }

    fn movie_cursor(cursor: &super::super::ReaderCursor) -> &MovieCursor {
        let super::super::Cursor::Movie(movie) = &cursor.decoder else {
            panic!("expected movie cursor")
        };
        movie
    }

    #[test]
    fn preroll_hits_keep_the_forward_cursor_and_evict_within_budget() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        let video = IndexedVideo::open(&path, 320, 180, FrameRate(30, 1))?;
        let mut cursor = None;
        let budget = 2 * 1024 * 1024;
        movie(&video).decode(&video.index, video.frame_bytes, 20, budget, &mut cursor)?;
        let next = |c: &Option<MovieCursor>| c.as_ref().unwrap().next;
        assert_eq!(next(&cursor), 21);
        movie(&video).decode(&video.index, video.frame_bytes, 18, budget, &mut cursor)?;
        assert_eq!(
            next(&cursor),
            21,
            "hit the saved preroll without repositioning"
        );
        movie(&video).decode(&video.index, video.frame_bytes, 21, budget, &mut cursor)?;
        assert_eq!(next(&cursor), 22);
        movie(&video).decode(&video.index, video.frame_bytes, 1, budget, &mut cursor)?;
        assert_eq!(next(&cursor), 2, "old preroll must have been evicted");
        movie(&video).decode(&video.index, video.frame_bytes, 20, 1024, &mut cursor)?;
        assert_eq!(
            unsafe { nothing_decoder_retained(cursor.as_ref().unwrap().decoder.as_ptr()) },
            0,
            "a reduced or too-small window must release the charged storage"
        );
        Ok(())
    }

    #[test]
    fn overlapping_profiles_keep_two_cursors_with_one_frame_cache_budget() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        let primary = IndexedVideo::open(&path, 320, 180, FrameRate(30, 1))?;
        let inset = IndexedVideo::open(&path, 160, 90, FrameRate(30, 1))?;
        let mut reader = VideoReader::with_limits(4 * 1024 * 1024, 2 * 1024 * 1024);
        let barcode = |pixels: &[u8], width: usize| {
            (0..7).fold(0, |id, bit| {
                let x = (8 + 8 * bit) * width / 320;
                let y = 172 * width / 320;
                id | (u32::from(pixels[4 * (y * width + x)] > 128) << bit)
            })
        };

        reader.begin_frame([&primary]);
        reader.read(&primary, 0)?;
        reader.read(&primary, 16)?;
        let mut peak_preroll = 0;
        for (a, b) in [(20, 28), (12, 36), (17, 38), (32, 53), (27, 45), (18, 49)] {
            reader.begin_frame([&primary, &inset]);
            for (source, ordinal, width) in [(&primary, a, 320), (&inset, b, 160)] {
                let (pixels, hit) = reader.read(source, ordinal)?;
                assert!(!hit);
                assert_eq!(barcode(&pixels.rgba(), width), ordinal);
                let retained: usize = reader
                    .cursors
                    .iter()
                    .map(|cursor| unsafe {
                        nothing_decoder_retained(movie_cursor(cursor).decoder.as_ptr())
                    })
                    .sum();
                peak_preroll = peak_preroll.max(retained);
                assert!(retained <= reader.preroll_limit);
                assert!(reader.bytes + retained <= reader.limit);
            }
            assert_eq!(reader.cursors.len(), 2);
            for source in [&primary, &inset] {
                assert!(reader.cursors.iter().any(|c| source.has_identity(&c.key)));
            }
        }
        assert!(peak_preroll > 0);

        reader.begin_frame([&primary]);
        assert_eq!(reader.cursors.len(), 1);
        assert!(primary.has_identity(&reader.cursors[0].key));
        let (picture, hit) = reader.read(&primary, 18)?;
        assert!(hit);
        assert_eq!(barcode(&picture.rgba(), 320), 18);
        Ok(())
    }

    #[test]
    fn simultaneous_feeds_keep_their_sessions_and_share_bounded_preroll() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        let profiles = (0..MAX_DECODE_CURSORS + 2)
            .map(|i| {
                IndexedVideo::open(
                    &path,
                    320 - 32 * i as u32,
                    180 - 18 * i as u32,
                    FrameRate(30, 1),
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let mut reader = VideoReader::with_limits(4 * 1024 * 1024, 2 * 1024 * 1024);
        let session = |r: &VideoReader, p: &IndexedVideo| {
            r.cursors
                .iter()
                .find(|c| p.has_identity(&c.key))
                .map(|c| movie_cursor(c).decoder)
        };
        // Multiple layers reading one profile should consume one slot.
        reader.begin_frame(profiles[..4].iter().chain(&profiles[..4]));
        assert_eq!(reader.active_profiles.len(), 4);
        for p in &profiles[..4] {
            reader.read(p, 0)?;
        }
        let first: Vec<_> = profiles[..4]
            .iter()
            .map(|p| session(&reader, p).unwrap())
            .collect();
        for ordinal in [1, 5, 8, 12] {
            reader.begin_frame(&profiles);
            for p in &profiles {
                reader.read(p, ordinal)?;
                assert!(reader.cursors.len() <= MAX_DECODE_CURSORS);
                let preroll: usize = reader
                    .cursors
                    .iter()
                    .map(|c| unsafe { nothing_decoder_retained(movie_cursor(c).decoder.as_ptr()) })
                    .sum();
                assert!(preroll <= reader.preroll_limit && reader.bytes + preroll <= reader.limit);
            }
            for (p, initial) in profiles.iter().zip(&first) {
                assert_eq!(session(&reader, p), Some(*initial));
            }
            assert_eq!(reader.cursors.len(), MAX_DECODE_CURSORS);
        }
        // A composition-only cut releases sessions immediately.
        reader.begin_frame([]);
        assert!(reader.cursors.is_empty());
        Ok(())
    }

    #[test]
    #[ignore = "manual exact-pixel check with an external 1080p SDR sample"]
    fn sample_random_access_matches_from_start_decode() -> Result<()> {
        let path = std::env::var_os("NOTHING_MEDIA_SAMPLE").context("set NOTHING_MEDIA_SAMPLE")?;
        let video = IndexedVideo::open(Path::new(&path), 1920, 1080, FrameRate(30, 1))?;
        let last = u32::try_from(video.index.pts.len() - 1)?;
        ensure!(last >= 30, "source must have at least 31 pictures");
        let targets: Vec<_> = (0..12).map(|i| (u64::from(last) * i / 11) as u32).collect();
        let select = targets
            .iter()
            .map(|n| format!("eq(n,{n})"))
            .collect::<Vec<_>>()
            .join("+");
        let [filter, format] = for_the_tool(&video);
        let filter = format!("select='{select}',{filter}");
        let oracle = Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-threads:v",
                "4",
                "-filter_threads",
                "3",
                "-i",
            ])
            .arg(&path)
            .args([
                "-map",
                "0:v:0",
                "-vf",
                &filter,
                "-fps_mode",
                "passthrough",
                "-threads:v",
                "1",
                "-pix_fmt",
                format,
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .output()?;
        ensure!(oracle.status.success(), "from-start oracle failed");
        ensure!(
            oracle.stdout.len() == targets.len() * video.frame_bytes,
            "oracle frame count differs"
        );
        let mut reader = VideoReader::default();
        for i in (0..targets.len()).map(|i| i * 7 % targets.len()) {
            let (pixels, _) = reader.read(&video, targets[i])?;
            let start = i * video.frame_bytes;
            ensure!(
                pixels.bytes().as_slice() == &oracle.stdout[start..start + video.frame_bytes],
                "full-resolution mismatch at source ordinal {}",
                targets[i]
            );
        }
        println!("linear_cli_exact_1080p_ordinals={targets:?}");
        Ok(())
    }

    #[test]
    fn exact_seeks_match_linear_cli_pixels_through_eof_and_back() -> Result<()> {
        for (name, width, height) in [
            ("numbered-vfr.generated.mp4", 320, 180),
            ("numbered-vfr.generated.mp4", 640, 360),
            ("numbered.generated.mkv", 160, 90),
        ] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/video")
                .join(name);
            let video = IndexedVideo::open(&path, width, height, FrameRate(30, 1))?;
            let [filter, format] = for_the_tool(&video);
            let oracle = Command::new("ffmpeg")
                .args(["-nostdin", "-v", "error", "-filter_threads", "3", "-i"])
                .arg(&path)
                .args([
                    "-map",
                    "0:v:0",
                    "-vf",
                    filter,
                    "-fps_mode",
                    "passthrough",
                    "-pix_fmt",
                    format,
                    "-threads:v",
                    "1",
                    "-f",
                    "rawvideo",
                    "pipe:1",
                ])
                .output()?;
            ensure!(oracle.status.success(), "linear reference failed");
            let count = video.index.pts.len() as u32;
            assert_eq!(oracle.stdout.len(), count as usize * video.frame_bytes);
            let mut reader = VideoReader::with_limits(4 * 1024 * 1024, 2 * 1024 * 1024);
            let mut seed = 6842_u32;
            let random_targets = (0..90).map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                seed % count
            });
            for i in [
                count - 1,
                0,
                3,
                2,
                count / 2,
                count / 2 + 4,
                count - 2,
                count - 1,
                0,
            ]
            .into_iter()
            .chain(random_targets)
            {
                let (pixels, _) = reader.read(&video, i)?;
                let cursor = movie_cursor(reader.cursors.back().unwrap());
                assert!(
                    unsafe { nothing_decoder_retained(cursor.decoder.as_ptr()) } + reader.bytes
                        <= reader.limit
                );
                let start = i as usize * video.frame_bytes;
                assert!(
                    pixels.bytes().as_slice() == &oracle.stdout[start..start + video.frame_bytes],
                    "{name} display ordinal {i} differs from the CLI's sequential decode"
                );
            }
        }
        Ok(())
    }
}
