//! Project editorial cues through the same source windows as their placements.
use super::{Inspection, Placement};
use crate::{FrameRate, project::INDEX};
use nothing_format::index::{Marker, MarkerSpan, MarkerTime};
use serde::Serialize;
use std::{
    cmp::Ordering,
    path::{Path, PathBuf},
};

/// One marker as seen from an editor scope. The file and ID identify its owner
/// across revisions. Occurrence paths identify the particular use in this revision.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkerOccurrence {
    pub file: PathBuf,
    pub id: String,
    pub label: Option<String>,
    /// The composition occurrence for a ruler cue, or annotated clip for a row cue.
    pub occurrence: String,
    /// Timeline scope in which this marker was written.
    pub scope: String,
    /// The clip in the open scope on which to display this cue, if any.
    pub clip: Option<String>,
    pub projected: bool,
    /// The cue is within its placement's trim, or is written on the open ruler.
    pub visible: bool,
    /// Authored coordinates, including any part outside the visible window.
    pub span: MarkerSpan,
    /// Approximate project-frame coordinates for presentation.
    pub start: f64,
    pub end: Option<f64>,
    /// Exact project-frame coordinates for consumers that need subframe precision.
    pub exact_start: String,
    pub exact_end: Option<String>,
}

/// A nonnegative frame address in its original clock.
#[derive(Clone, Copy)]
struct Frame {
    n: u128,
    d: u128,
}

impl Frame {
    fn authored(time: MarkerTime, fps: FrameRate) -> Self {
        let (n, d) = time.frame_ratio((fps.0, fps.1));
        Self { n, d }
    }

    fn boundary(frame: u32) -> Self {
        Self {
            n: frame.into(),
            d: 1,
        }
    }

    fn cmp_boundary(self, frame: u32) -> Ordering {
        self.n.cmp(&(u128::from(frame) * self.d))
    }

    fn project(self, zero: i64) -> (f64, String) {
        let offset = u128::from(zero.unsigned_abs()) * self.d;
        let (negative, numerator) = if zero < 0 {
            (self.n < offset, self.n.abs_diff(offset))
        } else {
            (false, self.n + offset)
        };
        let mut left = numerator;
        let mut right = self.d;
        while right != 0 {
            (left, right) = (right, left % right);
        }
        let n = numerator / left;
        let d = self.d / left;
        let sign = if negative { "-" } else { "" };
        let exact = if d == 1 {
            format!("{sign}{n}")
        } else {
            format!("{sign}{n}/{d}")
        };
        let value = (if negative { -1. } else { 1. }) * n as f64 / d as f64;
        (value, exact)
    }
}

struct MarkerView<'a> {
    file: &'a Path,
    occurrence: &'a str,
    scope: &'a str,
    clip: Option<&'a str>,
    projected: bool,
    zero: i64,
    window: Option<[u32; 2]>,
}

impl MarkerView<'_> {
    fn resolve(&self, marker: &Marker, fps: FrameRate) -> Option<MarkerOccurrence> {
        let frame = |time| Frame::authored(time, fps);
        let (mut start, mut end) = match marker.span {
            MarkerSpan::Point { at } => (frame(at), None),
            MarkerSpan::Range { start, end } => (frame(start), Some(frame(end))),
        };
        let mut visible = true;
        if let Some([first, last]) = self.window {
            if start.cmp_boundary(last).is_ge()
                || end.is_some_and(|end| end.cmp_boundary(first).is_le())
                || end.is_none() && start.cmp_boundary(first).is_lt()
            {
                if self.projected {
                    return None;
                }
                visible = false;
            } else {
                if start.cmp_boundary(first).is_lt() {
                    start = Frame::boundary(first);
                }
                if let Some(end) = &mut end
                    && end.cmp_boundary(last).is_gt()
                {
                    *end = Frame::boundary(last);
                }
            }
        }

        let (start, exact_start) = start.project(self.zero);
        let (end, exact_end) = end
            .map(|end| end.project(self.zero))
            .map_or((None, None), |(value, exact)| (Some(value), Some(exact)));
        Some(MarkerOccurrence {
            file: self.file.into(),
            id: marker.id.clone(),
            label: marker.label.clone(),
            occurrence: self.occurrence.into(),
            scope: self.scope.into(),
            clip: self.clip.map(str::to_owned),
            projected: self.projected,
            visible,
            span: marker.span,
            start,
            end,
            exact_start,
            exact_end,
        })
    }
}

