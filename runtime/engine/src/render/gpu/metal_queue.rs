//! A Metal queue that remembers what it was given, and how that ended.
//!
//! Metal says nothing when it gives up on a pass. It ends the pass with an
//! error and goes on with the next one, and wgpu counts both as done. So the
//! device gets this queue. It hands every call on to the real one, and keeps
//! each command buffer that comes from there until somebody asks how it ended.
use anyhow::{Context, Result, ensure};
use objc2::{
    AnyThread, DefinedClass, Message, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString, NSUInteger};
use objc2_metal::{
    MTLCommandBuffer, MTLCommandBufferDescriptor, MTLCommandBufferStatus as Status,
    MTLCommandQueue, MTLDevice, MTLResidencySet,
};
use std::{
    mem,
    ptr::NonNull,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use wgpu::hal::{Adapter as _, api::Metal, metal};

/// So many command buffers are kept before the queue looks through them by
/// itself. Metal stops at 4096 that are neither finished nor gone.
const MANY: usize = 1024;

type Buffer = Retained<ProtocolObject<dyn MTLCommandBuffer>>;

/// What the queue stands in front of, and what it remembers.
pub(super) struct Kept {
    real: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    made: Mutex<Made>,
}

struct Made {
    buffers: Vec<Buffer>,
    /// How many of them are too many.
    many: usize,
    /// The longest one of those that went well and aren't kept any more.
    longest: Option<Ended>,
    /// When the last one ended.
    last: f64,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "NothingMetalQueue"]
    #[ivars = Kept]
    pub(super) struct MetalQueue;

    unsafe impl NSObjectProtocol for MetalQueue {}

    #[allow(non_snake_case)]
    unsafe impl MTLCommandQueue for MetalQueue {
        #[unsafe(method_id(label))]
        fn label(&self) -> Option<Retained<NSString>> {
            self.real().label()
        }

        #[unsafe(method(setLabel:))]
        fn setLabel(&self, label: Option<&NSString>) {
            self.real().setLabel(label);
        }

        #[unsafe(method_id(device))]
        fn device(&self) -> Retained<ProtocolObject<dyn MTLDevice>> {
            self.real().device()
        }

        #[unsafe(method_id(commandBuffer))]
        fn commandBuffer(&self) -> Option<Buffer> {
            self.remember(self.real().commandBuffer())
        }

        #[unsafe(method_id(commandBufferWithDescriptor:))]
        fn commandBufferWithDescriptor(
            &self,
            descriptor: &MTLCommandBufferDescriptor,
        ) -> Option<Buffer> {
            self.remember(self.real().commandBufferWithDescriptor(descriptor))
        }

        #[unsafe(method_id(commandBufferWithUnretainedReferences))]
        fn commandBufferWithUnretainedReferences(&self) -> Option<Buffer> {
            self.remember(self.real().commandBufferWithUnretainedReferences())
        }

        #[unsafe(method(insertDebugCaptureBoundary))]
        fn insertDebugCaptureBoundary(&self) {
            #[allow(deprecated)]
            self.real().insertDebugCaptureBoundary();
        }

        #[unsafe(method(addResidencySet:))]
        fn addResidencySet(&self, set: &ProtocolObject<dyn MTLResidencySet>) {
            self.real().addResidencySet(set);
        }

        #[unsafe(method(addResidencySets:count:))]
        unsafe fn addResidencySets_count(
            &self,
            sets: NonNull<NonNull<ProtocolObject<dyn MTLResidencySet>>>,
            count: NSUInteger,
        ) {
            // SAFETY: the caller vouches for the same as the real queue asks.
            unsafe { self.real().addResidencySets_count(sets, count) };
        }

        #[unsafe(method(removeResidencySet:))]
        fn removeResidencySet(&self, set: &ProtocolObject<dyn MTLResidencySet>) {
            self.real().removeResidencySet(set);
        }

        #[unsafe(method(removeResidencySets:count:))]
        unsafe fn removeResidencySets_count(
            &self,
            sets: NonNull<NonNull<ProtocolObject<dyn MTLResidencySet>>>,
            count: NSUInteger,
        ) {
            // SAFETY: the caller vouches for the same as the real queue asks.
            unsafe { self.real().removeResidencySets_count(sets, count) };
        }
    }
);

