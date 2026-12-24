//! An effect joined with the engine's part, and what is said about a mistake.
//!
//! An author writes one function. The engine's part calls it and brings what it
//! reads the picture with. The author's text comes first: the order means
//! nothing in WGSL, and wgpu counts lines from the start of a shader. So its
//! lines are those of the author's file.
use super::ShaderKind;
use crate::graphics::ShaderText;
use anyhow::{Error, Result, anyhow};
use std::fmt::Display;

impl ShaderKind {
    /// What an effect of this kind has to declare. The engine's part calls it.
    fn declaration(self) -> &'static str {
        match self {
            Self::Point { .. } => {
                "fn effect(p: vec2<i32>, color: vec4<f32>, amount: f32) -> vec4<f32>"
            }
            Self::Sampled => "fn filter_pixel(p: vec2<i32>) -> vec4<f32>",
            Self::Backdrop2d => {
                "fn backdrop_pixel(local: vec2<f32>, size: vec2<f32>, screen: vec2<f32>) -> vec4<f32>"
            }
            Self::Temporal => {
                "fn temporal(pixel: vec2<i32>, current: vec4<f32>, previous_frames: u32) -> vec4<f32>"
            }
            Self::Coverage => "fn coverage_amount(local: vec2<f32>, phase: f32, alpha: f32) -> f32",
            // The engine wrote all of it.
            Self::LinearSource => "",
        }
    }
}

pub(super) struct EffectText<'a> {
    effect: ShaderText<'a>,
    declaration: &'static str,
    joined: String,
}

impl<'a> EffectText<'a> {
    pub fn new(kind: ShaderKind, effect: ShaderText<'a>, engine: &str) -> Self {
        Self {
            effect,
            declaration: kind.declaration(),
            joined: format!("{}\n{engine}", effect.text),
        }
    }

    /// A shader that no author has a part in.
    pub fn engine(text: &str) -> Self {
        Self {
            effect: ShaderText::engine(""),
            declaration: "",
            joined: text.to_owned(),
        }
    }

