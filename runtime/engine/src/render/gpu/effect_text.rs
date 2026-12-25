//! The effects that an author can write for a layer.
//!
//! An author writes one function. The engine's part calls it and brings what it
//! reads the picture with.
use super::ShaderKind;
use crate::graphics::ShaderText;
use anyhow::{Error, Result, anyhow};
use nothing_paint_wgpu::{AuthorShader, Mistake, own_shader};
use std::{borrow::Cow, fmt::Display};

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

/// A shader of the compositor.
pub(super) enum EffectText<'a> {
    /// The engine wrote all of it.
    Engine(Cow<'a, str>),
    /// The engine calls what an author wrote.
    Author(AuthorShader<'a>),
}

impl<'a> EffectText<'a> {
    pub fn new(kind: ShaderKind, effect: ShaderText<'a>, engine: &str) -> Self {
        match effect.file {
            Some(file) => Self::Author(AuthorShader::new(
                file,
                effect.text,
                kind.declaration(),
                engine,
            )),
            None => Self::Engine(format!("{}\n{engine}", effect.text).into()),
        }
    }

    pub fn compile(&self, device: &wgpu::Device) -> Result<wgpu::ShaderModule> {
        match self {
            Self::Engine(text) => Ok(own_shader(device, "compositor", text)),
            Self::Author(shader) => shader.module(device).map_err(invalid),
        }
    }

    /// Something is wrong that has no place in the text.
    pub fn error(&self, reason: impl Display) -> Error {
        match self {
            Self::Engine(_) => anyhow!("invalid shader of the engine: {reason}"),
            Self::Author(shader) => invalid(shader.error(reason)),
        }
    }
}

fn invalid(mistake: Mistake) -> Error {
    Error::from(mistake).context("invalid layer effect")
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
        let error = gpu.effect(kind, ShaderText { text, file });
        format!("{:#}", error.expect_err("the effect has a mistake"))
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
                let start = format!("invalid layer effect: looks/pencil.wgsl{place}");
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
                        "invalid layer effect: looks/pencil.wgsl: there is no `{declaration}` in it"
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
                said.starts_with("invalid layer effect: looks/pencil.wgsl: it doesn't fit")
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
            said.starts_with("invalid layer effect: looks/pencil.wgsl: ")
                && said.contains("strength"),
            "{said}"
        );
        Ok(())
    }
}