// SAFETY: Metal's queues can be used from every thread. The command buffers
// that are kept behind the lock are only asked how they ended, and that is
// allowed on every thread as well.
unsafe impl Send for MetalQueue {}
// SAFETY: as above.
unsafe impl Sync for MetalQueue {}

/// How a command buffer ended. wgpu makes one for each pass.
#[derive(Debug)]
pub(super) struct Ended {
    /// The name of the pass.
    pub(super) name: String,
    /// How long the graphics card worked on it, and on none before it.
    pub(super) took: Duration,
    /// What Metal says if it gave up.
    pub(super) error: Option<String>,
}

impl Ended {
    /// Whether it was given up, and only because of something else: a pass
    /// before it, or another program.
    pub(super) fn is_victim(&self) -> bool {
        // Metal has no number for that. Its words end with one of these names.
        let words = self.error.as_deref().unwrap_or_default();
        let names = ["InnocentVictim", "SubmissionsIgnored"];
        names.iter().any(|name| words.contains(name))
    }
}

impl MetalQueue {
    /// Open a device that hands its work to a queue of ours.
    pub(super) fn open(
        adapter: &wgpu::Adapter,
        wanted: &wgpu::DeviceDescriptor<'_>,
    ) -> Result<(wgpu::Device, wgpu::Queue, Retained<Self>)> {
        // wgpu doesn't look at this when it gets a device that is open.
        let missing = wanted.required_features - adapter.features();
        ensure!(missing.is_empty(), "it lacks {missing}");
        let mut short = None;
        (wanted.required_limits).check_limits_with_fail_fn(
            &adapter.limits(),
            true,
            |limit, needed, allowed| short = Some((limit, needed, allowed)),
        );
        if let Some((limit, needed, allowed)) = short {
            anyhow::bail!("{limit} has to be {needed}, and it is {allowed}");
        }
        // SAFETY: the device is opened with what was checked above. It comes
        // from this adapter, and is handed on to it with the same wishes. The
        // queue that takes the place of the first one belongs to that device.
        unsafe {
            let real = adapter.as_hal::<Metal>().context("it isn't Metal's")?;
            let mut open = real.open(
                wanted.required_features,
                &wanted.required_limits,
                &wanted.memory_hints,
            )?;
            let queue = Self::before(open.queue.as_raw().retain());
            open.queue = metal::Queue::queue_from_raw(
                ProtocolObject::from_retained(queue.clone()),
                wgpu::hal::Queue::get_timestamp_period(&open.queue),
            );
            let (device, handle) = adapter.create_device_from_hal(open, wanted)?;
            Ok((device, handle, queue))
        }
    }

    fn before(real: Retained<ProtocolObject<dyn MTLCommandQueue>>) -> Retained<Self> {
        let made = Mutex::new(Made {
            buffers: Vec::new(),
            many: MANY,
            longest: None,
            last: 0.,
        });
        let this = Self::alloc().set_ivars(Kept { real, made });
        // SAFETY: `init` of `NSObject` asks for nothing.
        unsafe { msg_send![super(this), init] }
    }

    fn real(&self) -> &ProtocolObject<dyn MTLCommandQueue> {
        &self.ivars().real
    }

