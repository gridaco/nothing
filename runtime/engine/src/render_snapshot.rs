//! Source resolution and picture evaluation for the render request runtime.
use crate::{
    Engine, Frame, FrameRate, MAX_SURFACE_DIMENSION, Project,
    graphics::{
        Content, Graphic, PaintCache, PreparedRasterAssets, PreparedTextLayouts, SnapshotArtwork,
    },
    media::assets::SourceProfiles,
    project_watch::ProjectInputs,
    render::{gpu::Gpu, ncf::Scene, text},
    render_runtime::{RenderBackend, RenderSize},
};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::{ExactTime, frame_time, frames_covering, rate_parts};
use std::{
    collections::{BTreeSet, HashMap, hash_map::Entry},
    path::{Path, PathBuf},
    sync::Arc,
};

/// A scene uses its own clock. A composition evaluates its placements on its clock.
/// Named paths resolve relative to the opened project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SnapshotSource {
    #[default]
    Project,
    Scene(PathBuf),
    Composition(PathBuf),
}

/// Frames address boundaries on the requested source's frame grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SampleTime {
    Frame(u32),
    Seconds(ExactTime),
}

pub(crate) struct SamplePlan {
    frame: u32,
    fraction: Option<(u32, u32)>,
    target: RasterTarget,
}

/// Final pixel grid and its sampling policy. An equal-sized fit only
/// differs from native sampling for a fractional standalone viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RasterTarget {
    pub(crate) size: [u32; 2],
    pub(crate) fit: bool,
    /// Its scenes may be painted in fewer passes, because something moves.
    pub(crate) draft: bool,
}

impl RasterTarget {
    pub(crate) fn native(size: [u32; 2]) -> Self {
        Self {
            size,
            fit: false,
            draft: false,
        }
    }

    /// The same pixels, as a draft or finished.
    pub(crate) fn with_draft(self, draft: bool) -> Self {
        Self { draft, ..self }
    }

    /// Whether a picture that was made for this target can be shown where
    /// `wanted` is asked for. A finished one also does where a draft would.
    pub(crate) fn serves(self, wanted: Self) -> bool {
        self == wanted || self == wanted.with_draft(false)
    }

    /// Thumbnail callers with a width contract calculate their integer extent
    /// first, then use it as the same direct raster grid as a fitted request.
    pub(crate) fn for_extent(authored: [u32; 2], size: [u32; 2]) -> Self {
        Self {
            fit: size != authored,
            ..Self::native(size)
        }
    }

    #[cfg(any(test, feature = "host-audio"))]
    pub(crate) fn resolve(project: &Project, size: RenderSize) -> Result<Self> {
        let (viewport, standalone) = authored_viewport(project, None)?;
        Self::for_viewport(project.size, viewport, standalone, size)
    }

    pub(crate) fn for_viewport(
        native: [u32; 2],
        viewport: [f64; 2],
        standalone: bool,
        size: RenderSize,
    ) -> Result<Self> {
        let RenderSize::Fit(bounds) = size else {
            return Ok(Self::native(native));
        };
        let fractional = viewport != native.map(f64::from);
        ensure!(
            !fractional || standalone,
            "a fractional spatial studio viewport supports only native output"
        );
        let size = fit(viewport, bounds)?;
        Ok(Self {
            fit: fractional || size != native,
            ..Self::native(size)
        })
    }

