//! The device that all tests share, and others for a single one.
//!
//! Many painters can work on one device. But a driver in software can break if
//! two of its devices work at the same time, or if one opens while another one
//! works. Mesa's then writes over its own memory, and that ends all tests. So
//! there a test works on a device of its own only while no other test works.
use std::sync::{OnceLock, PoisonError, RwLock};

type Opened = (wgpu::Device, wgpu::Queue);

/// All devices come from here. Those of two instances can't be told apart: the
/// first of each has the same number.
static INSTANCE: OnceLock<wgpu::Instance> = OnceLock::new();

static SHARED: OnceLock<Opened> = OnceLock::new();

/// Those who work on the shared device read, and whoever works alone writes.
static WORK: RwLock<()> = RwLock::new(());

pub(crate) fn device() -> &'static Opened {
    SHARED.get_or_init(|| device_with(Default::default()))
}

/// Another device, which refuses what goes past these limits.
pub(crate) fn device_with(limits: wgpu::Limits) -> Opened {
    alone(|| {
        let instance = INSTANCE.get_or_init(|| {
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let wanted = wgpu::DeviceDescriptor {
            required_limits: limits,
            ..Default::default()
        };
        pollster::block_on(adapter.request_device(&wanted)).unwrap()
    })
}

/// Give a device something to do.
pub(crate) fn work<T>(device: &wgpu::Device, work: impl FnOnce() -> T) -> T {
    if device.adapter_info().device_type != wgpu::DeviceType::Cpu {
        return work();
    }
    if SHARED.get().is_some_and(|(shared, _)| shared == device) {
        let _others_may_too = WORK.read().unwrap_or_else(PoisonError::into_inner);
        return work();
    }
    alone(|| {
        let done = work();
        finish(device);
        done
    })
}

fn alone<T>(work: impl FnOnce() -> T) -> T {
    let _nobody_else = WORK.write().unwrap_or_else(PoisonError::into_inner);
    if let Some((shared, _)) = SHARED.get() {
        finish(shared);
    }
    work()
}

fn finish(device: &wgpu::Device) {
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
}

/// Or its tests would work beside all others.
#[test]
fn a_device_of_its_own_is_not_the_shared_one() {
    let (shared, _) = device();
    let (other, _) = device_with(Default::default());
    assert!(*shared == shared.clone() && *shared != other);
}
