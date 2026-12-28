//! Immutable rendered material inputs retained by last use across seeks and placements.
use super::{LiveSurface, SampleTime};
use std::{collections::VecDeque, sync::Arc};

/// This many pictures are kept, at most.
const ENTRIES: usize = 64;
/// And this much memory for all of them.
const BYTES: usize = 32 << 20;

#[derive(Default)]
pub(crate) struct LiveSurfaceCache {
    entries: VecDeque<Entry>,
    bytes: usize,
}

struct Entry {
    surface: Arc<LiveSurface>,
    time: SampleTime,
    view: wgpu::TextureView,
    diagnostics: Vec<crate::RenderDiagnostic>,
    bytes: usize,
}

impl LiveSurfaceCache {
    pub(crate) fn get(
        &mut self,
        surface: &LiveSurface,
        time: SampleTime,
    ) -> Option<wgpu::TextureView> {
        let index = self
            .entries
            .iter()
            .rposition(|entry| entry.time == time && entry.surface.as_ref() == surface)?;
        let entry = self.entries.remove(index)?;
        let view = entry.view.clone();
        for diagnostic in &entry.diagnostics {
            crate::render_policy::record(diagnostic.clone());
        }
        self.entries.push_back(entry);
        Some(view)
    }

    pub(crate) fn insert(
        &mut self,
        surface: &LiveSurface,
        time: SampleTime,
        view: wgpu::TextureView,
        diagnostics: Vec<crate::RenderDiagnostic>,
    ) {
        // Live output is single-sampled RGBA8, with one mip and array layer.
        let texture = view.texture();
        let bytes = texture.width() as usize * texture.height() as usize * 4;
        if bytes > BYTES {
            return;
        }
        let surface = self
            .entries
            .iter()
            .rev()
            .find(|entry| entry.surface.as_ref() == surface)
            .map(|entry| Arc::clone(&entry.surface))
            .unwrap_or_else(|| Arc::new(surface.clone()));
        while self.entries.len() >= ENTRIES || self.bytes + bytes > BYTES {
            let entry = self
                .entries
                .pop_front()
                .expect("occupied live surface cache");
            self.bytes -= entry.bytes;
        }
        self.entries.push_back(Entry {
            surface,
            time,
            view,
            diagnostics,
            bytes,
        });
        self.bytes += bytes;
    }

    pub(super) fn retain(&mut self, keep: impl Fn(&LiveSurface) -> bool) {
        self.entries.retain(|entry| keep(&entry.surface));
        self.bytes = self.entries.iter().map(|entry| entry.bytes).sum();
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        FrameRate,
        graphics::{Exposure, SceneLayer, SurfaceRole},
        render::{gpu::Card, ncf::testing},
    };
    use anyhow::{Context, Result};

    fn surface(scene: SceneLayer, size: [u32; 2]) -> LiveSurface {
        LiveSurface {
            slot: "/Print".into(),
            role: SurfaceRole::Unlit,
            size,
            scene,
            emission: 1f32.try_into().unwrap(),
            glow: 1f32.try_into().unwrap(),
        }
    }

