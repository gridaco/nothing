//! Makes the modules of this crate's shaders.

/// A mistake in one of them is ours, and ends the program. wgpu alone would
/// only say that there is one. So until the program is released, this looks for
/// the place and the words.
pub(crate) fn module(device: &wgpu::Device, name: &str, text: &str) -> wgpu::ShaderModule {
    let make = || {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(text.into()),
        })
    };
    if !cfg!(debug_assertions) {
        return make();
    }
    let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = make();
    if let Some(error) = pollster::block_on(errors.pop()) {
        let about = pollster::block_on(module.get_compilation_info());
        let words = about.messages.into_iter().next();
        let words = words.map_or(error.to_string(), |first| first.message);
        panic!("{}", words.trim());
    }
    module
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(
        expected = "Shader 'fog' parsing error: no definition in scope for identifier: `denisty`\n  \
                    ┌─ wgsl:2:28"
    )]
    fn a_mistake_of_ours_is_told_with_its_line() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, _) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let text =
            "fn fog(density: f32, far: f32) -> f32 {\n    return 1. - exp(-far * denisty);\n}\n";
        module(&device, "fog", text);
    }
}
