//! The graphics card: how it is opened, and what it says went wrong.
//!
//! A picture may leave the card only if all work for it has finished. On a Mac
//! we ask Metal about every single pass, because wgpu doesn't. On Windows and
//! Linux the system takes the whole card away when it gives up, and wgpu says
//! so. We couldn't try whether that always comes.
#[cfg(target_os = "macos")]
use super::metal_queue::MetalQueue;
use super::turns::{self, Turns};
use crate::render_policy::{DeviceLost, GpuArtworkFault};
use anyhow::{Context, Result, anyhow};
use std::{
    error::Error as _,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};

/// Engines that work in software do it one after the other.
static TURNS: Turns = Turns::new();

pub(crate) struct Card {
    name: String,
    /// Whether processors do the work of a card.
    is_software: bool,
    /// How long a frame may take before we stop waiting for it.
    pub(super) patience: Duration,
    trouble: Arc<Trouble>,
    #[cfg(target_os = "macos")]
    queue: objc2::rc::Retained<MetalQueue>,
}

#[derive(Default)]
struct Trouble {
    /// Why the card stopped working.
    loss: OnceLock<String>,
    /// The first thing that it refused to do since somebody asked. What it
    /// refuses after that is most often a consequence.
    refusal: Mutex<Option<String>>,
}

impl Trouble {
    fn refusal(&self) -> MutexGuard<'_, Option<String>> {
        self.refusal.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// While an engine has this, no other one works in software.
pub(crate) struct Turn {
    device: wgpu::Device,
    patience: Duration,
    _turn: turns::Turn<'static>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        // A frame that was broken off may have left work behind.
        let _ = self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(self.patience),
        });
    }
}

impl Card {
    /// Open the card that the system prefers, with one of these backends. In
    /// software that is a turn, which goes on until the caller lets go of it.
    pub(crate) fn open(
        backends: wgpu::Backends,
    ) -> Result<(Option<Turn>, Self, wgpu::Device, wgpu::Queue)> {
        // Looking for a card disturbs others already. So everybody waits here,
        // and whoever finds a real card never waits again.
        let turn = TURNS.wait();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .context("request an offscreen GPU adapter")?;
        let info = adapter.get_info();
        let name = format!("{} ({:?})", info.name, info.backend);
        let is_software = info.device_type == wgpu::DeviceType::Cpu;
        let turn = is_software.then_some(turn);
        // A card that takes this long for a frame hangs. One in software can be
        // that slow.
        let patience = Duration::from_secs(if is_software { 600 } else { 30 });
        let wanted = wgpu::DeviceDescriptor {
            label: Some("Nothing compositor"),
            ..Default::default()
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
            let _ = (lost.loss).set(format!("the graphics card was lost: {reason}"));
        });
        let refused = Arc::clone(&trouble);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let refusal = || format!("the graphics card refused: {}", reason(&error));
            refused.refusal().get_or_insert_with(refusal);
        }));
        let card = Self {
            name,
            is_software,
            patience,
            trouble,
            #[cfg(target_os = "macos")]
            queue,
        };
        let turn = turn.map(|turn| card.work(turn, &device));
        Ok((turn, card, device, handle))
    }

    /// Work with the card. In software an engine waits for its turn, which goes
    /// on until everything is finished that it gave the device to do.
    pub(super) fn turn(&self, device: &wgpu::Device) -> Option<Turn> {
        self.is_software.then(|| self.work(TURNS.wait(), device))
    }

    fn work(&self, turn: turns::Turn<'static>, device: &wgpu::Device) -> Turn {
        Turn {
            device: device.clone(),
            patience: self.patience,
            _turn: turn,
        }
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// The card stopped working, for this reason. The first reason counts.
    pub(super) fn lose(&self, reason: String) {
        let _ = self.trouble.loss.set(reason);
    }

    pub(super) fn is_lost(&self) -> bool {
        self.trouble.loss.get().is_some()
    }

    /// What went wrong, if anything did. What the card refused stays until
    /// somebody forgives it. A card that stopped working never works again.
    pub(super) fn trouble(&self) -> Option<anyhow::Error> {
        if let Some(reason) = self.trouble.loss.get() {
            return Some(DeviceLost(reason.clone()).into());
        }
        let refusal = self.trouble.refusal().clone()?;
        Some(GpuArtworkFault(anyhow!(refusal)).into())
    }

    /// Forget what the card refused to do.
    pub(super) fn forgive(&self) {
        *self.trouble.refusal() = None;
    }

    /// Let the next work wait for a signal that nobody sends. Metal gives up
    /// on it after five seconds, and nothing else on the computer notices.
    #[cfg(all(test, target_os = "macos"))]
    pub(super) fn stall(&self, queue: &wgpu::Queue) {
        use objc2_metal::{MTLCommandQueue, MTLDevice};
        let signal = self.queue.device().newSharedEvent().unwrap();
        // Metal doesn't wait for a signal that is gone.
        std::mem::forget(signal.clone());
        // SAFETY: the queue only gets something to wait for.
        unsafe {
            let queue = queue.as_hal::<wgpu::hal::api::Metal>().unwrap();
            queue.add_wait_event(signal, 1);
        }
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
                DeviceLost(reason.into()).into()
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
            let failed = || ended.iter().filter(|pass| pass.error.is_some());
            if let Some(pass) = failed().max_by_key(|pass| pass.took) {
                let others = match failed().count() {
                    1 => String::new(),
                    count => format!(" and {} more", count - 1),
                };
                self.lose(format!(
                    "the graphics card gave up on \"{}\" ({} ms){others}: {}",
                    pass.name,
                    pass.took.as_millis(),
                    pass.error.as_deref().unwrap_or_default(),
                ));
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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_refusal_is_told_once_with_its_first_reason() -> Result<()> {
        let (_turn, card, device, _) = Card::open(wgpu::Backends::all())?;
        assert!(card.trouble().is_none());
        for width in [70_000, 80_000] {
            let _ = texture(&device, width);
        }
        let error = card.finished().err().context("nobody heard of it")?;
        assert!(error.is::<GpuArtworkFault>());
        assert_eq!(
            error.to_string(),
            "the graphics card refused: In Device::create_texture, label = 'test': \
             Dimension X value 70000 exceeds the limit of 8192"
        );
        card.forgive();
        card.finished()?;
        assert!(!card.is_lost());
        Ok(())
    }

    #[test]
    fn work_that_never_started_was_refused_or_the_card_is_lost() -> Result<()> {
        let (_turn, card, device, queue) = Card::open(wgpu::Backends::all())?;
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
        let (_turn, card, device, queue) = Card::open(wgpu::Backends::all())?;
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

    /// Metal hands out only so much work that is neither done nor gone.
    #[test]
    fn frames_that_are_broken_off_leave_nothing_behind() -> Result<()> {
        let (_turn, card, device, queue) = Card::open(wgpu::Backends::all())?;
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
        let (_turn, card, device, queue) = Card::open(wgpu::Backends::all())?;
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
