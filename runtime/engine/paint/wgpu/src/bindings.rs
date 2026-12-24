//! What shaders are given: the numbers that a whole run shares, and the textures
//! that they read.

/// How the device hands each of them to a shader.
#[derive(Clone)]
pub(crate) struct Bindings {
    /// What a whole run shares.
    pub(crate) turn: wgpu::BindGroupLayout,
    /// An image that is read between its pixels.
    pub(crate) pixels: wgpu::BindGroupLayout,
    /// An image that is read pixel by pixel.
    pub(crate) tone: wgpu::BindGroupLayout,
    /// A sheet that is read sample by sample.
    pub(crate) sheet: wgpu::BindGroupLayout,
}

impl Bindings {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = |label, entries: &[(wgpu::ShaderStages, wgpu::BindingType)]| {
            let entries: Vec<_> = (0..)
                .zip(entries)
                .map(|(binding, &(visibility, ty))| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility,
                    ty,
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let buffer = |ty, has_dynamic_offset| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset,
            min_binding_size: None,
        };
        let texture = |filterable, multisampled| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        };
        let read_only = wgpu::BufferBindingType::Storage { read_only: true };
        let fragment = wgpu::ShaderStages::FRAGMENT;
        Self {
            turn: layout(
                "a turn",
                &[
                    (
                        wgpu::ShaderStages::VERTEX_FRAGMENT,
                        buffer(wgpu::BufferBindingType::Uniform, true),
                    ),
                    (fragment, buffer(read_only, false)),
                    (fragment, buffer(read_only, false)),
                ],
            ),
            pixels: layout(
                "pixels",
                &[
                    (fragment, texture(true, false)),
                    (
                        fragment,
                        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    ),
                ],
            ),
            tone: layout("a tone", &[(fragment, texture(true, false))]),
            sheet: layout("a sheet", &[(fragment, texture(false, true))]),
        }
    }
}
