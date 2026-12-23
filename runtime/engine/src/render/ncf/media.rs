#[cfg(feature = "host-audio")]
use crate::media::{MovieSample, MovieScan};
use crate::{
    FrameRate,
    media::{
        DecodedFrame, FrameAlpha, IndexedVideo, VideoReader,
        probe::{Holds, check_regular_file, probe_admission},
    },
    project_watch::{FileStamp, stamp},
};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::{ExactTime, Placement};
use skia_safe::{
    AlphaType, Canvas, ColorSpace, ColorType, Data, FilterMode, Image, ImageInfo, Paint, images,
};
#[cfg(feature = "host-audio")]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock},
};

pub(super) struct Footage {
    path: PathBuf,
    revision: Option<FileStamp>,
    prepared: OnceLock<PreparedFootage>,
    preparing: Mutex<Preparing>,
}

#[derive(Clone, Default)]
pub(super) struct OpeningProbes {
    #[cfg(feature = "host-audio")]
    parked: Arc<AtomicUsize>,
}

#[cfg(feature = "host-audio")]
impl OpeningProbes {
    // Each parked scan retains its subprocess, parser and latest sample.
    // Additional sources finish their index before the renderer moves on.
    const MAX_PARKED: usize = 6;

    fn try_park(&self) -> Option<ParkedProbe> {
        self.parked
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                (count < Self::MAX_PARKED).then_some(count + 1)
            })
            .ok()?;
        Some(ParkedProbe(self.clone()))
    }
}

#[cfg(feature = "host-audio")]
struct ParkedProbe(OpeningProbes);

#[cfg(feature = "host-audio")]
impl Drop for ParkedProbe {
    fn drop(&mut self) {
        self.0.parked.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Default)]
enum Preparing {
    #[default]
    Full,
    #[cfg(feature = "host-audio")]
    Opening(OpeningProbes),
    #[cfg(feature = "host-audio")]
    Scanning(Box<MovieScan>, ParkedProbe),
    // Tentative rendering can fail before the authored interval validator
    // attaches the final source location. Keep the typed failure for it.
    Failed(Option<anyhow::Error>),
}

struct PreparedFootage {
    index: Option<IndexedVideo>,
    has_soundtrack: bool,
}