    #[cfg(all(nothing_openusd, feature = "native-decode"))]
    #[test]
    fn changing_fps_discards_prepared_live_video_samples() -> Result<()> {
        use crate::{
            Engine, Project,
            camera::Camera,
            graphics::{AnimatedScalar, Graphic, Scene3d, UsdInstance},
        };
        use std::{fs, path::Path};

        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures");
        let folder = tempfile::tempdir()?;
        fs::copy(
            fixtures.join("video/numbered.generated.mkv"),
            folder.path().join("numbered.mkv"),
        )?;
        fs::write(
            folder.path().join("print.nothing"),
            r#"<scene width="64" height="36" frame-rate="30"><sequence href="numbered.mkv" begin="0s" dur="0.3s" source-start="0s"/></scene>"#,
        )?;
        let still = |value: f32| value.try_into().map(AnimatedScalar::Value);
        let film = |fps| -> Result<Project> {
            let index = format!("composition fps {fps}/1 size 384x216\n[0,12) V1 print.nothing\n");
            fs::write(folder.path().join("composition.timeline"), index)?;
            let mut project = Project::load(folder.path())?;
            let shot = &mut project.shots[0];
            let print = shot.graphic.as_ref().and_then(Graphic::as_scene);
            let print = print.context("the scene on the card")?.clone();
            shot.graphic = Some(Graphic::Scene3d(Box::new(Scene3d {
                pixels_per_meter: 100f32.try_into()?,
                models: vec![UsdInstance {
                    source: fixtures.join("usd/seam.usda"),
                    prim: "/Card".into(),
                    surfaces: vec![surface(print, [64, 36])],
                    ..Default::default()
                }],
                ..Default::default()
            })));
            shot.camera = Some("card".into());
            shot.cameras = vec![Camera::Perspective {
                id: "card".into(),
                position: [still(0.5)?, still(0.5)?, still(2.)?],
                rotation: Default::default(),
                fov_y: still(40.)?,
            }];
            Ok(project)
        };
        let mut engine = Engine::new(film(24)?)?;
        let _ = engine.render(7)?;
        assert!(!engine.graphics.live_surfaces.entries.is_empty());

        let project = film(30)?;
        engine.replace_project(project.clone())?;
        assert!(engine.graphics.live_surfaces.entries.is_empty());
        let after = engine.render(7)?;
        assert_eq!(after.rgba, Engine::new(project)?.render(7)?.rgba);
        Ok(())
    }

    #[test]
    fn live_surfaces_bound_entries_and_bytes_and_keep_active_views_valid() -> Result<()> {
        let (_card, device, queue) = Card::open(wgpu::Backends::all())?;
        let view = |size: u32| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("live sample"),
                    size: wgpu::Extent3d {
                        width: size,
                        height: size,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    sample_count: 1,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let scene = testing::source(r#"<scene width="1" height="1"/>"#)?;
        let scene = Arc::new(scene).layer(FrameRate(24, 1));
        let surface = |side| surface(scene.clone(), [side; 2]);
        let time = |f| SampleTime::at(f, None, 0);
        let mut cache = LiveSurfaceCache::default();
        let s = surface(1);
        let diagnostic = crate::RenderDiagnostic::new(
            "missing_font_family",
            "render",
            "live artwork used a font substitute",
        );
        cache.insert(&s, time(0), view(1), vec![diagnostic.clone()]);
        for f in 1..64 {
            cache.insert(&s, time(f), view(1), vec![]);
        }
        let (active, diagnostics) = crate::render_policy::capture(|| cache.get(&s, time(0)));
        assert_eq!(diagnostics, vec![diagnostic]);
        let active = active.unwrap();
        cache.insert(&s, time(64), view(1), vec![]);
        assert!(
            cache.get(&s, time(1)).is_none(),
            "least recently used entry was evicted"
        );
        assert!(cache.get(&s, time(0)).is_some());
        let open = Exposure {
            samples: 2,
            angle_degrees: 180,
        };
        assert!(
            cache.get(&s, SampleTime::at(10, Some(open), 1)).is_none(),
            "a frame looks different at each moment of an open shutter"
        );
        assert_eq!(cache.entries.len(), 64);
        let large = surface(1024);
        for f in 0..9 {
            cache.insert(&large, time(f), view(1024), vec![]);
        }
        assert_eq!(cache.bytes, 32 << 20);
        assert_eq!(cache.entries.len(), 8);
        assert!(cache.get(&large, time(0)).is_none());
        assert!(cache.get(&s, time(0)).is_none());
        let huge = surface(3072);
        cache.insert(&huge, time(0), view(3072), vec![]);
        assert!(cache.get(&huge, time(0)).is_none());
        cache.retain(|item| item != &large);
        assert_eq!((cache.entries.len(), cache.bytes), (0, 0));
        // Releasing the cache's handle leaves an already returned view valid on the GPU.
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &active,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::RED),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        let id = queue
            .submit([encoder.finish()])
            .context("the view is gone")?;
        device.poll(wgpu::PollType::Wait {
            submission_index: Some(id),
            timeout: None,
        })?;
        Ok(())
    }
}
