//! Shared rendering outcomes and recovery policy.
use nothing_paint_wgpu::Mistake;
use nothing_picture::{Shader, Shared};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::render_runtime::RenderPainter;

pub(crate) const SOURCE_COLOR_ASSUMED: &str = "source_color_assumed";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderPolicy {
    #[default]
    BestEffort,
    Strict,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderFidelity {
    #[default]
    Raster,
    Draft,
    Final,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RenderMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub painter: Option<RenderPainter>,
    pub fidelity: RenderFidelity,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RenderSourceLocation {
    pub file: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RenderDiagnostic {
    pub code: String,
    pub phase: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<RenderSourceLocation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery: Option<String>,
}

impl RenderDiagnostic {
    pub fn new(code: &str, phase: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            phase: phase.into(),
            message: message.into(),
            source: None,
            recovery: None,
        }
    }

    /// Where that is, as `FILE:LINE:COLUMN`, unless the message says so itself.
    pub fn place(&self) -> Option<String> {
        let RenderSourceLocation { file, line, column } = self.source.as_ref()?;
        let numbers = [line, column].into_iter().flatten();
        let numbers: String = numbers.map(|number| format!(":{number}")).collect();
        let place = format!("{}{numbers}", file.display());
        (!self.message.contains(&place)).then_some(place)
    }
}

#[derive(Debug)]
pub struct RenderFailure(pub Vec<RenderDiagnostic>);

impl std::fmt::Display for RenderFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (index, diagnostic) in self.0.iter().enumerate() {
            if index != 0 {
                f.write_str("; ")?;
            }
            write!(f, "[{}] {}", diagnostic.code, diagnostic.message)?;
            if let Some(place) = diagnostic.place() {
                write!(f, " ({place})")?;
            }
        }
        Ok(())
    }
}
impl std::error::Error for RenderFailure {}

pub fn diagnostics(error: &anyhow::Error) -> Vec<RenderDiagnostic> {
    error
        .downcast_ref::<RenderFailure>()
        .map(|failure| failure.0.clone())
        .unwrap_or_default()
}

/// A failure with this code, unless a shader that somebody wrote is to blame.
/// Then it has a code of its own and says where that is.
pub(crate) fn into_failure(error: anyhow::Error, code: &str, phase: &str) -> anyhow::Error {
    if error.is::<RenderFailure>() {
        return error;
    }
    let message = format!("{error:#}");
    let diagnostic = match shader_at_fault(&error) {
        Some((code, source)) => RenderDiagnostic {
            source: Some(source),
            ..RenderDiagnostic::new(code, phase, message)
        },
        None => RenderDiagnostic::new(code, phase, message),
    };
    RenderFailure(vec![diagnostic]).into()
}

fn shader_at_fault(error: &anyhow::Error) -> Option<(&'static str, RenderSourceLocation)> {
    if let Some(ShaderRefused(file)) = error.downcast_ref() {
        let source = RenderSourceLocation {
            file: file.clone(),
            line: None,
            column: None,
        };
        return Some(("shader_refused", source));
    }
    let Mistake { file, at, .. } = error.downcast_ref()?;
    let [line, column] = at.map_or([None; 2], |at| at.map(Some));
    let source = RenderSourceLocation {
        file: file.clone(),
        line,
        column,
    };
    Some(("shader_failed", source))
}

thread_local! {
    static SAMPLED: std::cell::RefCell<Option<Vec<RenderDiagnostic>>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn record(diagnostic: RenderDiagnostic) {
    SAMPLED.with_borrow_mut(|current| {
        if let Some(items) = current
            && !items.contains(&diagnostic)
        {
            items.push(diagnostic);
        }
    });
}

struct RestoreSampled(Option<Vec<RenderDiagnostic>>);

impl Drop for RestoreSampled {
    fn drop(&mut self) {
        SAMPLED.set(self.0.take());
    }
}

/// Capture sampled diagnostics, replaying them into any enclosing capture.
pub(crate) fn capture<T>(work: impl FnOnce() -> T) -> (T, Vec<RenderDiagnostic>) {
    let restore = RestoreSampled(SAMPLED.replace(Some(Vec::new())));
    let value = work();
    let items = SAMPLED.take().unwrap();
    drop(restore);
    for item in &items {
        record(item.clone());
    }
    (value, items)
}

#[derive(Debug)]
pub(crate) struct GpuArtworkFault(pub anyhow::Error);
impl std::fmt::Display for GpuArtworkFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:#}", self.0)
    }
}
impl std::error::Error for GpuArtworkFault {}

/// A shader that would have to run, in a project whose shaders may not.
#[derive(Debug)]
pub(crate) struct ShaderRefused(pub PathBuf);

impl std::fmt::Display for ShaderRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let file = self.0.display();
        write!(
            f,
            "{file}: a shader is a program, and this project's shaders may not run"
        )
    }
}

impl std::error::Error for ShaderRefused {}

/// The graphics card stopped working.
#[derive(Debug)]
pub(crate) struct DeviceLost {
    reason: String,
    /// The shaders of authors that it may have given up on.
    pub(crate) shaders: Vec<Shared<Shader>>,
}

impl DeviceLost {
    pub(crate) fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            shaders: Vec::new(),
        }
    }
}

impl std::fmt::Display for DeviceLost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for DeviceLost {}