impl Footage {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let footage = Self::new(path, Preparing::Full);
        footage.prepare(false)?;
        Ok(footage)
    }

    pub(super) fn deferred(path: &Path, probes: &OpeningProbes) -> Self {
        #[cfg(feature = "host-audio")]
        let preparing = Preparing::Opening(probes.clone());
        #[cfg(not(feature = "host-audio"))]
        let preparing = {
            let _ = probes;
            Preparing::Full
        };
        Self::new(path, preparing)
    }

    fn new(path: &Path, preparing: Preparing) -> Self {
        Self {
            path: path.to_owned(),
            revision: stamp(path),
            prepared: OnceLock::new(),
            preparing: Mutex::new(preparing),
        }
    }

    fn pending(&self) -> MutexGuard<'_, Preparing> {
        self.preparing
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn prepare(&self, sampling: bool) -> Result<&PreparedFootage> {
        if let Some(prepared) = self.prepared.get() {
            return Ok(prepared);
        }
        let mut pending = self.pending();
        if self.prepared.get().is_none() {
            if let Preparing::Failed(error) = &mut *pending {
                if sampling && let Some(error) = error.as_ref() {
                    bail!("{error:#}");
                }
                return Err(error.take().context("sequence source preparation failed")?);
            }
            let prepared = match std::mem::take(&mut *pending) {
                #[cfg(feature = "host-audio")]
                Preparing::Scanning(scan, _permit) => self.finish_scan(*scan),
                _ => self.read(),
            }
            .map_err(|error| {
                if sampling {
                    let message = anyhow::anyhow!("{error:#}");
                    *pending = Preparing::Failed(Some(error));
                    message
                } else {
                    error
                }
            })?;
            let _ = self.prepared.set(prepared);
        }
        Ok(self.prepared.get().expect("footage prepared under lock"))
    }

    #[cfg(feature = "host-audio")]
    pub(super) fn require_full_scan(&self) {
        let mut pending = self.pending();
        if matches!(*pending, Preparing::Opening(_)) {
            *pending = Preparing::Full;
        }
    }

    #[cfg(feature = "host-audio")]
    pub(super) fn preparation_failed(&self) -> bool {
        self.prepared.get().is_none() && matches!(*self.pending(), Preparing::Failed(_))
    }

    fn check_revision(&self, when: &str) -> Result<()> {
        let revision = self
            .revision
            .as_ref()
            .with_context(|| format!("read {}", self.path.display()))?;
        ensure!(
            stamp(&self.path).as_ref() == Some(revision),
            "source changed {when} preparing {}",
            self.path.display()
        );
        Ok(())
    }

    fn read(&self) -> Result<PreparedFootage> {
        let path = &self.path;
        self.check_revision("before")?;
        check_regular_file(path)?;
        let (probe, mode) = probe_admission(path, FrameRate(1, 1))?
            .with_context(|| format!("unsupported NCF sequence source {}", path.display()))?;
        let index = match probe.holds {
            Holds::Movie => {
                self.check_revision("while")?;
                Some(IndexedVideo::open_native_probed(path, mode)?)
            }
            Holds::Sound if crate::project::ncf_audio::is_audio_reference(path) => None,
            Holds::Sound => bail!(
                "{}: only stereo 48 kHz WAV is supported for NCF audio references",
                path.display()
            ),
            Holds::Image => bail!(
                "{} is a still image; use an NCF image paint",
                path.display()
            ),
        };
        self.check_revision("while")?;
        Ok(PreparedFootage {
            index,
            has_soundtrack: probe.sound,
        })
    }

    #[cfg(feature = "host-audio")]
    fn with_opening_scan<T>(
        &self,
        sample: impl FnOnce(&mut MovieScan) -> Result<Option<T>>,
    ) -> Result<Option<T>> {
        if self.prepared.get().is_some() {
            return Ok(None);
        }
        let mut pending = self.pending();
        if let Preparing::Opening(probes) = &*pending {
            let Some(permit) = probes.try_park() else {
                *pending = Preparing::Full;
                return Ok(None);
            };
            self.check_revision("before")?;
            check_regular_file(&self.path)?;
            *pending = match IndexedVideo::start_opening(&self.path)? {
                Some(scan) => Preparing::Scanning(Box::new(scan), permit),
                None => Preparing::Full,
            };
        }
        match &mut *pending {
            Preparing::Scanning(scan, _) => sample(scan),
            _ => Ok(None),
        }
    }

    #[cfg(feature = "host-audio")]
    pub(super) fn release_opening_sample(&self) {
        if let Preparing::Scanning(scan, _) = &mut *self.pending() {
            scan.release_sample();
        }
    }

    #[cfg(feature = "host-audio")]
    fn finish_scan(&self, scan: MovieScan) -> Result<PreparedFootage> {
        self.check_revision("before")?;
        let has_soundtrack = scan.has_soundtrack();
        let index = scan.finish()?;
        self.check_revision("while")?;
        Ok(PreparedFootage {
            index: Some(index),
            has_soundtrack,
        })
    }

    pub(super) fn is_current(&self, path: &Path) -> bool {
        self.path == path && self.revision.is_some() && stamp(path) == self.revision
    }

    pub(super) fn index(&self) -> Option<&IndexedVideo> {
        self.prepared.get()?.index.as_ref()
    }

    pub(super) fn size_at(&self, _time: Option<&ExactTime>) -> Result<Option<[u32; 2]>> {
        #[cfg(feature = "host-audio")]
        if let Some(time) = _time
            && let Some(size) = self.with_opening_scan(|scan| scan.sample_size(time))?
        {
            return Ok(Some(size));
        }
        Ok(self.prepare(true)?.index.as_ref().map(IndexedVideo::size))
    }

    pub(super) fn validate(&self, placement: &Placement, muted: bool) -> Result<()> {
        let prepared = self.prepare(false)?;
        if let Some(index) = &prepared.index {
            ensure!(
                muted || !prepared.has_soundtrack,
                "{} carries a soundtrack; set a static gain of zero to use its picture in NCF",
                self.path.display()
            );
            let duration = index.duration_seconds();
            ensure!(
                placement.source_start >= ExactTime::default()
                    && &placement.source_start + &placement.duration <= duration,
                "source interval [{}, {}) exceeds {}s of {}",
                placement.source_start,
                &placement.source_start + &placement.duration,
                duration,
                self.path.display(),
            );
        }
        Ok(())
    }

    pub(super) fn draw(
        &self,
        canvas: &Canvas,
        reader: &mut VideoReader,
        time: &ExactTime,
    ) -> Result<()> {
        #[cfg(feature = "host-audio")]
        if let Some(MovieSample {
            frame,
            size,
            color_notice,
        }) = self.with_opening_scan(|scan| scan.sample(time))?
        {
            if let Some(notice) = color_notice {
                crate::render_policy::record(notice);
            }
            draw_sample(canvas, frame, size)?;
            return Ok(());
        }
        if let Some(index) = self.prepare(true)?.index.as_ref() {
            let (frame, _) = reader.read_at(index, time)?;
            draw_sample(canvas, frame, index.size())?;
        }
        Ok(())
    }
}