    /// Fails with the author's file, the place in it and wgpu's words if there
    /// is a mistake.
    pub fn compile(&self, device: &wgpu::Device) -> Result<wgpu::ShaderModule> {
        let file = self.effect.file.map(|file| file.to_string_lossy());
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(file.as_deref().unwrap_or("Nothing graphics shader")),
            source: wgpu::ShaderSource::Wgsl(self.joined.as_str().into()),
        });
        let mistake = pollster::block_on(module.get_compilation_info())
            .messages
            .into_iter()
            .find(|message| message.message_type == wgpu::CompilationMessageType::Error);
        match mistake {
            Some(mistake) => Err(self.mistake(mistake.message.trim(), mistake.location)),
            None => Ok(module),
        }
    }

    fn mistake(&self, words: &str, place: Option<wgpu::SourceLocation>) -> Error {
        let Some(place) = place.filter(|_| self.effect.file.is_some()) else {
            return self.error(words);
        };
        let start = place.offset as usize;
        if start < self.effect.text.len() {
            // wgpu counts columns in bytes, people count characters.
            let before = self.joined.get(..start).unwrap_or_default();
            let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
            return self.error_at(format_args!(":{}:{column}", place.line_number), words);
        }
        // The mistake is the author's, but it only shows in the engine's part.
        let called = self.joined.get(start..start + place.length as usize);
        let missing = self
            .declaration
            .strip_prefix("fn ")
            .zip(called)
            .and_then(|(declared, called)| declared.strip_prefix(called))
            .is_some_and(|rest| rest.starts_with('('));
        if missing {
            return self.error(format_args!("there is no `{}` in it", self.declaration));
        }
        self.error(format_args!(
            "it doesn't fit the engine's part of the shader. An effect declares \
             `{}`, closes every brace, and leaves the engine's own names and \
             bindings alone. Here the engine's part begins at line {}: {words}",
            self.declaration,
            self.effect.text.matches('\n').count() + 2,
        ))
    }

    /// Something is wrong that has no place in the text.
    pub fn error(&self, reason: impl Display) -> Error {
        self.error_at("", reason)
    }

    fn error_at(&self, place: impl Display, reason: impl Display) -> Error {
        match self.effect.file {
            Some(file) => anyhow!("invalid layer effect {}{place}: {reason}", file.display()),
            None => anyhow!("invalid shader of the engine: {reason}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Blend, Gpu, SourceFeatures};
    use super::*;
    use std::path::Path;

    const POINT: ShaderKind = ShaderKind::Point {
        blend: Blend::SourceOver,
        features: SourceFeatures {
            blur: false,
            grade: false,
        },
        intermediate: false,
    };
    const AUTHORED: [ShaderKind; 5] = [
        POINT,
        ShaderKind::Sampled,
        ShaderKind::Backdrop2d,
        ShaderKind::Temporal,
        ShaderKind::Coverage,
    ];

    fn said(gpu: &Gpu, kind: ShaderKind, text: &str) -> String {
        let file = Some(Path::new("looks/pencil.wgsl"));
        gpu.effect(kind, ShaderText { text, file })
            .expect_err("the effect has a mistake")
            .to_string()
    }

    #[test]
    fn a_mistake_has_its_place_in_the_authors_file() -> Result<()> {
        let gpu = Gpu::new()?;
        for kind in AUTHORED {
            let declaration = kind.declaration();
            let effect = |line: &str| {
                format!(
                    "// A look.\nfn half(x: f32) -> f32 {{\n    return x * 0.5;\n}}\n\n\
                     {declaration} {{\n    {line}\n}}\n"
                )
            };
            for (line, place, words) in [
                ("return colour;", ":7:12: ", "`colour`"),
                // wgpu names the place where it notices.
                ("return half(1.0)", ":8:1: ", "expected `;`"),
                // The column is the author's: ö and ß are two bytes each.
                ("/* größer */ return colour;", ":7:25: ", "`colour`"),
            ] {
                let said = said(&gpu, kind, &effect(line));
                let start = format!("invalid layer effect looks/pencil.wgsl{place}");
                assert!(said.starts_with(&start) && said.contains(words), "{said}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_missing_function_is_told_in_the_engines_own_words() -> Result<()> {
        let gpu = Gpu::new()?;
        for kind in AUTHORED {
            let declaration = kind.declaration();
            for text in ["", &format!("// {declaration} {{}}\nfn half() {{}}\n")] {
                assert_eq!(
                    said(&gpu, kind, text),
                    format!(
                        "invalid layer effect looks/pencil.wgsl: there is no `{declaration}` in it"
                    )
                );
            }
        }
        Ok(())
    }

    #[test]
    fn the_engine_calls_what_an_effect_declares() -> Result<()> {
        let gpu = Gpu::new()?;
        for kind in AUTHORED {
            let declaration = kind.declaration();
            let (_, answer) = declaration.split_once("-> ").expect("it answers");
            let text = format!("{declaration} {{ return {answer}(); }}");
            gpu.effect(
                kind,
                ShaderText {
                    text: &text,
                    file: None,
                },
            )?;
        }
        Ok(())
    }

    #[test]
    fn a_mistake_that_shows_in_the_engines_part_names_the_file() -> Result<()> {
        let gpu = Gpu::new()?;
        let good = "fn effect(p: vec2<i32>, color: vec4<f32>, amount: f32) -> vec4<f32> {\n    \
                    return color;\n}\n";
        for (text, begins, words) in [
            // A name of the engine's.
            (format!("struct Layer {{ a: f32 }}\n{good}"), 6, "`Layer`"),
            // An open brace.
            (good.replace("}\n", ""), 4, "expected"),
            // Another type than the engine gives.
            (good.replace("vec2<i32>", "vec2<f32>"), 5, "effect(dst"),
        ] {
            let said = said(&gpu, POINT, &text);
            assert!(
                said.starts_with("invalid layer effect looks/pencil.wgsl: it doesn't fit")
                    && said.contains(&format!("begins at line {begins}: "))
                    && said.contains(POINT.declaration())
                    && said.contains(words),
                "{said}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_mistake_that_only_the_pipeline_shows_names_the_file() -> Result<()> {
        let said = said(
            &Gpu::new()?,
            POINT,
            "override strength: f32;\n\
             fn effect(p: vec2<i32>, color: vec4<f32>, amount: f32) -> vec4<f32> {\n    \
             return color * strength;\n}\n",
        );
        assert!(
            said.starts_with("invalid layer effect looks/pencil.wgsl: ")
                && said.contains("strength"),
            "{said}"
        );
        Ok(())
    }
}
