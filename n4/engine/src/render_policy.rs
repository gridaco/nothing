//! Shared rendering outcomes and recovery policy.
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
            if let Some(source) = &diagnostic.source {
                write!(f, " ({})", source.file.display())?;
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

pub(crate) fn into_failure(error: anyhow::Error, code: &str, phase: &str) -> anyhow::Error {
    if error.downcast_ref::<RenderFailure>().is_some() {
        error
    } else {
        RenderFailure(vec![RenderDiagnostic::new(
            code,
            phase,
            format!("{error:#}"),
        )])
        .into()
    }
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

/// Leave preflight findings for the sampled paint pass to report.
pub(crate) fn without_recording<T>(work: impl FnOnce() -> T) -> T {
    let _restore = RestoreSampled(SAMPLED.replace(None));
    work()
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

#[derive(Debug)]
pub(crate) struct DeviceLost;

impl std::fmt::Display for DeviceLost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("compositor device was lost")
    }
}

impl std::error::Error for DeviceLost {}
