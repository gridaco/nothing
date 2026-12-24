//! Modules of shaders, and what is said about a mistake in one.

/// Make a module of a shader that comes with the program.
///
/// A mistake in it is ours, and ends the program. wgpu alone would only say
/// that there is one. So until the program is released, this looks for the place
/// and the words.
pub(crate) fn own_shader(device: &wgpu::Device, name: &str, text: &str) -> wgpu::ShaderModule {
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
        let words = mistake(&module).map_or(error.to_string(), |mistake| mistake.message);
        panic!("{}", words.trim());
    }
    module
}

/// The first mistake that wgpu found in a shader.
fn mistake(module: &wgpu::ShaderModule) -> Option<wgpu::CompilationMessage> {
    let about = pollster::block_on(module.get_compilation_info());
    let mut messages = about.messages.into_iter();
    messages.find(|message| message.message_type == wgpu::CompilationMessageType::Error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::device;

    #[test]
    #[should_panic(
        expected = "Shader 'half' parsing error: no definition in scope for identifier: \
                               `colour`\n  ┌─ wgsl:3:12"
    )]
    fn a_mistake_of_ours_is_told_with_its_line() {
        let text =
            "// Half as bright.\nfn half(color: f32) -> f32 {\n    return colour * 0.5;\n}\n";
        own_shader(&device().0, "half", text);
    }
}
