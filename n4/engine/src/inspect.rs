//! The authored structure of one accepted project revision. Occurrence paths locate
//! individual uses; definitions and property keys are shared across those uses.
use crate::project_watch::InputOwner;
use crate::{FrameRate, graphics::Graphic};
use anyhow::{Context, Result, ensure};
use n4_format::ncf::UnqualifiedAttributes;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

fn is_zero(value: &u32) -> bool {
    *value == 0
}

mod markers;
mod tracks;
pub use markers::MarkerOccurrence;
use n4_format::index::Marker;
pub use tracks::{Layer, Track};

#[derive(Clone)]
pub(crate) struct Layout {
    pub(crate) name: String,
    pub(crate) placements: Vec<Placement>,
    pub(crate) off: std::collections::BTreeSet<String>,
    pub(crate) markers: Vec<Marker>,
}

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub name: String,
    pub fps: FrameRate,
    pub duration: u32,
    #[serde(rename = "fontReport")]
    pub font_report: crate::FontReport,
    pub placements: Vec<Placement>,
    pub definitions: BTreeMap<String, Definition>,
    #[serde(rename = "markerOccurrences", skip_serializing_if = "Vec::is_empty")]
    pub marker_occurrences: Vec<MarkerOccurrence>,
    #[serde(skip)]
    pub(crate) ruler_markers: Vec<Marker>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Placement {
    pub name: String,
    /// Address within this revision. Includes lane, definition and start in the enclosing scope.
    pub path: String,
    pub track: String,
    /// Disabled placements retain their address and the timing shown in the editor.
    pub enabled: bool,
    /// Half-open range in the enclosing editorial sequence.
    pub local: [u32; 2],
    /// Half-open range in the complete film.
    pub project: [u32; 2],
    /// The frame of the definition's own clock shown at the placement's first frame.
    #[serde(rename = "in", skip_serializing_if = "is_zero")]
    pub inpoint: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Placement>,
    /// Source-relative annotations authored on this row, before clipping.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    /// One-based row line in the enclosing timeline file.
    #[serde(skip)]
    pub(crate) row_line: Option<usize>,
    /// Resolved input for this occurrence in this snapshot only.
    #[serde(skip)]
    pub(crate) owner: Option<InputOwner>,
}

impl Placement {
    /// The address of an index row under the row that encloses it.
    pub(crate) fn address(parent: &str, track: &str, name: &str, start: u32) -> String {
        let component = format!("{track}:{name}@{start}");
        if parent.is_empty() {
            component
        } else {
            format!("{parent}/{component}")
        }
    }

    pub(crate) fn new(
        parent: &str,
        origin: u32,
        name: &str,
        track: &str,
        local: [u32; 2],
        definition: Option<String>,
    ) -> Result<Self> {
        let path = Self::address(parent, track, name, local[0]);
        let start = origin
            .checked_add(local[0])
            .context("placement start exceeds project clock")?;
        let end = origin
            .checked_add(local[1])
            .context("placement end exceeds project clock")?;
        Ok(Self {
            name: name.into(),
            path,
            track: track.into(),
            enabled: true,
            local,
            project: [start, end],
            inpoint: 0,
            definition,
            children: vec![],
            markers: vec![],
            row_line: None,
            owner: None,
        })
    }
}

#[derive(Debug, Serialize)]
pub struct Definition {
    /// Project-relative file holding the source definition.
    pub file: PathBuf,
    /// Media used by a footage or audio detail, where present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_camera: Option<String>,
    pub layers: Vec<Layer>,
    /// The length of a composition, which is the extent of its own V1 rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,
    /// The timed extent of an NCF source, measured on the inspection's frame grid.
    #[serde(rename = "sourceDuration", skip_serializing_if = "Option::is_none")]
    pub source_duration: Option<u32>,
    /// The rows of a composition's index on its own clock. Each use shows a
    /// window of them, so a row can be absent from a use and present here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Placement>,
    /// Annotations on the definition's own ruler.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
}

impl Definition {
    pub(crate) fn ncf(
        file: &Path,
        scene: &n4_format::ncf::NcfDocument,
        source_duration: Option<u32>,
    ) -> Result<Self> {
        let xml = scene.xml();
        let root = xml.root_element();
        Ok(Self {
            default_camera: root.unqualified_attribute("camera").map(str::to_owned),
            layers: tracks::ncf_layers(root)
                .with_context(|| format!("inspect {}", file.display()))?,
            source_duration,
            ..Self::graphics(file, &[])
        })
    }

    pub(crate) fn graphics(file: &Path, graphics: &[Graphic]) -> Self {
        Self {
            file: file.into(),
            source: None,
            default_camera: None,
            layers: tracks::layers(graphics, &[]),
            duration: None,
            source_duration: None,
            rows: vec![],
            markers: vec![],
        }
    }
    pub(crate) fn composition(
        file: &Path,
        duration: u32,
        rows: &[Placement],
        markers: &[Marker],
    ) -> Self {
        Self {
            duration: Some(duration),
            rows: rows.to_vec(),
            markers: markers.to_vec(),
            ..Self::graphics(file, &[])
        }
    }
    /// Resolve an authored property by its layer path. Repeated sibling names
    /// are valid, so a by-name query reports ambiguity instead of guessing.
    pub fn property(&self, names: &[String], property: &str) -> Result<(&Layer, &Track)> {
        let mut siblings = self.layers.as_slice();
        let mut owner = None;
        for name in names {
            let mut matches = siblings.iter().filter(|layer| layer.name == *name);
            let layer = matches
                .next()
                .with_context(|| format!("unknown layer {name:?}"))?;
            ensure!(matches.next().is_none(), "ambiguous sibling name {name:?}");
            owner = Some(layer);
            siblings = &layer.children;
        }
        let owner = owner.context("choose the layer that owns the property")?;
        let track = owner
            .tracks
            .iter()
            .find(|track| track.name == property)
            .with_context(|| {
                format!("unknown animated property {property:?} on {:?}", owner.name)
            })?;
        Ok((owner, track))
    }
}

impl Inspection {
    pub fn placement(&self, path: &str) -> Option<&Placement> {
        let mut siblings = self.placements.as_slice();
        for (idx, _) in path.match_indices('/') {
            siblings = &siblings.iter().find(|p| p.path == path[..idx])?.children;
        }
        siblings.iter().find(|p| p.path == path)
    }

    pub fn uses(&self, definition: &str) -> Vec<&Placement> {
        fn visit<'a>(placements: &'a [Placement], id: &str, result: &mut Vec<&'a Placement>) {
            for p in placements {
                if p.definition.as_deref() == Some(id) {
                    result.push(p);
                }
                visit(&p.children, id, result);
            }
        }
        let mut result = Vec::new();
        visit(&self.placements, definition, &mut result);
        result
    }
}