struct MoviePixels(Arc<Vec<u8>>);

impl AsRef<[u8]> for MoviePixels {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

/// Paint a sample at its natural size, under the placement's transform. A scaled
/// or turned clip is as smooth inside and at its edges as a still.
fn draw_sample(canvas: &Canvas, frame: DecodedFrame, size: [u32; 2]) -> Result<()> {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    canvas.draw_image_with_sampling_options(
        movie_image(frame, size)?,
        (0., 0.),
        FilterMode::Linear,
        Some(&paint),
    );
    Ok(())
}

fn movie_image(frame: DecodedFrame, size: [u32; 2]) -> Result<Image> {
    let size = size.map(|n| n as i32);
    let (alpha, rgba) = match frame.alpha {
        FrameAlpha::Opaque => (AlphaType::Opaque, frame.rgba),
        // Weigh color by coverage before reading between pixels. The color
        // hidden in a transparent pixel must not tint the edge beside it.
        FrameAlpha::Straight => (
            AlphaType::Premul,
            Arc::new(ncf_image::premultiply(Arc::unwrap_or_clone(frame.rgba))),
        ),
    };
    let info = ImageInfo::new(
        (size[0], size[1]),
        ColorType::RGBA8888,
        alpha,
        ColorSpace::new_srgb(),
    );
    // Skia's recorder may keep the image after the decoder evicts the sample.
    let pixels = Data::new_with_owner(MoviePixels(rgba));
    images::raster_from_data(&info, pixels, info.min_row_bytes()).context("create NCF movie sample")
}

impl PartialEq for Footage {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.revision == other.revision
    }
}

impl Eq for Footage {}

impl Hash for Footage {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.path.hash(state);
        self.revision.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;
    use crate::render::ncf::Scene;
    use crate::render::ncf::testing::*;
    use nothing_format::ncf::NcfDocument;
    use std::cell::RefCell;

