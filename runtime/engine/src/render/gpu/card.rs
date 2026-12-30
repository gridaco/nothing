//! The graphics card: how it is opened, and what it says went wrong.
//!
//! A picture may leave the card only if all work for it has finished. On a Mac
//! we ask Metal about every single pass, because wgpu doesn't. On Windows and
//! Linux the system takes the whole card away when it gives up, and wgpu says
//! so. We couldn't try whether that always comes.
#[cfg(target_os = "macos")]
use super::metal_queue::{Ended, MetalQueue};
use super::readback::Returned;
use crate::render_policy::{DeviceLost, GpuArtworkFault};
use anyhow::{Context, Result, anyhow};
use std::{
    error::Error as _,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};

pub(crate) struct Card {
    name: String,
    #[cfg(nothing_n3)]
    pub(super) n3_unavailable: Option<String>,
    /// How long a frame may take before we stop waiting for it.
    pub(super) patience: Duration,
    pub(super) returned: Returned,
    trouble: Arc<Trouble>,
    #[cfg(target_os = "macos")]
    queue: objc2::rc::Retained<MetalQueue>,
}

#[derive(Default)]
struct Trouble {
    loss: OnceLock<Loss>,
    /// The first thing that it refused to do since somebody asked. What it
    /// refuses after that is most often a consequence.
    refusal: Mutex<Option<String>>,
}

/// The card stopped working.
#[derive(Debug, PartialEq)]
struct Loss {
    reason: String,
    /// The passes that it gave up on, by name. What was only lost with them
    /// isn't here. `None` if nobody knows which ones they are.
    passes: Option<Vec<String>>,
}

impl Loss {
    fn new(reason: String) -> Self {
        let passes = None;
        Self { reason, passes }
    }

    /// What the card gave up on among all these passes, if it did.
    #[cfg(target_os = "macos")]
    fn among(ended: &[Ended]) -> Option<Self> {
        let failed = || ended.iter().filter(|pass| pass.error.is_some());
        // The first of equals, because the card works in order.
        let last_to_first = failed().rev();
        let pass = last_to_first.max_by_key(|pass| (!pass.is_victim(), pass.took))?;
        let others = match failed().count() {
            1 => String::new(),
            count => format!(" and {} more", count - 1),
        };
        let reason = format!(
            "the graphics card gave up on \"{}\" ({} ms){others}: {}",
            pass.name,
            pass.took.as_millis(),
            pass.error.as_deref().unwrap_or_default(),
        );
        let causes = failed().filter(|pass| !pass.is_victim());
        let causes: Vec<_> = causes.map(|pass| pass.name.clone()).collect();
        // Metal often says of all that they only lost work, and then it can be
        // another program, or any of them. So can the one that it calls so.
        let passes = (!causes.is_empty()).then_some(causes);
        Some(Self { reason, passes })
    }
}

