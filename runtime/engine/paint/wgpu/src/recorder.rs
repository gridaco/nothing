//! Records passes, and hands them to the device.

/// So many passes are handed in at once. Each is two pieces of work for Metal,
/// which has room for about 4,000 of them until they are handed in.
const TOGETHER: usize = 500;

/// The passes of a picture, one after another.
pub(crate) struct Recorder<'p> {
    device: &'p wgpu::Device,
    queue: &'p wgpu::Queue,
    /// What is painted. The name of each pass starts with it.
    name: &'p str,
    encoder: Option<wgpu::CommandEncoder>,
    passes: usize,
}

impl<'p> Recorder<'p> {
    pub(crate) fn new(device: &'p wgpu::Device, queue: &'p wgpu::Queue, name: &'p str) -> Self {
        Self {
            device,
            queue,
            name,
            encoder: None,
            passes: 0,
        }
    }

    /// Begin a pass on a texture. If it is `fresh`, nothing stays of what was
    /// on it.
    pub(crate) fn pass(
        &mut self,
        label: &str,
        view: &wgpu::TextureView,
        fresh: bool,
        depth: Option<wgpu::RenderPassDepthStencilAttachment<'_>>,
    ) -> wgpu::RenderPass<'_> {
        if self.passes == TOGETHER {
            self.hand_in();
        }
        self.passes += 1;
        let name = self.name;
        let encoder = self.encoder.get_or_insert_with(|| {
            let descriptor = wgpu::CommandEncoderDescriptor { label: Some(name) };
            self.device.create_command_encoder(&descriptor)
        });
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(&format!("{name}: {label}")),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if fresh {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: depth,
            ..Default::default()
        })
    }

    /// Give the device everything that was recorded.
    pub(crate) fn hand_in(&mut self) {
        self.passes = 0;
        if let Some(mut encoder) = self.encoder.take() {
            // On Metal, wgpu gives the last piece of work a name of its own.
            // This one is empty, so that every pass keeps its name.
            encoder.insert_debug_marker("handed in");
            self.queue.submit([encoder.finish()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// If a device gets too much at once, it stops working.
    #[test]
    fn thousands_of_passes_reach_the_device() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let (lost, stops) = std::sync::mpsc::channel();
        device.set_device_lost_callback(move |_, reason| lost.send(reason).unwrap());
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: Default::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let mut recorder = Recorder::new(&device, &queue, "many passes");
        for _ in 0..5000 {
            recorder.pass("one of them", &view, true, None);
        }
        recorder.hand_in();
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        assert_eq!(stops.try_recv().ok(), None);
    }
}