    pub(crate) fn scale(self, authored: [u32; 2]) -> [f64; 2] {
        std::array::from_fn(|axis| f64::from(self.size[axis]) / f64::from(authored[axis]))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RenderViewport {
    pub(crate) authored: [u32; 2],
    pub(crate) raster: RasterTarget,
}

impl From<[u32; 2]> for RenderViewport {
    fn from(authored: [u32; 2]) -> Self {
        Self {
            authored,
            raster: RasterTarget::native(authored),
        }
    }
}

fn authored_viewport(project: &Project, viewport: Option<[f64; 2]>) -> Result<([f64; 2], bool)> {
    let native = project.size.map(f64::from);
    let scene = standalone_scene(project);
    let viewport = match (viewport, scene) {
        (Some(viewport), _) => viewport,
        (None, Some(scene)) => scene.document().viewport()?.unwrap_or(native),
        (None, None) => native,
    };
    Ok((viewport, scene.is_some()))
}

pub(crate) struct SourceSnapshot {
    project: Project,
    viewport: [f64; 2],
    end: ExactTime,
    graphics: SnapshotArtwork,
    sources: SourceProfiles,
    paragraph: Option<text::Paragraph>,
    use_final_store: bool,
}

impl SourceSnapshot {
    pub(crate) fn frame_rate(&self) -> FrameRate {
        self.project.fps
    }

    pub(crate) fn frame_count(&self) -> Result<u32> {
        let FrameRate(numerator, denominator) = self.frame_rate();
        frames_covering(
            &self.end,
            &ExactTime::new(numerator.into(), denominator.into()),
        )
    }

    pub(crate) fn open(path: &Path, source: &SnapshotSource) -> Result<Self> {
        let (document, mut inputs) = ProjectInputs::load(path)?;
        let (project, end, viewport) =
            document.picture_source(source, Some(&mut |path, _| inputs.observe(path)))?;
        let snapshot = Self::pin(project, end, viewport, Some(&inputs), None, None)?;
        inputs.check()?;
        Ok(snapshot)
    }

    /// Whether the shaders of the project may run. Opening it runs none.
    pub(crate) fn with_shaders(mut self, allowed: bool) -> Self {
        self.project.allow_shaders = allowed;
        self
    }

    pub(crate) fn capture(project: &Project, source: &SnapshotSource) -> Result<Self> {
        ensure!(
            matches!(source, SnapshotSource::Project),
            "named sources require the authored project context"
        );
        Self::pin(project.clone(), None, None, None, None, None)
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn capture_project(
        snapshot: &crate::host::ProjectSnapshot,
        source: &SnapshotSource,
    ) -> Result<Self> {
        let (project, end, viewport) = snapshot.document.picture_source(source, None)?;
        // Accepted caches can outlive their files. Only check paths that this
        // capture must still open, such as an unused movie in a child timeline.
        let mut source = Self::pin(
            project,
            end,
            viewport,
            Some(&snapshot.inputs),
            Some(&snapshot.raster_assets),
            Some(&snapshot.text_layouts),
        )?;
        source.use_final_store = true;
        Ok(source)
    }

    fn pin(
        mut project: Project,
        end: Option<ExactTime>,
        viewport: Option<[f64; 2]>,
        observations: Option<&ProjectInputs>,
        assets: Option<&PreparedRasterAssets>,
        layouts: Option<&PreparedTextLayouts>,
    ) -> Result<Self> {
        project.validate()?;
        let mut scenes = HashMap::new();
        for scope in project.graphic_scopes_mut() {
            freeze_fonts(scope, &mut scenes)?;
        }
        let end = match end {
            Some(end) => end,
            None => frame_time(project.duration()?, project.fps.0, project.fps.1),
        };
        let check = |path: &Path| {
            if let Some(observations) = observations {
                observations.check_file(path)?;
            }
            Ok(())
        };
        let mut graphics = PaintCache::default();
        if let Some(assets) = assets {
            graphics.install_raster_assets(assets);
        } else {
            graphics.install_raster_assets(&PreparedRasterAssets::prepare_pinned(&project)?);
        }
        if let Some(layouts) = layouts {
            graphics.install_text_layouts(layouts);
        } else {
            graphics.place_text_anchors(&mut project, None)?;
        }
        graphics.prepare_snapshot(&project, &check)?;
        let empty = SourceProfiles::new();
        let accepted = assets.map_or(&empty, |assets| &assets.profiles);
        let pending: BTreeSet<_> = project
            .shots
            .iter()
            .filter_map(|shot| shot.source.as_deref().map(|path| (path, project.size)))
            .chain(
                project
                    .video_clips()
                    .into_iter()
                    .map(|clip| (clip.source.as_path(), clip.size)),
            )
            .filter(|(path, size)| {
                !accepted.contains_key(&(path.to_path_buf(), *size))
                    && graphics.animations.get(path).is_none()
            })
            .map(|(path, _)| path)
            .collect();
        for path in &pending {
            check(path)?;
        }
        if pending
            .iter()
            .any(|path| !graphics.animations.contains(path))
        {
            graphics.animations =
                crate::media::assets::PreparedAnimations::prepare(&project, |_| {
                    Some(&graphics.animations)
                })?;
        }
        let sources = graphics.animations.profiles(&project, accepted, true)?;
        for path in pending {
            check(path)?;
        }
        let title = &project.title;
        if !title.text.is_empty() {
            check(&title.font)?;
        }
        let paragraph = text::paint_project_title(title)?;
        if !title.text.is_empty() {
            check(&title.font)?;
        }
        Gpu::validate_backdrop_scratch(&project, &graphics)?;
        Gpu::validate_shadow_scratch(&project, &graphics)?;
        Gpu::validate_source_blur_scratch(&project, &graphics)?;
        let (viewport, _) = authored_viewport(&project, viewport)?;
        Ok(Self {
            project,
            viewport,
            end,
            graphics: SnapshotArtwork::from_cache(graphics),
            sources,
            paragraph,
            use_final_store: false,
        })
    }

    pub(crate) fn validate_sample(
        &self,
        time: &SampleTime,
        size: RenderSize,
        draft: bool,
    ) -> Result<SamplePlan> {
        let fps = self.project.fps;
        let sample = match time {
            SampleTime::Frame(frame) => frame_time(*frame, fps.0, fps.1),
            SampleTime::Seconds(time) => time.clone(),
        };
        ensure!(
            sample >= ExactTime::default() && sample < self.end,
            "sample {sample}s is outside the source's picture interval"
        );
        let rate = ExactTime::new(fps.0.into(), fps.1.into());
        let covered = frames_covering(&sample, &rate)?;
        let at_end = frame_time(covered, fps.0, fps.1);
        let (frame, fraction) = if sample == at_end {
            (covered, None)
        } else {
            ensure!(
                self.project.exposure.is_none(),
                "a fractional sample with authored exposure is unsupported"
            );
            let frame = covered - 1;
            let part = (sample - frame_time(frame, fps.0, fps.1)) * rate;
            let fraction =
                rate_parts(&part).context("fractional sample exceeds supported exact precision")?;
            (frame, Some(fraction))
        };
        self.project.shot_at(frame)?;
        let target = RasterTarget::for_viewport(
            self.project.size,
            self.viewport,
            standalone_scene(&self.project).is_some(),
            size,
        )?;
        Ok(SamplePlan {
            frame,
            fraction,
            target: target.with_draft(draft),
        })
    }

    #[cfg(test)]
    pub(crate) fn prepare(&self, backend: RenderBackend) -> Result<Engine> {
        self.prepare_with_policy(backend, crate::RenderPolicy::default())
    }

    pub(crate) fn prepare_with_policy(
        &self,
        backend: RenderBackend,
        policy: crate::RenderPolicy,
    ) -> Result<Engine> {
        let (render_selection, gpu) = crate::RenderSelection::open(backend, policy)?;
        let mut graphics = self.graphics.cache();
        for layers in self.project.graphic_scopes() {
            gpu.validate_effects(layers, &mut graphics, self.project.size)?;
        }
        let mut engine = Engine {
            project: self.project.clone(),
            revision: 0,
            worker: crate::next_worker_id(),
            gpu,
            render_selection,
            sources: self.sources.clone(),
            reader: Default::default(),
            paragraph: self.paragraph.clone(),
            graphics,
            path_tracer: Default::default(),
        };
        if self.use_final_store && Engine::path_trace_unavailable().is_none() {
            let _ = engine.persist_finals_in_user_cache();
        }
        Ok(engine)
    }

    pub(crate) fn render_prepared(
        &self,
        engine: &mut Engine,
        plan: SamplePlan,
    ) -> Result<(Frame, String)> {
        engine.graphics.finals.take_pending();
        let picture = engine.render_view_at(plan.frame, None, None, plan.fraction, plan.target)?;
        Ok((picture, engine.adapter_name().to_owned()))
    }
}

fn standalone_scene(project: &Project) -> Option<&Arc<Scene>> {
    let [shot] = project.shots.as_slice() else {
        return None;
    };
    let [graphic] = shot.graphics.as_slice() else {
        return None;
    };
    match &graphic.content {
        Content::Ncf {
            scene,
            standalone: true,
            ..
        } => Some(scene),
        _ => None,
    }
}

fn freeze_fonts(
    graphics: &mut [Graphic],
    captured: &mut HashMap<*const Scene, Arc<Scene>>,
) -> Result<()> {
    for graphic in graphics {
        match &mut graphic.content {
            Content::Ncf { scene, .. } => {
                let captured = match captured.entry(Arc::as_ptr(scene)) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => entry.insert(scene.freeze_fonts()?),
                };
                *scene = Arc::clone(captured);
            }
            Content::Group { children } | Content::TransformGroup { children } => {
                freeze_fonts(children, captured)?;
            }
            Content::Scene3d(scene) => {
                for model in &mut scene.models {
                    for surface in &mut model.surfaces {
                        freeze_fonts(&mut surface.layers, captured)?;
                    }
                }
                for plane in &mut scene.planes {
                    freeze_fonts(std::slice::from_mut(plane.text.as_mut()), captured)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn fit([w, h]: [f64; 2], [max_width, max_height]: [u32; 2]) -> Result<[u32; 2]> {
    ensure!(
        (1..=MAX_SURFACE_DIMENSION).contains(&max_width)
            && (1..=MAX_SURFACE_DIMENSION).contains(&max_height),
        "output bounds must be between 1 and {MAX_SURFACE_DIMENSION} pixels per axis"
    );
    let [bw, bh] = [max_width, max_height].map(f64::from);
    let fitted = if bw * h <= bh * w {
        [bw, (bw * h / w).round().clamp(1., bh)]
    } else {
        [(bh * w / h).round().clamp(1., bw), bh]
    };
    Ok(fitted.map(|side| side as u32))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use nothing_format::ncf::seconds;
    use std::fs;

    fn render(snapshot: &SourceSnapshot, time: SampleTime, bounds: [u32; 2]) -> Result<Frame> {
        let mut worker = snapshot.prepare(RenderBackend::Auto)?;
        sample(snapshot, &mut worker, time, bounds)
    }

    fn sample(
        snapshot: &SourceSnapshot,
        worker: &mut Engine,
        time: SampleTime,
        bounds: [u32; 2],
    ) -> Result<Frame> {
        let plan = snapshot.validate_sample(&time, RenderSize::Fit(bounds), false)?;
        Ok(snapshot.render_prepared(worker, plan)?.0)
    }

    fn pixel(frame: &Frame, x: u32, y: u32) -> [u8; 4] {
        let offset = (4 * (y * frame.size[0] + x)) as usize;
        frame.rgba[offset..offset + 4].try_into().unwrap()
    }

    fn swatch(path: &Path, rgba: [u8; 4]) -> Result<()> {
        let mut encoder = png::Encoder::new(fs::File::create(path)?, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header()?.write_image_data(&rgba)?;
        Ok(())
    }

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    #[test]
    fn a_thin_streak_keeps_its_ink_and_a_ramp_its_steps() -> Result<()> {
        // Original CC0 test art. The quarter-pixel rail crosses sample
        // rows at an angle. The second stroke has a linear alpha ramp.
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::write(
            root.join("rail.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="12"><path d="M0 5.875H100V6.125H0Z"/></svg>"#,
        )?;
        let mut encoder = png::Encoder::new(fs::File::create(root.join("ramp.png"))?, 256, 1);
        encoder.set_color(png::ColorType::Rgba);
        let ramp: Vec<_> = (0..=255).flat_map(|a| [0, 0, 0, a]).collect();
        encoder.write_header()?.write_image_data(&ramp)?;
        let scene = root.join("samples.nothing");
        fs::write(
            &scene,
            r##"<scene width="300" height="120" background="#FFFFFFFF">
            <shape><path d="M20 20L220 76"/><stroke stroke-width="12"><brush type="stretch" href="./rail.svg"/><paint><solid color="#000000FF"/></paint></stroke></shape>
            <shape><line x1="20" y1="100" x2="276" y2="100"/><stroke stroke-width="12"><brush type="stretch" href="./ramp.png"/><paint><solid color="#000000FF"/></paint></stroke></shape>
        </scene>"##,
        )?;
        let source = SourceSnapshot::open(&scene, &SnapshotSource::Project)?;
        let picture = render(&source, SampleTime::Frame(0), [300, 120])?;
        for x in 0..256 {
            let gray = pixel(&picture, 20 + x, 100)[0];
            assert!(gray.abs_diff(255 - x as u8) <= 2, "ramp x={x}, gray={gray}");
        }
        // As much ink as the rail has area.
        let mut ink = 0u32;
        for y in 10..85 {
            for x in 10..230 {
                ink += u32::from(255 - pixel(&picture, x, y)[0]);
            }
        }
        let area = f64::from(ink) / 255.;
        let expected = 200f64.hypot(56.) * 0.25;
        assert!(
            (area - expected).abs() < expected * 0.02,
            "the streak covers {area}, expected {expected}",
        );
        Ok(())
    }

    #[test]
    fn fitted_fractional_viewport_preserves_aspect_and_framing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let path = root.join("canvas.nothing");
        fs::write(
            &path,
            r##"<scene width="3.7" height="7.9" background="#0000FFFF">
                <shape>
                    <rect anchor-u="0" anchor-v="0" width="1.85" height="7.9"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
            </scene>"##,
        )?;
        fs::write(
            root.join("composition.timeline"),
            "composition fps 24/1 size 16x16\n[0,1) V1 canvas.nothing\n",
        )?;
        let standalone = SourceSnapshot::open(&path, &SnapshotSource::Project)?;
        let named = SourceSnapshot::open(root, &SnapshotSource::Scene("canvas.nothing".into()))?;
        for source in [&standalone, &named] {
            let mut worker = source.prepare(RenderBackend::Auto)?;
            let time = SampleTime::Frame(0);
            let legacy = worker.render(0)?;
            let picture = sample(source, &mut worker, time.clone(), [80, 80])?;
            assert_eq!(picture.size, [37, 80]);
            assert_eq!(pixel(&picture, 5, 79), RED);
            assert_eq!(pixel(&picture, 26, 79), BLUE);
            assert_eq!(pixel(&picture, 25, 20), BLUE);
            let same_size_fit = sample(source, &mut worker, time.clone(), [4, 8])?;
            assert_eq!(same_size_fit.size, legacy.size);
            assert_eq!(pixel(&same_size_fit, 3, 7), BLUE);
            assert_ne!(same_size_fit.rgba, legacy.rgba);
            let native = source.validate_sample(&time, RenderSize::Native, false)?;
            let (native, _) = source.render_prepared(&mut worker, native)?;
            assert_eq!(native.size, [4, 8]);
            assert_eq!(native.rgba, legacy.rgba);
        }
        let film = SourceSnapshot::open(root, &SnapshotSource::Project)?;
        assert_eq!(
            render(&film, SampleTime::Frame(0), [80, 80])?.size,
            [80, 80]
        );
        Ok(())
    }

    #[test]
    fn fitted_composition_paints_artwork_and_reads_back_at_odd_width() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::write(
            root.join("composition.timeline"),
            "composition fps 24/1 size 130x80\n[0,1) V1 artwork.nothing\n",
        )?;
        fs::write(
            root.join("artwork.nothing"),
            r##"<scene width="130" height="80" background="#000000FF">
              <shape>
                <rect anchor-u="0" anchor-v="0" offset-x="6" offset-y="8" width="24" height="20"/>
                <fill><paint><solid color="#FF0000FF"/></paint></fill>
                <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="6"
                    offset-y="8" width="12" height="20"/></shape></mask>
              </shape>
              <shape>
                <rect anchor-u="0" anchor-v="0" offset-x="34" offset-y="14" width="22" height="26"/>
                <stroke stroke-width="12"><paint><solid color="#00FF00FF"/></paint></stroke>
              </shape>
              <shape>
                <rect anchor-u="0" anchor-v="0" offset-x="68" offset-y="12" width="20" height="20"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                <filter><blur sigma="4"/></filter>
              </shape>
              <shape>
                <rect anchor-u="0" anchor-v="0" offset-x="68" offset-y="48" width="20" height="20"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
              </shape>
              <shape>
                <rect anchor-u="0" anchor-v="0" offset-x="58" offset-y="38" width="40" height="40"/>
                <backdrop-filter><blur sigma="4"/></backdrop-filter>
              </shape>
              <shape>
                <text x="104" y="22" font-size="14" line-height="22" inline-size="16"
                      font-family="Snapshot Face">A A</text>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
              </shape>
            </scene>"##,
        )?;
        fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"Snapshot Face","weight":400,"path":"face.ttf"}]"#,
        )?;
        fs::write(
            root.join("face.ttf"),
            include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        let source = SourceSnapshot::open(root, &SnapshotSource::Project)?;
        let time = SampleTime::Frame(0);
        let mut worker = source.prepare(RenderBackend::Auto)?;
        let native = source.validate_sample(&time, RenderSize::Native, false)?;
        let first = source.render_prepared(&mut worker, native)?.0;
        let fitted = sample(&source, &mut worker, time.clone(), [65, 65])?;
        assert_eq!(fitted.size, [65, 40]);
        assert_eq!(fitted.rgba.len(), 65 * 40 * 4);
        let trace = &fitted.trace.graphics;
        assert_eq!(trace.final_target_size, [65, 40]);
        assert_eq!(trace.readback_size, [65, 40]);
        assert_eq!(trace.readback_row_pitch, 512);
        assert_eq!(trace.ncf_artwork_extent, [65, 40]);
        assert_eq!(trace.raster_paints, 1);
        assert_eq!(trace.ncf_gpu_paints, 1);

        let green = [0, 255, 0, 255];
        for (x, y, color) in [
            (6, 9, RED),
            (10, 9, BLACK),
            (13, 12, BLACK),
            (15, 12, green),
            (18, 12, green),
            (21, 12, BLACK),
        ] {
            assert_eq!(pixel(&fitted, x, y), color, "at {x}, {y}");
            assert_eq!(pixel(&first, 2 * x, 2 * y), color);
        }
        // Both blurs look the same around the same authored edge.
        for (fitted_y, native_y) in [(10, 20), (28, 56)] {
            let values = [31, 33, 35, 39].map(|x| pixel(&fitted, x, fitted_y)[0]);
            assert!(
                values.windows(2).all(|pair| pair[0] < pair[1]),
                "{values:?}"
            );
            for (x, fitted_value) in [31, 33, 35, 39].into_iter().zip(values) {
                let native_value = pixel(&first, 2 * x, native_y)[0];
                assert!(
                    fitted_value.abs_diff(native_value) <= 30,
                    "at {x}, {fitted_y}: {fitted_value} vs {native_value}"
                );
            }
        }
        let line_has_ink = |picture: &Frame, scale: u32, y: std::ops::Range<u32>| {
            y.into_iter()
                .any(|y| (52 * scale..61 * scale).any(|x| pixel(picture, x, y)[0] > 80))
        };
        assert!(line_has_ink(&first, 2, 10..23));
        assert!(line_has_ink(&first, 2, 32..45));
        assert!(line_has_ink(&fitted, 1, 5..12));
        assert!(line_has_ink(&fitted, 1, 16..23));
        assert!(!line_has_ink(&fitted, 1, 12..15));

        let smaller = sample(&source, &mut worker, time.clone(), [39, 39])?;
        assert_eq!(smaller.trace.graphics.ncf_artwork_extent, [39, 24]);
        assert_eq!(smaller.trace.graphics.raster_paints, 1);
        let native = source.validate_sample(&time, RenderSize::Native, false)?;
        let again = source.render_prepared(&mut worker, native)?.0;
        assert_eq!(again.rgba, first.rgba);
        assert_eq!(again.trace.graphics.ncf_artwork_extent, [130, 80]);
        assert_eq!(again.trace.graphics.raster_hits, 1);
        let fitted_again = sample(&source, &mut worker, time.clone(), [65, 60])?;
        assert_eq!(fitted_again.rgba, fitted.rgba);
        assert_eq!(fitted_again.trace.graphics.raster_hits, 1);
        Ok(())
    }

    #[test]
    fn a_draft_is_kept_until_the_finished_picture_is_there() -> Result<()> {
        use crate::RenderFidelity::{Draft, Raster};
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("badge.nothing");
        std::fs::write(
            &path,
            r##"<scene width="96" height="64" frame-rate="24" background="#102030FF">
                <shape translate-x="47.3" translate-y="31.6"><ellipse rx="30.5" ry="18.5"/>
                <fill><paint><solid color="#FFC070FF"/></paint></fill></shape>
            </scene>"##,
        )?;
        let source = SourceSnapshot::open(&path, &SnapshotSource::Project)?;
        let mut worker = source.prepare(RenderBackend::Auto)?;
        let mut show = |draft| -> Result<_> {
            let time = SampleTime::Frame(0);
            let plan = source.validate_sample(&time, RenderSize::Native, draft)?;
            let frame = source.render_prepared(&mut worker, plan)?.0;
            let stats = &frame.trace.graphics;
            let work = (stats.raster_paints, stats.raster_hits, stats.ncf_drafts);
            Ok((frame.rgba, frame.render.fidelity, work))
        };
        let draft = show(true)?;
        assert_eq!((draft.1, draft.2), (Draft, (1, 0, 1)));
        let again = show(true)?;
        assert_eq!((again.1, again.2), (Draft, (0, 1, 1)));
        assert_eq!(again.0, draft.0);
        let finished = show(false)?;
        assert_eq!((finished.1, finished.2), (Raster, (1, 0, 0)));
        // Only the edge of the curve is a little finer.
        let apart = draft
            .0
            .iter()
            .zip(&*finished.0)
            .map(|(a, b)| a.abs_diff(*b));
        let apart = apart.max().unwrap();
        assert!((1..=24).contains(&apart), "{apart}");
        // What is finished also does while something moves.
        let moving = show(true)?;
        assert_eq!((moving.1, moving.2), (Raster, (0, 1, 0)));
        assert_eq!(moving.0, finished.0);
        Ok(())
    }

    #[test]
    fn accepted_reference_and_image_survive_replacement_before_first_request() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let scene = root.join("root.nothing");
        let child = root.join("child.nothing");
        let image = root.join("pixel.png");
        let leaf = r##"<scene width="16" height="8">
          <shape>
            <rect anchor-u="0" anchor-v="0" width="8" height="8"/>
            <fill><paint><image href="pixel.png"/></paint></fill>
          </shape></scene>"##;
        fs::write(
            &scene,
            r##"<scene width="16" height="8" frame-rate="24" background="#000000FF">
            <sequence href="child.nothing" begin="0f" dur="1f" source-start="0s"/>
        </scene>"##,
        )?;
        fs::write(&child, leaf)?;
        swatch(&image, RED)?;
        let old = SourceSnapshot::open(&scene, &SnapshotSource::Project)?;
        #[cfg(feature = "host-audio")]
        let accepted = crate::host::ProjectSnapshot::load(&scene, 0)?;
        swatch(&image, BLUE)?;
        fs::write(
            &child,
            leaf.replace(r#"width="8" height="8""#, r#"width="16" height="8""#),
        )?;
        let new = SourceSnapshot::open(&scene, &SnapshotSource::Project)?;
        let a = render(&old, SampleTime::Frame(0), [8, 8])?;
        let b = render(&new, SampleTime::Frame(0), [8, 8])?;
        assert_eq!(a.size, [8, 4]);
        assert_eq!(a.rgba.len(), 8 * 4 * 4);
        assert_eq!(pixel(&a, 1, 1), RED);
        assert_eq!(pixel(&a, 6, 1), BLACK);
        assert_eq!(pixel(&b, 1, 1), BLUE);
        assert_eq!(pixel(&b, 6, 1), BLUE);
        #[cfg(feature = "host-audio")]
        {
            let linked = SourceSnapshot::capture_project(
                &accepted,
                &SnapshotSource::Scene("child.nothing".into()),
            )?;
            let picture = render(&linked, SampleTime::Frame(0), [16, 8])?;
            assert_eq!(pixel(&picture, 2, 2), RED);
            // A newly added scene is available in a fresh open. An accepted
            // host revision cannot acquire authorship it never observed.
            fs::write(root.join("added.nothing"), leaf)?;
            let unplaced = SnapshotSource::Scene("added.nothing".into());
            let error = SourceSnapshot::capture_project(&accepted, &unplaced)
                .err()
                .context("unexpected acquisition of an unplaced source")?;
            assert!(
                error
                    .to_string()
                    .contains("outside the accepted project revision")
            );
            let fresh = SourceSnapshot::open(&scene, &unplaced)?;
            assert_eq!(
                pixel(&render(&fresh, SampleTime::Frame(0), [16, 8])?, 2, 2),
                BLUE
            );
        }
        Ok(())
    }

    #[test]
    fn accepted_shader_survives_replacement_before_first_request() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let scene = dir.path().join("scene.nothing");
        let file = dir.path().join("paint.wgsl");
        let shader = |color: &str| {
            format!("fn effect(p: vec2f, color: vec4f) -> vec4f {{ return vec4f({color}, 1.0); }}")
        };
        fs::write(
            &scene,
            r##"<scene width="8" height="8">
            <shape><rect width="64" height="64"/><fill><paint><solid color="#000000FF"/></paint></fill>
            <filter><shader href="paint.wgsl"/></filter></shape></scene>"##,
        )?;
        let open = || -> Result<SourceSnapshot> {
            Ok(SourceSnapshot::open(&scene, &SnapshotSource::Project)?.with_shaders(true))
        };
        fs::write(&file, shader("1.0, 0.0, 0.0"))?;
        let old = open()?;
        fs::write(&file, shader("0.0, 0.0, 1.0"))?;
        let new = open()?;
        fs::remove_file(&file)?;
        for (snapshot, color) in [(&old, RED), (&new, BLUE), (&old, RED)] {
            let picture = render(snapshot, SampleTime::Frame(0), [8, 8])?;
            assert_eq!(pixel(&picture, 1, 1), color);
        }
        Ok(())
    }

    #[test]
    fn direct_scene_keeps_the_project_font_bytes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir(root.join("artwork"))?;
        fs::write(
            root.join("composition.timeline"),
            "composition fps 24/1 size 32x16\n[0,1) V1 artwork/label.nothing\n",
        )?;
        fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"Snapshot Face","weight":400,"path":"face.ttf"}]"#,
        )?;
        fs::write(
            root.join("artwork/label.nothing"),
            r##"<scene width="32" height="16" background="#000000FF">
            <shape><text x="2" y="14" font-size="12" font-family="Snapshot Face">AAA</text>
            <fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
        </scene>"##,
        )?;
        let font = root.join("face.ttf");
        fs::write(
            &font,
            include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        let direct = SnapshotSource::Scene("artwork/label.nothing".into());
        let old_scene = SourceSnapshot::open(root, &direct)?;
        let old_film = SourceSnapshot::open(root, &SnapshotSource::Project)?;
        fs::write(&font, include_bytes!("../../fixtures/fonts/N4GridSans.ttf"))?;
        let new_scene = SourceSnapshot::open(root, &direct)?;
        let old_picture = render(&old_scene, SampleTime::Frame(0), [32, 16])?;
        let old_composition = render(&old_film, SampleTime::Frame(0), [32, 16])?;
        let new_picture = render(&new_scene, SampleTime::Frame(0), [32, 16])?;
        assert_eq!(old_picture.rgba, old_composition.rgba);
        assert_ne!(old_picture.rgba, new_picture.rgba);
        Ok(())
    }

    #[test]
    fn crossing_tonal_artwork_keeps_the_larger_tone() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        // Eight rows across the stroke, 5 units each: clear at both edges,
        // full tone between.
        let rows: Vec<u8> = (0..8)
            .flat_map(|row| [0, 0, 0, if row == 0 || row == 7 { 0 } else { 255 }])
            .collect();
        let mut encoder = png::Encoder::new(fs::File::create(root.join("tone.png"))?, 1, 8);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header()?.write_image_data(&rows)?;
        let path = root.join("crossing.nothing");
        fs::write(
            &path,
            r##"<scene width="200" height="200" background="#FFFFFFFF">
              <shape>
                <path d="M20 100L180 100M100 20L100 180"/>
                <stroke stroke-width="40">
                  <brush type="stretch" href="./tone.png"/>
                  <paint><solid color="#000000FF"/></paint>
                </stroke>
              </shape>
            </scene>"##,
        )?;
        let source = SourceSnapshot::open(&path, &SnapshotSource::Project)?;
        let time = SampleTime::Frame(0);
        let mut worker = source.prepare(RenderBackend::Auto)?;
        let plan = source.validate_sample(&time, RenderSize::Native, false)?;
        let frame = source.render_prepared(&mut worker, plan)?.0;
        assert_eq!(frame.trace.graphics.ncf_gpu_paints, 1);
        // The second piece is drawn later. Its clear edge rows cross the
        // first piece's full tone, which keeps the larger value.
        for x in [82, 100, 117] {
            assert_eq!(pixel(&frame, x, 100), BLACK, "at {x}, 100");
        }
        // Away from the crossing, the clear rows leave the paper.
        assert_eq!(pixel(&frame, 50, 82), [255; 4], "at 50, 82");
        assert_eq!(pixel(&frame, 50, 100), BLACK, "at 50, 100");
        Ok(())
    }

