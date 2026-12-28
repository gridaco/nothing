//! Modules of shaders, and what is said about a mistake in one.
use anyhow::Error;
use std::{
    borrow::Cow,
    fmt::{self, Display},
    panic::resume_unwind,
    path::{Path, PathBuf},
    thread,
};
use wgpu::naga::Module;

/// Something is wrong with a shader that someone else wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub file: PathBuf,
    /// The line in it and the column there, both from 1. Not every mistake has
    /// a place.
    pub at: Option<[u32; 2]>,
    pub words: String,
}

impl Mistake {
    /// Something that has no place in the file.
    pub(crate) fn new(file: &Path, words: impl Display) -> Self {
        Self {
            file: file.to_owned(),
            at: None,
            words: words.to_string(),
        }
    }

    /// Something at a place in the file's text.
    pub(crate) fn at(file: &Path, text: &str, at: usize, words: impl Display) -> Self {
        // Libraries count columns in bytes, people count characters.
        let before = text.get(..at).unwrap_or(text);
        let line = before.matches('\n').count() + 1;
        let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
        Self {
            at: Some([line as u32, column as u32]),
            ..Self::new(file, words)
        }
    }
}

impl Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { file, at, words } = self;
        write!(f, "{}:", file.display())?;
        if let Some([line, column]) = at {
            write!(f, "{line}:{column}:")?;
        }
        write!(f, " {words}")
    }
}

impl std::error::Error for Mistake {}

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
        let words = first_mistake(&module).map_or(error.to_string(), |mistake| mistake.message);
        panic!("{}", words.trim());
    }
    module
}

/// The first mistake that wgpu found in a shader.
fn first_mistake(module: &wgpu::ShaderModule) -> Option<wgpu::CompilationMessage> {
    let about = pollster::block_on(module.get_compilation_info());
    let mut messages = about.messages.into_iter();
    messages.find(|message| message.message_type == wgpu::CompilationMessageType::Error)
}

/// So much of the stack do other people's compilers get. Like all readers they
/// go one step deeper into it for what stands inside of something else. The one
/// that comes with Windows needs more than a program's first thread has there.
/// A stack takes memory only as far as somebody goes into it.
const DEEP: usize = 64 << 20;

/// Let a device compile a shader of an author's that we have read, and make a
/// pipeline of it.
///
/// No mistake is left in it then. But the compiler of a graphics card can have
/// limits of its own, and mistakes as well.
pub(crate) fn card_shader(
    device: &wgpu::Device,
    file: &Path,
    module: Module,
    pipeline: impl FnOnce(&wgpu::ShaderModule) -> wgpu::RenderPipeline + Send,
) -> Result<wgpu::RenderPipeline, Mistake> {
    thread::scope(|scope| {
        let compiler = thread::Builder::new().name("shader compiler".into());
        let compiler = compiler.stack_size(DEEP);
        let compile = || compiled(device, file, module, pipeline);
        let compiled = compiler.spawn_scoped(scope, compile).map_err(|error| {
            let words = format_args!("the system has no room for the compiler: {error}");
            Mistake::new(file, words)
        })?;
        (compiled.join()).unwrap_or_else(|panic| resume_unwind(panic))
    })
}

fn compiled(
    device: &wgpu::Device,
    file: &Path,
    module: Module,
    pipeline: impl FnOnce(&wgpu::ShaderModule) -> wgpu::RenderPipeline,
) -> Result<wgpu::RenderPipeline, Mistake> {
    // What wgpu itself refuses, and what the card's compiler does.
    let own = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let foreign = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(&file.to_string_lossy()),
        source: wgpu::ShaderSource::Naga(Cow::Owned(module)),
    });
    let pipeline = pipeline(&module);
    let foreign = pollster::block_on(foreign.pop());
    let own = pollster::block_on(own.pop());
    let Some(error) = foreign.or(own) else {
        return Ok(pipeline);
    };
    let words = Error::from(error).root_cause().to_string();
    let words = first_error(&words);
    Err(Mistake::new(
        file,
        format_args!("there is no mistake in it, but the graphics card refuses it: {words}"),
    ))
}

