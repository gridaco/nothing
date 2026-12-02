use crate::{project::relative, render::ncf::Scene};
use anyhow::Result;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Missing family requests in the authored NCF graph for this font environment.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontReport {
    pub missing_families: Vec<MissingFontFamily>,
}

impl FontReport {
    /// Inspect the on-disk timeline and NCF sources without opening media.
    pub fn load(path: &Path) -> Result<Self> {
        crate::project::load_font_report(path)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingFontFamily {
    pub family: String,
    pub uses: Vec<FontUse>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontUse {
    pub file: PathBuf,
    pub line: u32,
    pub column: u32,
    pub element: String,
    pub weight: Option<u16>,
    pub substitute: Option<String>,
}

pub(crate) struct FontReportBuilder {
    root: PathBuf,
    visited: BTreeSet<PathBuf>,
    missing: BTreeMap<String, BTreeSet<FontUse>>,
}

impl FontReportBuilder {
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            visited: BTreeSet::new(),
            missing: BTreeMap::new(),
        }
    }

    pub(crate) fn visit_file(&mut self, file: &Path) -> bool {
        self.visited.insert(file.to_owned())
    }

    pub(crate) fn has_visited(&self, file: &Path) -> bool {
        self.visited.contains(file)
    }

    pub(crate) fn record(&mut self, family: &str, mut site: FontUse) {
        site.file = relative(&self.root, &site.file).into();
        self.missing.entry(family.into()).or_default().insert(site);
    }

    pub(crate) fn finish(self) -> FontReport {
        FontReport {
            missing_families: self
                .missing
                .into_iter()
                .map(|(family, uses)| MissingFontFamily {
                    family,
                    uses: uses.into_iter().collect(),
                })
                .collect(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct AuthoredFontReport(Result<Arc<FontReport>, Arc<anyhow::Error>>);

#[derive(Debug)]
struct SharedReportError(Arc<anyhow::Error>);

impl fmt::Display for SharedReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl Error for SharedReportError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.0.source()
    }
}

impl AuthoredFontReport {
    pub(crate) fn collect<'a>(
        root: &Path,
        scenes: impl IntoIterator<Item = &'a Arc<Scene>>,
    ) -> Self {
        let collect = || -> Result<FontReport> {
            let mut builder = FontReportBuilder::new(root);
            for scene in scenes {
                scene.collect_missing_fonts(&mut builder)?;
            }
            Ok(builder.finish())
        };
        Self(collect().map(Arc::new).map_err(Arc::new))
    }

    pub(crate) fn report(&self) -> Result<&FontReport> {
        self.0
            .as_deref()
            .map_err(|error| SharedReportError(Arc::clone(error)).into())
    }
}