    #[test]
    fn replacement_movie_cannot_use_the_accepted_presentation_index() -> Result<()> {
        use crate::{
            FrameRate,
            media::{IndexedVideo, VideoReader},
        };

        let dir = tempfile::tempdir()?;
        let path = dir.path().join("clip.mkv");
        let original =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/video/numbered.generated.mkv");
        fs::copy(original, &path)?;
        let profile = IndexedVideo::open_movie(&path, 641, 360, FrameRate(30, 1))?;
        // Stored Matroska PTS round 1/30 and 2/30 to 33 and 67 ms.
        assert_eq!(profile.resolve_fraction(0, (99, 100))?, 0);
        assert_eq!(profile.resolve(1)?, 1);
        assert_eq!(profile.resolve_fraction(2, (1, 1000))?, 2);
        let indexed = IndexedVideo::open_native(&path)?;
        let mut reader = VideoReader::default();
        let zero = ExactTime::default();
        let (old, _) = reader.read_at(&indexed, &zero)?;
        let replacement = dir.path().join("replacement.mkv");
        fs::write(&replacement, b"different input")?;
        fs::rename(&replacement, &path)?;
        assert_eq!(reader.read_at(&indexed, &zero)?.0.rgba, old.rgba);
        let error = reader.read_at(&indexed, &seconds("1/10s")?).unwrap_err();
        assert!(
            error.to_string().contains("movie changed after indexing"),
            "{error:#}"
        );
        Ok(())
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn reinstating_a_trimmed_movie_checks_its_accepted_file() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let nested = root.join("nested");
        fs::create_dir(&nested)?;
        let header = "composition fps 30/1 size 641x360\n";
        fs::write(
            root.join("composition.timeline"),
            format!("{header}[0,1) V1 nested\n"),
        )?;
        fs::write(
            nested.join("composition.timeline"),
            format!("{header}[0,1) V1 backdrop.nothing\n[1,2) V1 ../clip.mkv\n"),
        )?;
        fs::write(
            nested.join("backdrop.nothing"),
            r##"<scene background="#FF0000FF"/>"##,
        )?;
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/video/numbered.generated.mkv");
        let movie = root.join("clip.mkv");
        fs::copy(&fixture, &movie)?;
        let source = SnapshotSource::Composition("nested".into());
        let accepted = crate::host::ProjectSnapshot::load(root, 0)?;
        let earlier = SourceSnapshot::capture_project(&accepted, &source)?;
        assert_eq!(earlier.frame_count()?, 2);

        // Same valid bytes on a different inode. A fresh open can index these,
        // but the old revision must keep its observed file identity.
        let replacement = root.join("replacement.mkv");
        fs::copy(&fixture, &replacement)?;
        fs::rename(replacement, movie)?;
        let error = SourceSnapshot::capture_project(&accepted, &source)
            .err()
            .context("a child capture indexed the replacement movie")?;
        assert!(format!("{error:#}").contains("input changed since loading"));
        let fresh = SourceSnapshot::open(root, &source)?;
        assert_eq!(fresh.frame_count()?, 2);
        Ok(())
    }