    #[cfg(all(feature = "host-audio", feature = "native-decode"))]
    #[test]
    fn opening_bounds_and_releases_movie_resources() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let fixture = directory.path().join("clip.mp4");
        let encoded = std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=red:size=64x36:rate=24",
                "-frames:v",
                "2",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-color_range",
                "tv",
                "-x264-params",
                "colorprim=bt709:transfer=bt709:colormatrix=bt709",
            ])
            .arg(&fixture)
            .output()?;
        ensure!(
            encoded.status.success(),
            "{}",
            String::from_utf8_lossy(&encoded.stderr)
        );
        let probes = OpeningProbes::default();
        let time = ExactTime::default();
        let mut parked = Vec::new();
        for i in 0..OpeningProbes::MAX_PARKED {
            let source = directory.path().join(format!("parked-{i}.mp4"));
            std::fs::copy(&fixture, &source)?;
            let footage = Footage::deferred(&source, &probes);
            assert_eq!(footage.size_at(Some(&time))?, Some([64, 36]));
            assert!(footage.index().is_none());
            assert!(matches!(*footage.pending(), Preparing::Scanning(..)));
            parked.push(footage);
        }
        let full = Footage::deferred(&fixture, &probes);
        assert_eq!(full.size_at(Some(&time))?, Some([64, 36]));
        assert!(full.index().is_some());
        assert!(probes.try_park().is_none());

        let completed = parked.pop().unwrap();
        assert_eq!(
            completed.with_opening_scan(|scan| Ok(Some(scan.has_sample())))?,
            Some(false),
            "querying the sample size must not decode RGBA"
        );
        let sample = completed
            .with_opening_scan(|scan| scan.sample(&time))?
            .context("missing opening sample")?;
        let rgba = Arc::downgrade(&sample.frame.rgba);
        drop(sample);
        assert!(rgba.upgrade().is_some());
        completed.release_opening_sample();
        assert!(rgba.upgrade().is_none());
        assert!(matches!(*completed.pending(), Preparing::Scanning(..)));
        assert_eq!(
            completed.prepare(false)?.index.as_ref().unwrap().size(),
            [64, 36]
        );
        assert!(probes.try_park().is_some());
        Ok(())
    }

    #[test]
    fn movie_image_owns_the_decoded_pixels_without_copying() -> Result<()> {
        let expected = [255, 0, 0, 255, 0, 0, 255, 255];
        let rgba = Arc::new(expected.to_vec());
        let allocation = rgba.as_ptr();
        let owner = Arc::downgrade(&rgba);
        let image = movie_image(
            DecodedFrame {
                rgba,
                alpha: FrameAlpha::Opaque,
            },
            [2, 1],
        )?;
        {
            let pixels = image.peek_pixels().context("peek at the raster image")?;
            let bytes = pixels.bytes().context("read the image's original pixels")?;
            assert_eq!(bytes.as_ptr(), allocation);
            assert_eq!(bytes, expected);
        }
        assert!(owner.upgrade().is_some());
        drop(image);
        assert!(owner.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn nested_timed_image_uses_native_hold_boundaries_and_alpha() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let animation = dir.path().join("cut.gif");
        {
            let file = std::fs::File::create(animation)?;
            let mut gif = gif::Encoder::new(file, 2, 1, &[0, 0, 0, 255, 0, 0, 0, 255, 0])?;
            for (delay, row) in [(4, [1, 0]), (6, [0, 2])] {
                gif.write_frame(&gif::Frame {
                    delay,
                    width: 2,
                    height: 1,
                    transparent: Some(0),
                    dispose: gif::DisposalMethod::Background,
                    buffer: std::borrow::Cow::Borrowed(&row),
                    ..Default::default()
                })?;
            }
        }
        let scene = r#"<scene width="2" height="1" frame-rate="20">
          <sequence begin="1f" dur="0.05s" source-start="0.02s">
            <sequence href="cut.gif" begin="0f" dur="0.1s" source-start="0s"/>
          </sequence>
        </scene>"#;
        let doc = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            scene.to_owned(),
        )?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let reader = RefCell::default();
        let fps = FrameRate(100, 1);
        let clear = [0; 4];
        let red = [255, 0, 0, 255];
        let green = [0, 255, 0, 255];
        for (frame, expected) in [
            (10, [clear, clear]),
            (6, [red, clear]),
            (7, [clear, green]),
            (4, [clear, clear]),
            (5, [red, clear]),
            (9, [clear, green]),
        ] {
            let raster = scene.paint_frame(
                [2, 1],
                SampleTime::at(frame, None, 0),
                fps,
                true,
                &reader,
                None,
            )?;
            assert_eq!(
                [pixel(&raster, 0, 0), pixel(&raster, 1, 0)],
                expected,
                "frame {frame}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_clip_between_pixels_has_the_soft_edge_of_a_still() -> Result<()> {
        let dir = tempfile::tempdir()?;
        {
            let file = std::fs::File::create(dir.path().join("clip.gif"))?;
            let mut gif = gif::Encoder::new(file, 4, 2, &[255, 0, 0, 0, 255, 0])?;
            for row in [[0; 8], [1; 8]] {
                gif.write_frame(&gif::Frame {
                    delay: 4,
                    width: 4,
                    height: 2,
                    buffer: std::borrow::Cow::Borrowed(&row),
                    ..Default::default()
                })?;
            }
        }
        let doc = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            r##"<scene width="8" height="6" frame-rate="25">
          <sequence href="clip.gif" begin="0f" dur="1f" source-start="0s" translate-x="1.25"/>
          <shape translate-x="1.25" translate-y="3">
            <rect anchor-u="0" anchor-v="0" width="4" height="2"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape>
        </scene>"##
                .to_owned(),
        )?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let raster = scene.paint_frame(
            [8, 6],
            SampleTime::at(0, None, 0),
            FrameRate(25, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for (x, coverage) in [(0, 0_u8), (1, 191), (3, 255), (5, 64), (6, 0)] {
            for (y, source) in [(0, "footage"), (3, "still")] {
                let found = pixel(&raster, x, y);
                assert!(
                    found
                        .iter()
                        .zip([coverage, 0, 0, coverage])
                        .all(|(a, b)| a.abs_diff(b) <= 2),
                    "{source} at {x}: {found:?}, expected coverage {coverage}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn enlarged_footage_reads_between_pixels_like_a_still() -> Result<()> {
        // Red, clear, green. The clear pixel is blue underneath.
        let palette = [0, 0, 255, 255, 0, 0, 0, 255, 0];
        let dir = tempfile::tempdir()?;
        {
            let file = std::fs::File::create(dir.path().join("clip.gif"))?;
            let mut gif = gif::Encoder::new(file, 3, 1, &palette)?;
            for row in [[1, 0, 2], [2, 0, 1]] {
                gif.write_frame(&gif::Frame {
                    delay: 4,
                    width: 3,
                    height: 1,
                    transparent: Some(0),
                    dispose: gif::DisposalMethod::Background,
                    buffer: std::borrow::Cow::Borrowed(&row),
                    ..Default::default()
                })?;
            }
        }
        {
            let file = std::fs::File::create(dir.path().join("still.png"))?;
            let mut png = png::Encoder::new(file, 3, 1);
            png.set_color(png::ColorType::Rgba);
            png.write_header()?
                .write_image_data(&[255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 255])?;
        }
        let doc = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            r#"<scene width="24" height="4" frame-rate="25">
          <sequence href="clip.gif" begin="0f" dur="1f" source-start="0s" scale-x="8" scale-y="2"/>
          <shape translate-y="2">
            <rect anchor-u="0" anchor-v="0" width="24" height="2"/>
            <fill><paint><image href="still.png"/></paint></fill>
          </shape>
        </scene>"#
                .to_owned(),
        )?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let raster = scene.paint_frame(
            [24, 4],
            SampleTime::at(0, None, 0),
            FrameRate(25, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for x in 0..24 {
            // Each source pixel is eight wide, with its center at 4, 12 and 20.
            let toward = (x as f32 + 0.5 - 12.) / 8.;
            let coverage = (255. * toward.abs().min(1.)).round() as u8;
            let expected = match toward < 0. {
                true => [coverage, 0, 0, coverage],
                false => [0, coverage, 0, coverage],
            };
            for (y, source) in [(1, "footage"), (3, "still")] {
                let found = pixel(&raster, x, y);
                assert!(
                    found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1),
                    "{source} at {x}: {found:?}, expected {expected:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn webp_placement_uses_native_size_and_preserves_disposal_alpha() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/images/webp/patches.generated.webp");
        std::fs::copy(fixture, dir.path().join("clip.webp"))?;
        let doc = Arc::new(NcfDocument::parse(dir.path().join("cut.nothing"), r#"<scene width="8" height="4" frame-rate="25">
          <sequence href="clip.webp" begin="0f" dur="0.1s" source-start="0.02s" translate-x="2" translate-y="1"/>
        </scene>"#.to_owned())?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let reader = RefCell::default();
        let clear = [0; 4];
        for (frame, expected) in [
            (1, [clear, [0, 255, 0, 255]]),
            (0, [[255, 0, 0, 255], clear]),
            (5, [clear, clear]),
        ] {
            let raster = scene.paint_frame(
                [8, 4],
                SampleTime::at(frame, None, 0),
                FrameRate(50, 1),
                true,
                &reader,
                None,
            )?;
            assert_eq!(
                [pixel(&raster, 2, 1), pixel(&raster, 5, 1)],
                expected,
                "frame {frame}"
            );
            assert_eq!(pixel(&raster, 1, 1), clear);
            assert_eq!(pixel(&raster, 6, 1), clear);
        }
        Ok(())
    }

    #[test]
    fn movie_placement_reads_relative_vfr_presentation_time() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        std::fs::copy(fixture, dir.path().join("clip.mp4"))?;
        let doc = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            r#"<scene width="640" height="360" frame-rate="24">
          <sequence href="clip.mp4" begin="1/60s" dur="1/6s" source-start="1/5s"/>
        </scene>"#
                .to_owned(),
        )?);
        let scene = Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})?;
        let reader = RefCell::default();
        for (frame, expected) in [
            (5, Some(7)),
            (4, Some(6)),
            (0, None),
            (1, Some(6)),
            (5, Some(7)),
            (11, None),
        ] {
            let raster = scene.paint_frame(
                [640, 360],
                SampleTime::at(frame, None, 0),
                FrameRate(60, 1),
                true,
                &reader,
                None,
            )?;
            let observed = (pixel(&raster, 16, 344)[3] != 0).then(|| {
                (0..7).fold(0, |number, bit| {
                    number | (u32::from(pixel(&raster, 16 + 16 * bit, 344)[0] > 128) << bit)
                })
            });
            assert_eq!(observed, expected, "frame {frame}");
        }
        Ok(())
    }
}