impl Trouble {
    fn refusal(&self) -> MutexGuard<'_, Option<String>> {
        self.refusal.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Card {
    /// Open the card that the system prefers, with one of these backends.
    pub(crate) fn open(backends: wgpu::Backends) -> Result<(Self, wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .context("request an offscreen GPU adapter")?;
        let info = adapter.get_info();
        let name = format!("{} ({:?})", info.name, info.backend);
        // A card that takes this long for a frame hangs. One in software can be
        // that slow.
        let patience = Duration::from_secs(match info.device_type {
            wgpu::DeviceType::Cpu => 600,
            _ => 30,
        });
        let wanted = wgpu::DeviceDescriptor {
            label: Some("Nothing compositor"),
            ..Default::default()
        };
        use crate::render::path_trace::{self, Tracer};
        let tracer = path_trace::selected()?;
        #[cfg(not(nothing_n3))]
        let Tracer::Reference = tracer;
        #[cfg(nothing_n3)]
        let (wanted, n3_unavailable) = match tracer {
            #[cfg(feature = "cycles")]
            Tracer::Reference => (wanted, None),
            Tracer::N3 => {
                let mut combined = wanted.clone();
                // A virtual device can still play 2D films. Report missing
                // capabilities when the scene actually asks for N3.
                match nothing_spatial_n3::require(&adapter, &mut combined) {
                    Ok(()) => (combined, None),
                    Err(error) => (wanted, Some(error.to_string())),
                }
            }
        };
        let context = "request the native compositor device";
        #[cfg(target_os = "macos")]
        let (device, handle, queue) = MetalQueue::open(&adapter, &wanted).context(context)?;
        #[cfg(not(target_os = "macos"))]
        let (device, handle) =
            pollster::block_on(adapter.request_device(&wanted)).context(context)?;

        let trouble = Arc::new(Trouble::default());
        let lost = Arc::clone(&trouble);
        device.set_device_lost_callback(move |_, reason| {
            let reason = format!("the graphics card was lost: {reason}");
            let _ = lost.loss.set(Loss::new(reason));
        });
        let refused = Arc::clone(&trouble);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let refusal = || format!("the graphics card refused: {}", reason(&error));
            refused.refusal().get_or_insert_with(refusal);
        }));
        let card = Self {
            name,
            #[cfg(nothing_n3)]
            n3_unavailable,
            patience,
            returned: Returned::default(),
            trouble,
            #[cfg(target_os = "macos")]
            queue,
        };
        Ok((card, device, handle))
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// The card stopped working, for this reason. The first reason counts.
    pub(super) fn lose(&self, reason: String) {
        let _ = self.trouble.loss.set(Loss::new(reason));
    }

    /// The names of the passes that made it stop, if the system says that.
    pub(super) fn gave_up_on(&self) -> Option<&[String]> {
        self.trouble.loss.get()?.passes.as_deref()
    }

    pub(super) fn is_lost(&self) -> bool {
        self.trouble.loss.get().is_some()
    }

    /// What went wrong, if anything did. What the card refused stays until
    /// somebody forgives it. A card that stopped working never works again.
    pub(super) fn trouble(&self) -> Option<anyhow::Error> {
        if let Some(loss) = self.trouble.loss.get() {
            return Some(DeviceLost::new(&loss.reason).into());
        }
        let refusal = self.trouble.refusal().clone()?;
        Some(GpuArtworkFault(anyhow!(refusal)).into())
    }

    /// Forget what the card refused to do.
    pub(super) fn forgive(&self) {
        *self.trouble.refusal() = None;
    }

    /// Hand in a pass with this name that waits for a signal, and nobody sends
    /// that. Metal gives up on it after five seconds, and nothing else on the
    /// computer notices.
    #[cfg(all(test, target_os = "macos"))]
    pub(super) fn stall(&self, name: &str) {
        use objc2_foundation::NSString;
        use objc2_metal::{MTLCommandBuffer, MTLCommandQueue, MTLDevice};
        let signal = self.queue.device().newSharedEvent().unwrap();
        let pass = self.queue.commandBuffer().unwrap();
        pass.setLabel(Some(&NSString::from_str(name)));
        pass.encodeWaitForEvent_value((*signal).as_ref(), 1);
        pass.commit();
        // Metal doesn't wait for a signal that is gone.
        std::mem::forget(signal);
    }

    /// What to wait for, if the card started with the work at all. It doesn't
    /// if it refused a part of it, or if it is gone.
    pub(super) fn started(
        &self,
        work: Option<wgpu::SubmissionIndex>,
    ) -> Result<wgpu::SubmissionIndex> {
        // Whoever waits for nothing in particular waits for what came last, and
        // then takes a picture for finished that was never painted.
        work.ok_or_else(|| {
            self.trouble().unwrap_or_else(|| {
                let reason = "the graphics card was lost: it didn't start with its work";
                self.lose(reason.into());
                DeviceLost::new(reason).into()
            })
        })
    }

    /// Whether everything is there that the card was given to do. Ask after
    /// waiting for it, and before a picture is handed out. Says how long the
    /// longest pass took, if the system tells.
    pub(super) fn finished(&self) -> Result<Option<Duration>> {
        #[cfg(target_os = "macos")]
        let longest = {
            let ended = self.queue.ended();
            if let Some(loss) = Loss::among(&ended) {
                let _ = self.trouble.loss.set(loss);
            }
            ended.iter().map(|pass| pass.took).max()
        };
        #[cfg(not(target_os = "macos"))]
        let longest = None;
        match self.trouble() {
            Some(trouble) => Err(trouble),
            None => Ok(longest),
        }
    }
}