/// The first thing that a compiler really minds. It also warns about parts that
/// are ours, and names lines of a text that nobody has seen.
fn first_error(words: &str) -> &str {
    let error = words.lines().find_map(|line| {
        let mut errors = line.match_indices("error");
        errors.find_map(|(at, error)| {
            let (code, words) = line[at + error.len()..].split_once(": ")?;
            // Windows' compiler numbers them, as in `error X3500: `.
            (code.is_empty() || code.starts_with(" X")).then_some(words)
        })
    });
    // If its compiler breaks down, there is none, and wgpu says first where.
    let all = || words.split_once(" shader: ").map_or(words, |(_, all)| all);
    error.unwrap_or_else(all).trim()
}

/// Return independent built-in pipelines in the order given. Use at most
/// four threads including the caller, who has already checked the modules.
/// Authors' shaders have their own diagnostics and never go through this path.
pub(crate) fn compile<K: Copy + Sync>(
    keys: &[K],
    make: impl Fn(K) -> wgpu::RenderPipeline + Sync,
) -> Vec<wgpu::RenderPipeline> {
    let part = |slice: &[K]| slice.iter().copied().map(&make).collect::<Vec<_>>();
    if keys.len() < 2 {
        return part(keys);
    }
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4);
    thread::scope(|scope| {
        let mut parts = keys.chunks(keys.len().div_ceil(workers));
        let first = parts.next().unwrap();
        let mut tasks = Vec::new();
        let mut out = Vec::with_capacity(keys.len());
        for chunk in parts {
            let part = &part;
            let task = thread::Builder::new().spawn_scoped(scope, move || part(chunk));
            tasks.push((chunk, task));
        }
        out.extend(part(first));
        for (chunk, task) in tasks {
            out.extend(match task {
                Ok(task) => task.join().unwrap_or_else(|panic| resume_unwind(panic)),
                Err(_) => part(chunk),
            });
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::device;

    #[test]
    fn a_card_is_quoted_without_what_nobody_can_use() {
        let failed = "Internal error in ShaderStages { .. } shader: Metal: ";
        let warned =
            "program_source:7:1: warning: unused\nprogram_source:9:3: error: no room\n1 error";
        let windows = "FXC D3DCompile error (Unspecified error (0x80004005)): \
             C:\\film\\looks\\mine.wgsl(7,1-9): warning X3550: forcing loop to unroll\n\
             C:\\film\\looks\\mine.wgsl(9,5-15): error X3511: unable to unroll loop\n";
        for (words, said) in [
            (format!("{failed}{warned}"), "no room"),
            (windows.to_owned(), "unable to unroll loop"),
            (
                format!("{failed}Compilation failed. "),
                "Metal: Compilation failed.",
            ),
            ("too much".to_owned(), "too much"),
        ] {
            assert_eq!(first_error(&words), said);
        }
    }

    #[test]
    // The release probe uses the same module path as the engine. wgpu's
    // short error is all that path requests in an optimized build.
    #[cfg_attr(
        not(debug_assertions),
        should_panic(expected = "Shader 'half' parsing error")
    )]
    #[cfg_attr(
        debug_assertions,
        should_panic(
            expected = "Shader 'half' parsing error: no definition in scope for identifier: \
                               `colour`\n  ┌─ wgsl:3:12"
        )
    )]
    fn a_mistake_of_ours_reports_the_line_in_debug_builds() {
        let text =
            "// Half as bright.\nfn half(color: f32) -> f32 {\n    return colour * 0.5;\n}\n";
        own_shader(&device().0, "half", text);
    }

    #[test]
    fn a_place_counts_characters_and_not_bytes() {
        let text = "// Half as bright.\n/* größer */ return y;\n";
        let at = text.find('y').unwrap();
        let mistake = Mistake::at(Path::new("a folder/half.wgsl"), text, at, "no `y`");
        assert_eq!(mistake.to_string(), "a folder/half.wgsl:2:21: no `y`");
    }
}