impl Inspection {
    /// Recognize an authored cue even when no open occurrence exposes its time.
    pub fn has_marker(&self, file: &Path, id: &str) -> bool {
        let contains = |markers: &[Marker]| markers.iter().any(|marker| marker.id == id);
        if file == Path::new(INDEX) {
            contains(&self.ruler_markers)
                || self.placements.iter().any(|row| contains(&row.markers))
        } else {
            self.definitions.values().any(|definition| {
                definition.file == file
                    && (contains(&definition.markers)
                        || definition.rows.iter().any(|row| contains(&row.markers)))
            })
        }
    }

    /// List the open ruler and the projected cues visible on clips in that scope.
    /// Ruler cues remain inspectable at the owner level beyond any placement window.
    pub fn markers(&self, scope: &str) -> Vec<MarkerOccurrence> {
        if scope.is_empty() || scope == "root" {
            return self.marker_occurrences.clone();
        }
        self.resolve_markers(scope)
    }

    pub(crate) fn resolve_markers(&self, scope: &str) -> Vec<MarkerOccurrence> {
        let (file, occurrence, markers, rows, zero) = if scope.is_empty() || scope == "root" {
            (
                Path::new(INDEX),
                "",
                self.ruler_markers.as_slice(),
                self.placements.as_slice(),
                0,
            )
        } else {
            let Some(placement) = self.placement(scope) else {
                return vec![];
            };
            let Some(definition) = placement
                .definition
                .as_ref()
                .and_then(|key| self.definitions.get(key))
                .filter(|definition| definition.duration.is_some())
            else {
                return vec![];
            };
            (
                definition.file.as_path(),
                scope,
                definition.markers.as_slice(),
                placement.children.as_slice(),
                clock_zero(placement),
            )
        };
        let ruler = MarkerView {
            file,
            occurrence,
            scope: occurrence,
            clip: None,
            projected: false,
            zero,
            window: None,
        };
        let mut result = Vec::new();
        result.extend(
            markers
                .iter()
                .filter_map(|marker| ruler.resolve(marker, self.fps)),
        );
        for row in rows {
            self.markers_for_row(row, file, occurrence, &row.path, false, &mut result);
        }
        result.sort_by(|a, b| {
            a.start
                .total_cmp(&b.start)
                .then_with(|| a.occurrence.cmp(&b.occurrence))
                .then_with(|| a.id.cmp(&b.id))
        });
        result
    }

    fn markers_for_row(
        &self,
        row: &Placement,
        file: &Path,
        scope: &str,
        clip: &str,
        projected: bool,
        result: &mut Vec<MarkerOccurrence>,
    ) {
        let Some(last) = row.inpoint.checked_add(row.project[1] - row.project[0]) else {
            // Footage with an overflowing source window fails when sampled; no
            // marker beyond the representable part is visible in the row.
            return;
        };
        let view = MarkerView {
            file,
            occurrence: &row.path,
            scope,
            clip: Some(clip),
            projected,
            zero: clock_zero(row),
            window: Some([row.inpoint, last]),
        };
        result.extend(
            row.markers
                .iter()
                .filter_map(|marker| view.resolve(marker, self.fps)),
        );
        if let Some(definition) = row
            .definition
            .as_ref()
            .and_then(|key| self.definitions.get(key))
            && definition.duration.is_some()
        {
            let ruler = MarkerView {
                file: &definition.file,
                scope: &row.path,
                projected: true,
                ..view
            };
            result.extend(
                definition
                    .markers
                    .iter()
                    .filter_map(|marker| ruler.resolve(marker, self.fps)),
            );
            for child in &row.children {
                self.markers_for_row(child, &definition.file, &row.path, clip, true, result);
            }
        }
    }
}

fn clock_zero(row: &Placement) -> i64 {
    i64::from(row.project[0]) - i64::from(row.inpoint)
}
