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

/// The name of a pass.
fn name(of_picture: &str, label: &str) -> String {
    format!("{of_picture}: {label}")
}

/// Whether a pass with this name got this label.
pub(crate) fn is_labeled(pass: &str, label: &str) -> bool {
    let of_picture = pass.strip_suffix(label);
    of_picture.is_some_and(|it| it.ends_with(&name("", "")))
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
        let name = name(self.name, label);
        #[cfg(test)]
        let stamps = crate::testing::cost::pass();
        self.encoder()
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(&name),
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
                #[cfg(test)]
                timestamp_writes: stamps.as_ref().map(|(set, at)| {
                    wgpu::RenderPassTimestampWrites {
                        query_set: set,
                        beginning_of_pass_write_index: Some(*at),
                        end_of_pass_write_index: Some(*at + 1),
                    }
                }),
                ..Default::default()
            })
    }

    /// Copy a buffer once the device is through with everything so far, and say
    /// when the copy can be read.
    pub(crate) fn read(
        &mut self,
        from: &wgpu::Buffer,
        copy: &wgpu::Buffer,
        is_there: impl FnOnce() + Send + 'static,
    ) {
        let encoder = self.encoder();
        encoder.copy_buffer_to_buffer(from, 0, copy, 0, copy.size());
        encoder.map_buffer_on_submit(copy, wgpu::MapMode::Read, .., |mapped| {
            // If it isn't, the device is lost, and says so itself.
            if mapped.is_ok() {
                is_there();
            }
        });
    }

    /// Copy so many bytes to a buffer of the device before the next pass, and say
    /// when the first one can be written again.
    pub(crate) fn write(
        &mut self,
        from: &wgpu::Buffer,
        to: &wgpu::Buffer,
        bytes: u64,
        is_free: impl FnOnce() + Send + 'static,
    ) {
        let encoder = self.encoder();
        encoder.copy_buffer_to_buffer(from, 0, to, 0, bytes);
        encoder.map_buffer_on_submit(from, wgpu::MapMode::Write, .., |mapped| {
            if mapped.is_ok() {
                is_free();
            }
        });
    }

    pub(crate) fn copy(&mut self, from: &wgpu::Texture, top: u32, to: &wgpu::Texture) {
        let mut source = from.as_image_copy();
        source.origin.y = top;
        self.encoder()
            .copy_texture_to_texture(source, to.as_image_copy(), to.size());
    }

    fn encoder(&mut self) -> &mut wgpu::CommandEncoder {
        self.encoder.get_or_insert_with(|| {
            // What isn't in a pass gets this one: whatever is copied.
            let descriptor = wgpu::CommandEncoderDescriptor {
                label: Some(&name(self.name, "copy")),
            };
            self.device.create_command_encoder(&descriptor)
        })
    }

    /// Give the device everything that was recorded.
    pub(crate) fn hand_in(&mut self) {
        self.passes = 0;
        if let Some(mut encoder) = self.encoder.take() {
            // On Metal, wgpu gives the last piece of work a name of its own.
            // This one is empty, so that every pass keeps its name.
            encoder.insert_debug_marker("handed in");
            #[cfg(test)]
            let _submit = crate::testing::cost::Part::Submit.start();
            self.queue.submit([encoder.finish()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::device_with;

    /// The labels of two passes can end the same way. If one were taken for the
    /// other, a shader would be left alone for what another one did.
    #[test]
    fn a_pass_has_one_label() {
        let pass = name("Film: a scene", "looks/ink.wgsl");
        assert!(is_labeled(&pass, "looks/ink.wgsl"));
        for other in [
            "ink.wgsl",
            "more/looks/ink.wgsl",
            "looks/ink",
            "a scene",
            "",
        ] {
            assert!(!is_labeled(&pass, other), "{other:?}");
        }
    }

    /// If a device gets too much at once, it stops working.
    #[test]
    fn thousands_of_passes_reach_the_device() {
        let (device, queue) = device_with(Default::default());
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
            texture_binding_view_dimension: None,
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
