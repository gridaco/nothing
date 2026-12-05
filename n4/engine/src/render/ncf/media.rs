use crate::{
    FrameRate,
    media::{
        FrameAlpha, IndexedVideo, VideoReader,
        probe::{Holds, probe},
    },
    project_watch::{FileStamp, stamp},
};
use anyhow::{Context, Result, bail, ensure};
use n4_format::ncf::{ExactTime, Placement};
use skia_safe::{AlphaType, Canvas, ColorSpace, ColorType, Data, ImageInfo, images};
use std::{
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};

pub(super) struct Picture {
    path: PathBuf,
    revision: FileStamp,
    index: Option<IndexedVideo>,
    has_soundtrack: bool,
}

impl Picture {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let revision = stamp(path).with_context(|| format!("read {}", path.display()))?;
        let probe = probe(path, FrameRate(1, 1))?
            .with_context(|| format!("unsupported NCF sequence source {}", path.display()))?;
        let index = match probe.holds {
            Holds::Movie => Some(IndexedVideo::open_native(path)?),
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
        ensure!(
            stamp(path).as_ref() == Some(&revision),
            "source changed while preparing {}",
            path.display()
        );
        Ok(Self {
            path: path.to_owned(),
            revision,
            index,
            has_soundtrack: probe.sound,
        })
    }

    pub(super) fn is_current(&self, path: &Path) -> bool {
        self.path == path && stamp(path).as_ref() == Some(&self.revision)
    }

    pub(super) fn index(&self) -> Option<&IndexedVideo> {
        self.index.as_ref()
    }

    pub(super) fn validate(&self, placement: &Placement, muted: bool) -> Result<()> {
        if let Some(index) = self.index() {
            ensure!(
                muted || !self.has_soundtrack,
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
        let Some(index) = self.index() else {
            return Ok(());
        };
        let (frame, _) = reader.read_at(index, time)?;
        let size = index.size().map(|n| n as i32);
        let alpha = match frame.alpha {
            FrameAlpha::Opaque => AlphaType::Opaque,
            FrameAlpha::Straight => AlphaType::Unpremul,
        };
        let info = ImageInfo::new(
            (size[0], size[1]),
            ColorType::RGBA8888,
            alpha,
            ColorSpace::new_srgb(),
        );
        let image =
            images::raster_from_data(&info, Data::new_copy(&frame.rgba), info.min_row_bytes())
                .context("create NCF movie sample")?;
        canvas.draw_image(&image, (0., 0.), None);
        Ok(())
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.revision == other.revision
    }
}

impl Eq for Picture {}

impl Hash for Picture {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.path.hash(state);
        self.revision.hash(state);
    }
}
