//! Modules of shaders, and what is said about a mistake in one.
use anyhow::Error;
use std::{
    borrow::Cow,
    fmt::{self, Display},
    ops::Range,
    path::{Path, PathBuf},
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
pub fn own_shader(device: &wgpu::Device, name: &str, text: &str) -> wgpu::ShaderModule {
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

/// A shader that calls a function which someone else wrote.
///
/// The author's text comes first: the order means nothing in WGSL, and wgpu
/// counts lines from the start of a shader. So its lines are those of the
/// author's file.
pub struct AuthorShader<'a> {
    file: &'a Path,
    text: &'a str,
    /// What the author has to declare.
    declaration: &'a str,
    joined: String,
}

impl<'a> AuthorShader<'a> {
    /// Join an author's text with our part, which calls what the author has to
    /// declare.
    pub fn new(file: &'a Path, text: &'a str, declaration: &'a str, ours: &str) -> Self {
        Self {
            file,
            text,
            declaration,
            joined: format!("{text}\n{ours}"),
        }
    }

    /// Make the module. If there is a mistake, this fails with the author's
    /// file, the place in it and wgpu's words.
    pub fn module(&self, device: &wgpu::Device) -> Result<wgpu::ShaderModule, Mistake> {
        let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(&self.file.to_string_lossy()),
            source: wgpu::ShaderSource::Wgsl(self.joined.as_str().into()),
        });
        let Some(error) = pollster::block_on(errors.pop()) else {
            return Ok(module);
        };
        let Some(mistake) = first_mistake(&module) else {
            return Err(self.error(error));
        };
        let place = mistake.location.map(|at| {
            let start = at.offset as usize;
            start..start + at.length as usize
        });
        Err(self.mistake(mistake.message.trim(), place))
    }

    /// Say what is wrong at a place in the joined text.
    fn mistake(&self, words: &str, place: Option<Range<usize>>) -> Mistake {
        let Some(place) = place else {
            return self.error(words);
        };
        if place.start < self.text.len() {
            return Mistake::at(self.file, self.text, place.start, words);
        }
        // The mistake is the author's, but it only shows in our part.
        let called = self.joined.get(place).unwrap_or_default();
        let declared = self.declaration.strip_prefix("fn ");
        let missing = declared
            .and_then(|declared| declared.strip_prefix(called))
            .is_some_and(|rest| rest.starts_with('('));
        if missing {
            return self.error(format_args!("there is no `{}` in it", self.declaration));
        }
        self.error(format_args!(
            "it doesn't fit the engine's part of the shader. An effect declares \
             `{}`, closes every brace, and leaves the engine's own names and \
             bindings alone. Here the engine's part begins at line {}: {words}",
            self.declaration,
            self.text.matches('\n').count() + 2,
        ))
    }

    /// Something is wrong that has no place in the text.
    pub fn error(&self, reason: impl Display) -> Mistake {
        Mistake::new(self.file, reason)
    }
}

/// Let a device compile a shader of an author's that we have read, and make a
/// pipeline of it.
///
/// No mistake is left in it then. But the compiler of a graphics card can have
/// limits of its own, and mistakes as well.
pub(crate) fn card_shader(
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
    let mut lines = words.lines();
    let error = lines.find_map(|line| Some(line.split_once("error: ")?.1));
    // If its compiler breaks down, there is none, and wgpu says first where.
    let all = || words.split_once(" shader: ").map_or(words, |(_, all)| all);
    error.unwrap_or_else(all).trim()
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
        for (words, said) in [
            (format!("{failed}{warned}"), "no room"),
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
    #[should_panic(
        expected = "Shader 'half' parsing error: no definition in scope for identifier: \
                               `colour`\n  ┌─ wgsl:3:12"
    )]
    fn a_mistake_of_ours_is_told_with_its_line() {
        let text =
            "// Half as bright.\nfn half(color: f32) -> f32 {\n    return colour * 0.5;\n}\n";
        own_shader(&device().0, "half", text);
    }

    const HALVES: &str = "fn half(x: f32) -> f32";

    /// What is said about an author's text, if our part calls a function that
    /// halves.
    fn said(text: &str) -> String {
        let ours = "struct Ours { x: f32 }\nfn quarter(x: f32) -> f32 { return half(half(x)); }\n";
        let shader = AuthorShader::new(Path::new("a folder/half.wgsl"), text, HALVES, ours);
        let module = shader.module(&device().0);
        module.map_or_else(|error| error.to_string(), |_| String::new())
    }

    #[test]
    fn a_mistake_of_an_author_is_told_with_its_place() {
        assert_eq!(said(&format!("{HALVES} {{ return x / 2.0; }}")), "");
        for (line, place, words) in [
            ("    return y / 2.0;", "3:12: ", "`y`"),
            // The column is the author's: ö and ß are two bytes each.
            ("    /* größer */ return y;", "3:25: ", "`y`"),
            // wgpu names the place where it notices.
            ("    return x / 2.0", "4:1: ", "expected `;`"),
        ] {
            let said = said(&format!("// Halves.\n{HALVES} {{\n{line}\n}}\n"));
            let start = format!("a folder/half.wgsl:{place}");
            assert!(said.starts_with(&start) && said.contains(words), "{said}");
        }
    }

    #[test]
    fn a_mistake_that_shows_in_our_part_is_told_as_the_authors() {
        let missing = format!("a folder/half.wgsl: there is no `{HALVES}` in it");
        assert_eq!(said("fn halve(x: f32) -> f32 { return x / 2.0; }"), missing);
        assert_eq!(said(""), missing);
        for (text, begins) in [
            // An open brace, another type, and a name of ours.
            (format!("{HALVES} {{\n    return x / 2.0;\n"), 4),
            ("fn half(x: i32) -> i32 { return x / 2; }\n".to_owned(), 3),
            (
                format!("struct Ours {{ y: f32 }}\n{HALVES} {{ return x; }}"),
                3,
            ),
        ] {
            let said = said(&text);
            let start = "a folder/half.wgsl: it doesn't fit the engine's part";
            let line = format!("begins at line {begins}: ");
            assert!(said.starts_with(start) && said.contains(&line), "{said}");
        }
    }
}