    fn made(&self) -> MutexGuard<'_, Made> {
        let made = self.ivars().made.lock();
        made.unwrap_or_else(PoisonError::into_inner)
    }

    fn remember(&self, buffer: Option<Buffer>) -> Option<Buffer> {
        let mut made = self.made();
        if made.buffers.len() >= made.many {
            // What nobody can hand in any more is of no interest, and only the
            // longest one of those that went well. What failed waits until
            // somebody asks.
            let kept = mem::take(&mut made.buffers).into_iter();
            let (done, kept): (Vec<_>, Vec<_>) = kept.partition(is_done);
            let done = autoreleasepool(|_| done.iter().map(end).collect());
            let longest = made.alone(done).into_iter();
            made.longest = longest
                .chain(made.longest.take())
                .max_by_key(|one| one.took);
            made.buffers = kept;
            made.buffers.retain(|buffer| stage(buffer) != Stage::Gone);
            made.many = MANY.max(made.buffers.len() * 2);
        }
        made.buffers.extend(buffer.clone());
        buffer
    }

    /// How everything ended that was handed in and that nobody asked for yet.
    /// Waits for what still runs. Of very many that went well, some are missing,
    /// but never the longest one.
    pub(super) fn ended(&self) -> Vec<Ended> {
        let buffers = mem::take(&mut self.made().buffers);
        let mut ended = Vec::with_capacity(buffers.len());
        let mut writing = Vec::new();
        autoreleasepool(|_| {
            for buffer in buffers {
                match stage(&buffer) {
                    Stage::Writing => writing.push(buffer),
                    Stage::Gone => {}
                    Stage::HandedIn => ended.push(end(&buffer)),
                }
            }
        });
        let mut made = self.made();
        made.buffers.append(&mut writing);
        let mut ended = made.alone(ended);
        ended.extend(made.longest.take());
        ended
    }
}

impl Made {
    /// Tell how long the card worked on each of some passes. One can start while
    /// others still run, and wait for them. So what counts is the time since the
    /// last one before it has ended.
    fn alone(&mut self, mut passes: Vec<(Ended, [f64; 2])>) -> Vec<Ended> {
        passes.sort_by(|(_, a), (_, b)| a[1].total_cmp(&b[1]));
        let passes = passes.into_iter().map(|(pass, [start, end])| {
            let took = end - start.max(self.last);
            self.last = self.last.max(end);
            Ended {
                took: Duration::try_from_secs_f64(took).unwrap_or_default(),
                ..pass
            }
        });
        passes.collect()
    }
}

#[derive(PartialEq)]
enum Stage {
    /// Somebody still fills it, and will hand it in later or never.
    Writing,
    /// Nobody can hand it in any more. Metal counts it until it is let go.
    Gone,
    HandedIn,
}

fn stage(buffer: &Buffer) -> Stage {
    match buffer.status() {
        // The list holds it as well.
        Status::NotEnqueued | Status::Enqueued if buffer.retainCount() > 1 => Stage::Writing,
        Status::NotEnqueued | Status::Enqueued => Stage::Gone,
        _ => Stage::HandedIn,
    }
}

fn is_done(buffer: &Buffer) -> bool {
    buffer.status() == Status::Completed
}

/// How a command buffer ended, and when the card started and stopped working on
/// it. See [`Made::alone`] for how long that took.
fn end(buffer: &Buffer) -> (Ended, [f64; 2]) {
    buffer.waitUntilCompleted();
    let error = (!is_done(buffer)).then(|| {
        let error = buffer.error();
        error.map_or_else(
            || "no reason".into(),
            |error| error.localizedDescription().to_string(),
        )
    });
    let ended = Ended {
        name: buffer
            .label()
            .map_or_else(String::new, |label| label.to_string()),
        took: Duration::ZERO,
        error,
    };
    (ended, [buffer.GPUStartTime(), buffer.GPUEndTime()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_that_waits_for_others_takes_no_longer() {
        let mut made = Made {
            buffers: Vec::new(),
            many: MANY,
            longest: None,
            last: 0.,
        };
        // The second one ends after the third one, and waits for it.
        let times = [[1., 3.], [1.5, 8.], [1., 4.], [9., 9.5]];
        let passes = times.into_iter().enumerate().map(|(number, times)| {
            let pass = Ended {
                name: number.to_string(),
                took: Duration::ZERO,
                error: None,
            };
            (pass, times)
        });
        let ended = made.alone(passes.collect()).into_iter();
        let took: Vec<_> = ended.map(|it| (it.name, it.took.as_secs_f64())).collect();
        let expected = [("0", 2.), ("2", 1.), ("1", 4.), ("3", 0.5)];
        assert_eq!(took, expected.map(|(name, took)| (name.to_owned(), took)));
    }
}