    #[test]
    fn local_rational_clock_survives_two_composition_slips() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let nested = root.join("nested");
        fs::create_dir(&nested)?;
        fs::write(
            root.join("scene.nothing"),
            r##"<scene width="32" height="16" frame-rate="16" background="#000000FF">
          <shape>
            <rect anchor-u="0" anchor-v="0" width="4" height="16"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
            <animate attributeName="translate-x" fill="freeze">
              <key frame="0" value="0" ease="linear"/><key frame="8" value="16"/>
            </animate>
          </shape>
        </scene>"##,
        )?;
        let header = "composition fps 24/1 size 32x16\n";
        fs::write(
            nested.join("composition.timeline"),
            format!("{header}[0,8) V1 ../scene.nothing in 3\n"),
        )?;
        fs::write(
            root.join("composition.timeline"),
            format!("{header}[0,3) V1 nested in 0\n[3,6) V1 nested in 3\n"),
        )?;
        let direct = SourceSnapshot::open(root, &SnapshotSource::Scene("scene.nothing".into()))?;
        let child = SourceSnapshot::open(root, &SnapshotSource::Composition("nested".into()))?;
        let film = SourceSnapshot::open(root, &SnapshotSource::Project)?;
        let at = |raw: &str| -> Result<SampleTime> { Ok(SampleTime::Seconds(seconds(raw)?)) };
        let bounds = [32, 16];
        let mut direct_worker = direct.prepare(RenderBackend::Auto)?;
        let mut film_worker = film.prepare(RenderBackend::Auto)?;
        // 1/48 second on the film maps through the first slip to 7/48.
        let a = sample(&film, &mut film_worker, at("1/48s")?, bounds)?;
        let expected_a = sample(&direct, &mut direct_worker, at("7/48s")?, bounds)?;
        assert_eq!(a.rgba, expected_a.rgba);
        assert_eq!(pixel(&a, 6, 8), RED);
        // The next placement skips three additional ticks on the child clock.
        let b = sample(&film, &mut film_worker, at("7/48s")?, bounds)?;
        let expected_b = sample(&direct, &mut direct_worker, at("13/48s")?, bounds)?;
        assert_eq!(b.rgba, expected_b.rgba);
        assert_eq!(pixel(&b, 10, 8), RED);
        assert_ne!(a.rgba, b.rgba);
        assert_eq!(render(&child, at("7/48s")?, bounds)?.rgba, b.rgba);
        assert!(
            film.validate_sample(&at("1/4s")?, bounds.into(), false)
                .is_err()
        );
        assert!(
            film.validate_sample(&at("-1/48s")?, bounds.into(), false)
                .is_err()
        );
        assert!(
            film.validate_sample(&SampleTime::Frame(0), [0, 16].into(), false)
                .is_err()
        );
        assert_eq!(
            sample(&film, &mut film_worker, at("1/8s")?, bounds)?.rgba,
            sample(&film, &mut film_worker, SampleTime::Frame(3), bounds)?.rgba,
        );
        Ok(())
    }
}