/// All that wgpu says about an error, in one line.
fn reason(error: &wgpu::Error) -> String {
    // The first line only names the kind of error.
    let causes = error.source().into_iter().flat_map(anyhow::Chain::new);
    let causes: Vec<_> = causes.map(|cause| cause.to_string()).collect();
    causes.join(": ")
}

/// How much farther off a test lets the driver in software be that Windows brings,
/// of 255. It reads between two pixels of an image in steps. Every other device has
/// to be exact.
#[cfg(test)]
pub(crate) fn coarse(device: &wgpu::Device) -> u8 {
    let about = device.adapter_info();
    let is_software = about.device_type == wgpu::DeviceType::Cpu;
    u8::from(is_software && about.backend == wgpu::Backend::Dx12)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use nothing_paint_wgpu::{Painter, Quality};
    #[cfg(target_os = "macos")]
    use nothing_picture::{Color, Content, Effect, Items, Look, Picture, Place, Shader, Shared};
    #[cfg(target_os = "macos")]
    use std::slice;

    /// Record a pass that only clears a texture.
    fn pass(encoder: &mut wgpu::CommandEncoder, name: &str, on: &wgpu::Texture) {
        let view = on.create_view(&Default::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(name),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        });
    }

    fn texture(device: &wgpu::Device, width: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test"),
            size: wgpu::Extent3d {
                width,
                ..Default::default()
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn whoever_only_lost_work_is_not_to_blame() {
        let pass = |name: &str, took, error: Option<&str>| Ended {
            name: name.into(),
            took: Duration::from_millis(took),
            error: error.map(str::to_owned),
        };
        // In Metal's own words.
        let hang = "Caused GPU Hang Error (00000003:kIOGPUCommandBufferCallbackErrorHang)";
        let victim = "Discarded (victim of GPU error/recovery) \
                      (00000005:kIOGPUCommandBufferCallbackErrorInnocentVictim)";
        let fine = pass("fine", 30, None);
        assert_eq!(Loss::among(slice::from_ref(&fine)), None);
        let slow = pass("slow", 400, Some(hang));
        let [before, after] = [500, 0].map(|took| pass("other", took, Some(victim)));
        let loss = Loss {
            reason: format!("the graphics card gave up on \"slow\" (400 ms) and 2 more: {hang}"),
            passes: Some(vec!["slow".into()]),
        };
        assert_eq!(Loss::among(&[fine, before, slow, after]), Some(loss));
        // If all of them did, nobody knows.
        let loss = Loss {
            reason: format!("the graphics card gave up on \"other\" (7 ms): {victim}"),
            passes: None,
        };
        let other = pass("other", 7, Some(victim));
        assert_eq!(Loss::among(&[other]), Some(loss));
        // Of passes that failed alike, the first one kept the card busy and the
        // others waited.
        let timeout = "Caused GPU Timeout Error (00000002:kIOGPUCommandBufferCallbackErrorTimeout)";
        let alike = ["first", "second", "third"].map(|name| pass(name, 0, Some(timeout)));
        let loss = Loss {
            reason: format!("the graphics card gave up on \"first\" (0 ms) and 2 more: {timeout}"),
            passes: Some(["first", "second", "third"].map(String::from).into()),
        };
        assert_eq!(Loss::among(&alike), Some(loss));
    }

    /// On the way through wgpu and Metal, the name of a pass stays as it is.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_name_of_a_pass_leads_to_the_shader_in_it() -> Result<()> {
        let (card, device, queue) = Card::open(wgpu::Backends::METAL)?;
        let shader = Shared::new(Shader {
            file: "looks/mine.wgsl".into(),
            text: "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }".into(),
        });
        let look = Look::new(shader.clone(), Vec::new(), 0.);
        let picture = Picture {
            size: [16, 8],
            scale: [1.; 2],
            scene: nothing_picture::Scene {
                extent: [16., 8.],
                background: Some(Color {
                    red: 1.,
                    green: 0.5,
                    blue: 0.,
                    alpha: 1.,
                }),
                effects: vec![Effect::Look(look)],
                content: Content::Flat {
                    view: Place::HERE,
                    items: Items::default(),
                },
            },
        };
        let mut painter = Painter::new(&device, &queue);
        painter.paint(&picture, Quality::Draft, "a picture")?;
        let passes: Vec<_> = card.queue.ended().into_iter().map(|it| it.name).collect();
        let runs_it = |pass: &&String| !painter.suspects(Some(slice::from_ref(pass))).is_empty();
        let (with, without): (Vec<_>, Vec<_>) = passes.iter().partition(runs_it);
        assert!(!with.is_empty() && !without.is_empty(), "{passes:?}");
        for pass in with {
            assert_eq!(pass, "a picture: looks/mine.wgsl");
        }
        // Without a name it can be each one that ran since somebody asked.
        assert_eq!(painter.suspects(None), [shader]);
        device.poll(wgpu::PollType::wait_indefinitely())?;
        painter.finished()?;
        assert_eq!(painter.suspects(None), []);
        Ok(())
    }

    #[test]
    fn a_refusal_is_told_once_with_its_first_reason() -> Result<()> {
        let (card, device, _) = Card::open(wgpu::Backends::all())?;
        assert!(card.trouble().is_none());
        for width in [70_000, 80_000] {
            let _ = texture(&device, width);
        }
        let error = card.finished().err().context("nobody heard of it")?;
        assert!(error.is::<GpuArtworkFault>());
        assert_eq!(
            error.to_string(),
            format!(
                "the graphics card refused: In Device::create_texture, label = 'test': \
             Dimension X value 70000 exceeds the limit of {}",
                device.limits().max_texture_dimension_2d
            )
        );
        card.forgive();
        card.finished()?;
        assert!(!card.is_lost());
        Ok(())
    }

    #[test]
    fn work_that_never_started_was_refused_or_the_card_is_lost() -> Result<()> {
        let (card, device, queue) = Card::open(wgpu::Backends::all())?;
        let hand_in = |width| {
            let mut encoder = device.create_command_encoder(&Default::default());
            pass(&mut encoder, "test", &texture(&device, width));
            queue.submit([encoder.finish()])
        };
        card.started(hand_in(1))?;
        let refused = card.started(hand_in(70_000)).err().context("it started")?;
        assert!(refused.is::<GpuArtworkFault>(), "{refused}");
        card.forgive();
        card.started(hand_in(1))?;
        device.destroy();
        let lost = card.started(hand_in(1)).err().context("it started")?;
        assert!(lost.is::<DeviceLost>() && card.is_lost(), "{lost}");
        Ok(())
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn every_pass_tells_which_picture_it_is_for() -> Result<()> {
        let (card, device, queue) = Card::open(wgpu::Backends::all())?;
        let picture = nothing_picture::Picture::of([8, 8], Default::default());
        let quality = nothing_paint_wgpu::Quality::Finished;
        nothing_paint_wgpu::Painter::new(&device, &queue).paint(&picture, quality, "disc")?;
        device.poll(wgpu::PollType::wait_indefinitely())?;
        let ended = card.queue.ended().into_iter().map(|pass| pass.name);
        let passes: Vec<_> = ended.filter(|name| !name.contains("internal")).collect();
        assert!(
            passes.iter().all(|name| name.starts_with("disc: ")),
            "{passes:?}"
        );
        // The last one as well, although wgpu gives a name to what comes last.
        assert!(passes.contains(&"disc: settle".into()), "{passes:?}");
        Ok(())
    }

    /// The other tests use failures that no other program notices. This one is
    /// the real thing: a pass that takes far too long, on a few pixels. All open
    /// programs lose what they have on the card. So save everything before you
    /// run it, from `runtime/`:
    ///
    /// ```sh
    /// cargo test --locked -p nothing-engine --lib -- a_pass_that_takes_too_long_is_noticed --ignored
    /// ```
    #[test]
    #[ignore = "it restarts the graphics card for every open program, so run it by hand and only once"]
    fn a_pass_that_takes_too_long_is_noticed() -> Result<()> {
        let (card, device, queue) = Card::open(wgpu::Backends::all())?;
        let program = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("slow"),
            source: wgpu::ShaderSource::Wgsl(
                "@vertex fn corner(@builtin(vertex_index) at: u32) -> @builtin(position) vec4f {
                    return vec4f(f32(at & 1u) * 4.0 - 1.0, f32(at >> 1u) * 4.0 - 1.0, 0.0, 1.0);
                }
                @fragment fn color(@builtin(position) at: vec4f) -> @location(0) vec4f {
                    var x = at.x * 0.001 + at.y * 0.002;
                    for (var i = 0u; i < 50000000u; i++) {
                        x = fract(sin(x * 12.9898 + f32(i & 255u)) * 43758.5453);
                    }
                    return vec4f(x);
                }"
                .into(),
            ),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("slow"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &program,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &program,
                entry_point: Some("color"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let view = texture(&device, 64).create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("slow"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
        drop(pass);
        let work = card.started(queue.submit([encoder.finish()]))?;
        device.poll(wgpu::PollType::Wait {
            submission_index: Some(work),
            timeout: Some(card.patience),
        })?;
        let error = card.finished().err().context("nobody noticed")?;
        assert!(error.is::<DeviceLost>() && card.is_lost(), "{error}");
        #[cfg(target_os = "macos")]
        assert!(
            error
                .to_string()
                .starts_with("the graphics card gave up on \"slow\""),
            "{error}"
        );
        Ok(())
    }

    /// Metal hands out only so much work that is neither done nor gone.
    #[test]
    fn frames_that_are_broken_off_leave_nothing_behind() -> Result<()> {
        let (card, device, queue) = Card::open(wgpu::Backends::all())?;
        let texture = texture(&device, 1);
        for _ in 0..5000 {
            let mut encoder = device.create_command_encoder(&Default::default());
            pass(&mut encoder, "never handed in", &texture);
            encoder.finish();
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        pass(&mut encoder, "handed in", &texture);
        queue.submit([encoder.finish()]);
        device.poll(wgpu::PollType::wait_indefinitely())?;
        card.finished()?;
        Ok(())
    }

    /// Nobody waits for work that somebody still writes down, and nobody
    /// forgets it either.
    #[cfg(target_os = "macos")]
    #[test]
    fn what_is_still_written_down_counts_later() -> Result<()> {
        let (card, device, queue) = Card::open(wgpu::Backends::all())?;
        let texture = texture(&device, 1);
        let mut encoder = device.create_command_encoder(&Default::default());
        pass(&mut encoder, "early", &texture);
        assert!(card.queue.ended().is_empty());
        pass(&mut encoder, "late", &texture);
        encoder.insert_debug_marker("the end");
        queue.submit([encoder.finish()]);
        device.poll(wgpu::PollType::wait_indefinitely())?;
        let ended = card.queue.ended();
        for name in ["early", "late"] {
            assert!(ended.iter().any(|pass| pass.name == name), "{ended:?}");
        }
        assert!(ended.iter().all(|pass| pass.error.is_none()), "{ended:?}");
        assert!(card.queue.ended().is_empty());
        Ok(())
    }
}
