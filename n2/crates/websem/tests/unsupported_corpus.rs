//! Every fixture in the `unsupported/` corpus departs by name, in both
//! admissions, and the directory holds nothing else.
//!
//! The corpus documents what this slice refuses and why. Before this gate it
//! documented that to *humans* only: thirteen of its twenty files had no reader
//! at all, and the four that did were pinned one `include_str!` at a time, so a
//! new file could be added — or an old one silently start rendering — with
//! nothing to notice. The table below is read against `read_dir`, so adding a
//! fixture without declaring it fails, and deleting one without removing its row
//! fails too.
//!
//! The property being defended is the programme's invariant, stated over a whole
//! directory instead of one construct: **nothing here renders silently.** A
//! fixture either refuses in both admissions, because its construct is a
//! document-level contract no per-element hole can express, or it is
//! attributable and best-effort declares it by name at a stable path. There is
//! no third outcome, and a fixture that started rendering would land in it.

#[path = "support/fixture_fonts.rs"]
mod fixture_fonts;
#[path = "support/unsupported_fixture.rs"]
mod unsupported_fixture;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use websem::DegradationAction;

/// What the two admissions must do with a fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Departure {
    /// A document-level contract: the viewport grammar and root sizing decide
    /// the canvas itself, so best-effort cannot soften them into a hole
    /// without inventing pixels. Both admissions refuse.
    BothRefuse,
    /// Attributable to an element or to one stylesheet, so strict refuses and
    /// best-effort renders the rest and declares this by name.
    DeclaredByBestEffort,
}

use Departure::{BothRefuse, DeclaredByBestEffort};

/// The closed enumeration: every file, what it must do, and a fragment of the
/// reason that must name the construct. The fragments are deliberately the
/// construct itself — a refusal that stopped naming what it refused would pass
/// a bare "does it error" check and fail this one.
const CORPUS: &[(&str, Departure, &str)] = &[
    (
        "svg-paint-server-source-filter",
        DeclaredByBestEffort,
        "paint-server source-extent needs its multi-operation filter or mask profile",
    ),
    (
        "svg-paint-server-source-mask",
        DeclaredByBestEffort,
        "paint-server source-extent needs its multi-operation filter or mask profile",
    ),
    (
        "svg-opacity-source-root-path",
        BothRefuse,
        "opacity source-extent needs its path-source enclosure profile",
    ),
    (
        "svg-opacity-source-marker-client",
        DeclaredByBestEffort,
        "opacity source-extent needs its marker-client source profile",
    ),
    (
        "svg-opacity-source-mask-program",
        DeclaredByBestEffort,
        "opacity source-extent needs its mask, pattern, or marker source-program profile",
    ),
    (
        "svg-opacity-source-child-transform",
        DeclaredByBestEffort,
        "opacity source-extent needs its independently transformed contributor profile",
    ),
    (
        "svg-opacity-source-clipped-contributor",
        DeclaredByBestEffort,
        "opacity source-extent needs the non-nested, completely represented source profile",
    ),
    (
        "svg-opacity-source-complex-stroke",
        DeclaredByBestEffort,
        "opacity source-extent needs its complex-stroke enclosure profile",
    ),
    (
        "svg-opacity-source-enclosing-filter",
        DeclaredByBestEffort,
        "opacity source-extent needs its enclosing filter or mask profile",
    ),
    (
        "svg-opacity-source-enclosing-mask",
        DeclaredByBestEffort,
        "opacity source-extent needs its enclosing filter or mask profile",
    ),
    (
        "svg-opacity-source-nested-contributor",
        DeclaredByBestEffort,
        "opacity source-extent needs the non-nested, completely represented source profile",
    ),
    (
        "svg-opacity-source-omitted-stroke",
        DeclaredByBestEffort,
        "opacity source-extent needs the non-nested, completely represented source profile",
    ),
    (
        "svg-opacity-source-path",
        DeclaredByBestEffort,
        "opacity source-extent needs its path-source enclosure profile",
    ),
    (
        "svg-opacity-source-pattern-program",
        DeclaredByBestEffort,
        "opacity source-extent needs its mask, pattern, or marker source-program profile",
    ),
    (
        "svg-opacity-source-shear",
        DeclaredByBestEffort,
        "opacity source-extent needs its shear or unequal-scale source mapping profile",
    ),
    (
        "svg-opacity-source-transparent-contributor",
        DeclaredByBestEffort,
        "opacity source-extent needs the non-nested, completely represented source profile",
    ),
    (
        "svg-opacity-source-unequal-scale",
        DeclaredByBestEffort,
        "opacity source-extent needs its shear or unequal-scale source mapping profile",
    ),
    (
        "svg-group-blend-sibling-review-zero-pattern",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-hide-empty-leaf",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-hide-empty-group",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-hide-empty-use",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-hide-empty-viewport",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-hide-zero-region-leaf",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-hide-zero-region-group",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-hide-zero-region-use",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-hide-zero-region-viewport",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-leaf-offset",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-group-offset",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-leaf-blur",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-group-blur",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-leaf-mask",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-group-mask",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-leaf-clip",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-group-clip",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-nested-clipped",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-nested-visible",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-singular",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-stopless-singular",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-review-painted-zero-domain",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-domain-mapped",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-domain-circle",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-domain-non-scaling",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-sibling-domain-opacity",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-source-domain-root-transparent",
        BothRefuse,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-source-domain-root-bare",
        BothRefuse,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-source-domain-enclosure",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-stroke-context-missing",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-stroke-context-none",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-source-domain-non-scaling",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-source-domain-range",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-source-domain-pattern-sibling",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-stroke-empty-gradient",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-stroke-missing-reference",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-stroke-none-fallback",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-root-opacity",
        BothRefuse,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-transform",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-rotation",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-viewport",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-clip",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-child-opacity",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-zero-opacity",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-pattern-stroke",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-nested-blend",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-isolation",
        DeclaredByBestEffort,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-linear-extent-root",
        BothRefuse,
        "linear-gradient source-extent",
    ),
    (
        "svg-group-blend-root-filter-sibling",
        BothRefuse,
        "image-effect composition",
    ),
    (
        "svg-group-blend-source-path",
        DeclaredByBestEffort,
        "group-source precision",
    ),
    (
        "svg-group-blend-source-ellipse",
        DeclaredByBestEffort,
        "group-source precision",
    ),
    (
        "svg-group-blend-source-clip",
        DeclaredByBestEffort,
        "group-source precision",
    ),
    (
        "svg-group-blend-source-isolation",
        DeclaredByBestEffort,
        "group-source precision",
    ),
    (
        "svg-group-blend-root-opacity",
        BothRefuse,
        "root-layer precision",
    ),
    (
        "svg-group-blend-source-radial",
        DeclaredByBestEffort,
        "group-source precision",
    ),
    (
        "svg-group-blend-source-stroke",
        DeclaredByBestEffort,
        "group-source precision",
    ),
    (
        "svg-group-blend-source-subpixel-clip",
        DeclaredByBestEffort,
        "group-source precision",
    ),
    (
        "svg-group-blend-source-rotated-clip",
        DeclaredByBestEffort,
        "group-source precision",
    ),
    (
        "svg-group-blend-mode-overlay",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-darken",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-lighten",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-color-dodge",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-color-burn",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-hard-light",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-soft-light",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-difference",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-exclusion",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-hue",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-saturation",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-color",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-luminosity",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-mode-plus-lighter",
        DeclaredByBestEffort,
        "mix-blend-mode",
    ),
    (
        "svg-group-blend-filter",
        DeclaredByBestEffort,
        "image-effect composition",
    ),
    (
        "svg-group-blend-elided-filter-unit",
        DeclaredByBestEffort,
        "image-effect composition",
    ),
    (
        "svg-group-blend-elided-filter-partial",
        DeclaredByBestEffort,
        "image-effect composition",
    ),
    (
        "svg-group-blend-elided-mask-unit",
        DeclaredByBestEffort,
        "image-effect composition",
    ),
    (
        "svg-group-blend-elided-mask-partial",
        DeclaredByBestEffort,
        "image-effect composition",
    ),
    (
        "svg-group-blend-mask",
        DeclaredByBestEffort,
        "image-effect composition",
    ),
    (
        "svg-group-blend-resource-pattern-root",
        DeclaredByBestEffort,
        "mix-blend-mode/isolation",
    ),
    (
        "svg-group-blend-resource-pattern-child",
        DeclaredByBestEffort,
        "mix-blend-mode/isolation",
    ),
    (
        "svg-group-blend-resource-mask-root",
        DeclaredByBestEffort,
        "mix-blend-mode/isolation",
    ),
    (
        "svg-group-blend-resource-mask-child",
        DeclaredByBestEffort,
        "mix-blend-mode/isolation",
    ),
    (
        "svg-group-blend-resource-clippath-root",
        DeclaredByBestEffort,
        "mix-blend-mode/isolation",
    ),
    (
        "svg-group-blend-resource-clippath-child",
        DeclaredByBestEffort,
        "mix-blend-mode/isolation",
    ),
    (
        "svg-group-blend-css-animation",
        DeclaredByBestEffort,
        "animated group-composition",
    ),
    (
        "svg-group-blend-css-var-animation",
        DeclaredByBestEffort,
        "animated group-composition",
    ),
    (
        "html-group-blend-head-animation",
        DeclaredByBestEffort,
        "animated group-composition",
    ),
    ("html-group-blend-unisolated", BothRefuse, "host backdrop"),
    (
        "html-group-blend-ancestor-mix-blend-mode",
        BothRefuse,
        "host backdrop",
    ),
    (
        "html-group-blend-ancestor-isolation",
        BothRefuse,
        "host backdrop",
    ),
    (
        "svg-group-blend-pattern-root-animation",
        DeclaredByBestEffort,
        "document load",
    ),
    ("svg-clip-path-animation", DeclaredByBestEffort, "animation"),
    (
        "svg-clip-path-basic-shape",
        DeclaredByBestEffort,
        "basic-shape",
    ),
    (
        "svg-clip-path-cycle",
        DeclaredByBestEffort,
        "cyclic clip-path chain",
    ),
    ("svg-clip-path-external", DeclaredByBestEffort, "external"),
    (
        "svg-clip-path-geometry-box",
        DeclaredByBestEffort,
        "geometry-box",
    ),
    (
        "svg-clip-path-raster-strategy",
        DeclaredByBestEffort,
        "raster-mask strategy",
    ),
    ("svg-clip-path-root", BothRefuse, "root <svg>"),
    (
        "svg-clip-rule-css-property",
        DeclaredByBestEffort,
        "clip-rule",
    ),
    (
        "svg-clip-rule-raw-syntax",
        DeclaredByBestEffort,
        "clip-rule presentation attribute",
    ),
    (
        "svg-context-paint-fallback-extension",
        DeclaredByBestEffort,
        "non-standard fallback",
    ),
    // The CSS `transform` property graduated with the transform rung (its
    // fixture is now a baked cell); the family's still-refused members each
    // hold a row: the individual transform properties, the beyond-2D
    // function forms, and the origin/box knobs.
    ("svg-css-individual-rotate", DeclaredByBestEffort, "rotate"),
    ("svg-css-transform-3d", DeclaredByBestEffort, "translate3d"),
    (
        "svg-css-transform-box",
        DeclaredByBestEffort,
        "transform-box",
    ),
    (
        "svg-css-transform-origin",
        DeclaredByBestEffort,
        "transform-origin",
    ),
    (
        "svg-display-contents",
        DeclaredByBestEffort,
        "display: contents",
    ),
    (
        "svg-filter-blend-clip-precision",
        DeclaredByBestEffort,
        "filtered clip-path precision boundary",
    ),
    (
        "svg-filter-blend-transform-precision",
        DeclaredByBestEffort,
        "blend-filter transform precision boundary",
    ),
    (
        "svg-filter-color-css",
        DeclaredByBestEffort,
        "CSS color-interpolation-filters",
    ),
    (
        "svg-filter-color-matrix-source-layer-precision",
        DeclaredByBestEffort,
        "color-matrix source-layer precision boundary",
    ),
    (
        "svg-filter-color-matrix-spatial-precision",
        DeclaredByBestEffort,
        "composed-operation precision boundary",
    ),
    (
        "svg-filter-color-matrix-transform-precision",
        DeclaredByBestEffort,
        "color-matrix transform precision boundary",
    ),
    (
        "svg-filter-component-transfer-source-layer-precision",
        DeclaredByBestEffort,
        "table-filter paint-server precision boundary",
    ),
    (
        "svg-filter-component-transfer-transform-precision",
        DeclaredByBestEffort,
        "table-filter transform precision boundary",
    ),
    (
        "svg-filter-convolve-arithmetic-range",
        DeclaredByBestEffort,
        "finite native-convolution arithmetic boundary",
    ),
    (
        "svg-filter-convolve-paint-server-precision",
        DeclaredByBestEffort,
        "convolution-filter paint-server precision boundary",
    ),
    (
        "svg-filter-convolve-transform-precision",
        DeclaredByBestEffort,
        "convolution-filter transform precision boundary",
    ),
    (
        "svg-filter-color-raw-syntax",
        DeclaredByBestEffort,
        "contains a CSS comment",
    ),
    (
        "svg-filter-css-functions",
        DeclaredByBestEffort,
        "CSS filter functions",
    ),
    (
        "svg-filter-css-property",
        DeclaredByBestEffort,
        "declares filter",
    ),
    (
        "svg-filter-drop-shadow-color-precision",
        DeclaredByBestEffort,
        "native-shadow color-conversion precision boundary",
    ),
    (
        "svg-filter-drop-shadow-range",
        DeclaredByBestEffort,
        "admitted native-shadow range",
    ),
    (
        "svg-filter-drop-shadow-source-layer-precision",
        DeclaredByBestEffort,
        "native-shadow source-layer precision boundary",
    ),
    (
        "svg-filter-drop-shadow-transform-precision",
        DeclaredByBestEffort,
        "native-shadow transform precision boundary",
    ),
    (
        "svg-filter-displacement-clip-precision",
        DeclaredByBestEffort,
        "filtered clip-path precision boundary",
    ),
    (
        "svg-filter-displacement-transform-precision",
        DeclaredByBestEffort,
        "displacement-filter transform precision boundary",
    ),
    (
        "svg-filter-diffuse-composition-precision",
        DeclaredByBestEffort,
        "lighting-composition precision boundary",
    ),
    (
        "svg-filter-diffuse-transform-precision",
        DeclaredByBestEffort,
        "lighting-filter transform precision boundary",
    ),
    (
        "svg-filter-effect-stack-precision",
        DeclaredByBestEffort,
        "effect-stack precision boundary",
    ),
    ("svg-filter-external", DeclaredByBestEffort, "external"),
    (
        "svg-filter-flood-color-syntax",
        DeclaredByBestEffort,
        "outside the admitted color slice",
    ),
    (
        "svg-filter-flood-css-property",
        DeclaredByBestEffort,
        "stylesheet declares flood-color",
    ),
    (
        "svg-filter-flood-inherit",
        DeclaredByBestEffort,
        "flood-color uses inherit",
    ),
    (
        "svg-filter-flood-opacity-calc",
        DeclaredByBestEffort,
        "CSS function",
    ),
    (
        "svg-filter-flood-var",
        DeclaredByBestEffort,
        "flood-color resolves through var()",
    ),
    (
        "svg-filter-blur-sigma-precision",
        DeclaredByBestEffort,
        "small-kernel precision boundary",
    ),
    ("svg-filter-href", DeclaredByBestEffort, "href inheritance"),
    (
        "svg-filter-lighting-color-css",
        DeclaredByBestEffort,
        "CSS lighting-color",
    ),
    (
        "svg-filter-lighting-color-inherit",
        DeclaredByBestEffort,
        "lighting-color uses inherit",
    ),
    (
        "svg-filter-lighting-color-syntax",
        DeclaredByBestEffort,
        "lighting-color is outside the admitted color slice",
    ),
    (
        "svg-filter-lighting-color-var",
        DeclaredByBestEffort,
        "lighting-color resolves through var()",
    ),
    (
        "svg-filter-list",
        DeclaredByBestEffort,
        "multiple filter operations",
    ),
    (
        "svg-filter-list-quoted",
        DeclaredByBestEffort,
        "multiple filter operations",
    ),
    (
        "svg-filter-morphology-filled-ellipse-precision",
        DeclaredByBestEffort,
        "retained filled-ellipse coverage boundary",
    ),
    (
        "svg-filter-morphology-paint-server-precision",
        DeclaredByBestEffort,
        "morphology paint-server precision boundary",
    ),
    (
        "svg-filter-morphology-transform-precision",
        DeclaredByBestEffort,
        "morphology transform precision boundary",
    ),
    (
        "svg-filter-offset-blur-precision",
        DeclaredByBestEffort,
        "combines feOffset with Gaussian blur",
    ),
    (
        "svg-filter-offset-fractional-precision",
        DeclaredByBestEffort,
        "fractional displacement",
    ),
    (
        "svg-filter-offset-transform-precision",
        DeclaredByBestEffort,
        "fractional device-space displacement",
    ),
    (
        "svg-filter-pattern-source-coverage-precision",
        DeclaredByBestEffort,
        "filtered-pattern coverage precision boundary",
    ),
    (
        "svg-filter-primitive",
        DeclaredByBestEffort,
        "unsupported primitive",
    ),
    (
        "svg-filter-primitive-empty-region",
        DeclaredByBestEffort,
        "transparent graph result",
    ),
    (
        "svg-filter-region-calc",
        DeclaredByBestEffort,
        "uses calc()",
    ),
    (
        "svg-filter-region-range",
        DeclaredByBestEffort,
        "crosses the unimplemented Web used-length range",
    ),
    ("svg-filter-region-unit", DeclaredByBestEffort, "em unit"),
    ("svg-filter-region-var", DeclaredByBestEffort, "uses var()"),
    ("svg-filter-root", BothRefuse, "root <svg>"),
    (
        "svg-filter-translucent-source-composition-precision",
        DeclaredByBestEffort,
        "translucent-source composition precision boundary",
    ),
    (
        "svg-filter-turbulence-transform-precision",
        DeclaredByBestEffort,
        "procedural-filter transform precision boundary",
    ),
    (
        "svg-foreign-object",
        DeclaredByBestEffort,
        "<foreignObject>",
    ),
    (
        "svg-geometry-calc-values",
        DeclaredByBestEffort,
        "attribute cx",
    ),
    (
        "svg-geometry-css-comments",
        DeclaredByBestEffort,
        "attribute cx",
    ),
    (
        "svg-geometry-css-properties",
        DeclaredByBestEffort,
        "stylesheet declares cx",
    ),
    (
        "svg-geometry-css-wide-keywords",
        DeclaredByBestEffort,
        "attribute cx",
    ),
    (
        "svg-geometry-numeric-precision-alias",
        DeclaredByBestEffort,
        "cx numeric precision alias",
    ),
    (
        "svg-geometry-percentage-overflow",
        DeclaredByBestEffort,
        "cx resolves outside the finite frame range",
    ),
    (
        "svg-geometry-unit-values",
        DeclaredByBestEffort,
        "attribute cx",
    ),
    (
        "svg-geometry-used-range",
        DeclaredByBestEffort,
        "cx exceeds the admitted Web used-value range",
    ),
    (
        "svg-geometry-var-values",
        DeclaredByBestEffort,
        "attribute cx",
    ),
    (
        "svg-geometry-xywh-calc-values",
        DeclaredByBestEffort,
        "attribute x",
    ),
    (
        "svg-geometry-xywh-css-comments",
        DeclaredByBestEffort,
        "attribute x",
    ),
    (
        "svg-geometry-xywh-css-properties",
        DeclaredByBestEffort,
        "stylesheet declares x",
    ),
    (
        "svg-geometry-xywh-css-wide-keywords",
        DeclaredByBestEffort,
        "attribute x",
    ),
    (
        "svg-geometry-xywh-numeric-precision-alias",
        DeclaredByBestEffort,
        "x numeric precision alias",
    ),
    (
        "svg-geometry-xywh-percentage-overflow",
        DeclaredByBestEffort,
        "x resolves outside the finite frame range",
    ),
    (
        "svg-geometry-xywh-rect-auto",
        DeclaredByBestEffort,
        "attribute width",
    ),
    (
        "svg-geometry-xywh-unit-values",
        DeclaredByBestEffort,
        "attribute x",
    ),
    (
        "svg-geometry-xywh-used-range",
        DeclaredByBestEffort,
        "x exceeds the admitted Web used-value range",
    ),
    (
        "svg-geometry-xywh-var-values",
        DeclaredByBestEffort,
        "attribute x",
    ),
    (
        "svg-radial-start-fx-decimal-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fx-percentage-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fx-midpoint-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fx-css-comments",
        DeclaredByBestEffort,
        "CSS comment",
    ),
    (
        "svg-radial-start-fx-used-range",
        DeclaredByBestEffort,
        "admitted Web used-value range",
    ),
    (
        "svg-radial-start-fx-units",
        DeclaredByBestEffort,
        "unit whose basis",
    ),
    (
        "svg-radial-start-fx-math",
        DeclaredByBestEffort,
        "uses calc()",
    ),
    (
        "svg-radial-start-fx-var",
        DeclaredByBestEffort,
        "uses var()",
    ),
    (
        "svg-radial-start-fx-css-wide",
        DeclaredByBestEffort,
        "CSS-wide value",
    ),
    (
        "svg-radial-start-fy-decimal-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fy-percentage-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fy-midpoint-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fy-css-comments",
        DeclaredByBestEffort,
        "CSS comment",
    ),
    (
        "svg-radial-start-fy-used-range",
        DeclaredByBestEffort,
        "admitted Web used-value range",
    ),
    (
        "svg-radial-start-fy-units",
        DeclaredByBestEffort,
        "unit whose basis",
    ),
    (
        "svg-radial-start-fy-math",
        DeclaredByBestEffort,
        "uses calc()",
    ),
    (
        "svg-radial-start-fy-var",
        DeclaredByBestEffort,
        "uses var()",
    ),
    (
        "svg-radial-start-fy-css-wide",
        DeclaredByBestEffort,
        "CSS-wide value",
    ),
    (
        "svg-radial-start-fr-decimal-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fr-percentage-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fr-midpoint-precision",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-radial-start-fr-css-comments",
        DeclaredByBestEffort,
        "CSS comment",
    ),
    (
        "svg-radial-start-fr-used-range",
        DeclaredByBestEffort,
        "admitted Web used-value range",
    ),
    (
        "svg-radial-start-fr-units",
        DeclaredByBestEffort,
        "unit whose basis",
    ),
    (
        "svg-radial-start-fr-math",
        DeclaredByBestEffort,
        "uses calc()",
    ),
    (
        "svg-radial-start-fr-var",
        DeclaredByBestEffort,
        "uses var()",
    ),
    (
        "svg-radial-start-fr-css-wide",
        DeclaredByBestEffort,
        "CSS-wide value",
    ),
    ("svg-gradient-linearrgb", DeclaredByBestEffort, "linearRGB"),
    // Sheet-level: the pinned cascade cannot represent stop-color, so the
    // declaration is named against the sheet and the gradient renders with
    // its attribute colors — a declared divergence (Chromium honors the
    // sheet).
    (
        "svg-gradient-degenerate-precision",
        DeclaredByBestEffort,
        "a degenerate paint server",
    ),
    (
        "svg-gradient-stop-css",
        DeclaredByBestEffort,
        "declares stop-color",
    ),
    (
        "svg-gradient-stop-function",
        DeclaredByBestEffort,
        "cannot evaluate without a computation context",
    ),
    (
        "svg-gradient-stop-inherit",
        DeclaredByBestEffort,
        "is inherit, which needs a cascaded longhand",
    ),
    (
        "svg-gradient-stop-nonlegacy-color",
        DeclaredByBestEffort,
        "non-legacy sRGB colour",
    ),
    (
        "svg-gradient-stop-style-attr",
        DeclaredByBestEffort,
        "stop-color",
    ),
    (
        "svg-gradient-stop-var",
        DeclaredByBestEffort,
        "resolves through var()",
    ),
    (
        "svg-gradient-unit-basis",
        DeclaredByBestEffort,
        "unit whose basis",
    ),
    (
        "svg-gradient-userspace-zero-area",
        DeclaredByBestEffort,
        "zero-area geometry",
    ),
    ("svg-image", DeclaredByBestEffort, "<image>"),
    (
        "svg-line-gradient-coordinates-calc-values",
        DeclaredByBestEffort,
        "attribute x1",
    ),
    (
        "svg-line-gradient-coordinates-css-comments",
        DeclaredByBestEffort,
        "attribute x1",
    ),
    (
        "svg-line-gradient-coordinates-css-wide-keywords",
        DeclaredByBestEffort,
        "attribute x1",
    ),
    (
        "svg-line-gradient-coordinates-numeric-precision-alias",
        DeclaredByBestEffort,
        "x1 numeric precision alias",
    ),
    (
        "svg-line-gradient-coordinates-percentage-overflow",
        DeclaredByBestEffort,
        "x1 resolves outside the finite frame range",
    ),
    (
        "svg-line-gradient-coordinates-unit-values",
        DeclaredByBestEffort,
        "attribute x1",
    ),
    (
        "svg-line-gradient-coordinates-used-range",
        DeclaredByBestEffort,
        "x1 exceeds the admitted Web used-value range",
    ),
    (
        "svg-line-gradient-coordinates-var-values",
        DeclaredByBestEffort,
        "attribute x1",
    ),
    (
        "svg-marker-author-stylesheet",
        DeclaredByBestEffort,
        "resource-side selector attribution",
    ),
    ("svg-marker-external", DeclaredByBestEffort, "external"),
    (
        "svg-marker-height-var",
        DeclaredByBestEffort,
        "markerHeight uses var()",
    ),
    (
        "svg-marker-orient-var",
        DeclaredByBestEffort,
        "orient uses CSS math or var()",
    ),
    (
        "svg-marker-overflow",
        DeclaredByBestEffort,
        "authored overflow",
    ),
    (
        "svg-marker-refx-unit",
        DeclaredByBestEffort,
        "refX uses em units",
    ),
    (
        "svg-marker-refy-css-wide",
        DeclaredByBestEffort,
        "refY uses the CSS-wide value initial",
    ),
    (
        "svg-marker-root-effect",
        DeclaredByBestEffort,
        "effect on the <marker>",
    ),
    (
        "svg-marker-root-opacity",
        DeclaredByBestEffort,
        "opacity on the <marker>",
    ),
    (
        "svg-marker-root-rendering-style",
        DeclaredByBestEffort,
        "resource-root rendering declaration",
    ),
    (
        "svg-marker-root-transform",
        DeclaredByBestEffort,
        "transform on the <marker>",
    ),
    (
        "svg-marker-source-animation",
        DeclaredByBestEffort,
        "animation inside",
    ),
    (
        "svg-marker-source-gradient",
        DeclaredByBestEffort,
        "paint server",
    ),
    (
        "svg-marker-source-nested",
        DeclaredByBestEffort,
        "nested marker source",
    ),
    (
        "svg-marker-source-opacity",
        DeclaredByBestEffort,
        "opacity, clip, mask, or filter scope",
    ),
    ("svg-marker-source-text", DeclaredByBestEffort, "a <text>"),
    ("svg-marker-source-use", DeclaredByBestEffort, "a <use>"),
    (
        "svg-marker-source-viewport",
        DeclaredByBestEffort,
        "nested <svg> viewport inside a used marker source",
    ),
    (
        "svg-marker-width-calc",
        DeclaredByBestEffort,
        "markerWidth uses calc()",
    ),
    (
        "svg-mask-css-properties",
        DeclaredByBestEffort,
        "declares mask-image",
    ),
    (
        "svg-mask-cycle",
        DeclaredByBestEffort,
        "cyclic nested mask chain",
    ),
    ("svg-mask-external", DeclaredByBestEffort, "external"),
    (
        "svg-mask-full-shorthand",
        DeclaredByBestEffort,
        "full shorthand",
    ),
    (
        "svg-mask-region-calc",
        DeclaredByBestEffort,
        "mask region x uses calc()",
    ),
    (
        "svg-mask-region-unit",
        DeclaredByBestEffort,
        "mask region x uses the em unit",
    ),
    (
        "svg-mask-region-used-range",
        DeclaredByBestEffort,
        "mask region x crosses the unimplemented Web used-length range",
    ),
    (
        "svg-mask-region-var",
        DeclaredByBestEffort,
        "mask region x uses var()",
    ),
    (
        "svg-mask-resource-style-inheritance",
        DeclaredByBestEffort,
        "source-side cascade effect is not represented",
    ),
    (
        "svg-mask-source-viewport",
        DeclaredByBestEffort,
        "nested <svg> viewport inside a mask source",
    ),
    ("svg-mask-root", BothRefuse, "root <svg>"),
    (
        "svg-mask-transform-precision",
        DeclaredByBestEffort,
        "translation/positive-downscale precision envelope",
    ),
    ("svg-mask-type-css", DeclaredByBestEffort, "CSS mask-type"),
    (
        "svg-mask-type-inherit",
        DeclaredByBestEffort,
        "mask-type presentation attribute uses inherit",
    ),
    (
        "svg-mask-type-var",
        DeclaredByBestEffort,
        "mask-type presentation attribute uses var()",
    ),
    (
        "svg-mask-var",
        DeclaredByBestEffort,
        "mask presentation attribute uses var()",
    ),
    (
        "svg-path-css-d-property",
        DeclaredByBestEffort,
        "declares d",
    ),
    (
        "svg-paint-order-attribute-attr",
        DeclaredByBestEffort,
        "paint-order presentation attribute uses attr()",
    ),
    (
        "svg-paint-order-attribute-env",
        DeclaredByBestEffort,
        "paint-order presentation attribute uses env()",
    ),
    (
        "svg-paint-order-attribute-if",
        DeclaredByBestEffort,
        "paint-order presentation attribute uses if()",
    ),
    (
        "svg-paint-order-attribute-var",
        DeclaredByBestEffort,
        "paint-order presentation attribute uses var()",
    ),
    (
        "svg-paint-order-css-property",
        DeclaredByBestEffort,
        "paint-order",
    ),
    (
        "svg-pattern-affine-precision",
        DeclaredByBestEffort,
        "picture-shader affine precision boundary",
    ),
    (
        "svg-pattern-css-transform-percentage",
        DeclaredByBestEffort,
        "pattern transform percentage has no proved reference-box basis",
    ),
    (
        "svg-pattern-external",
        DeclaredByBestEffort,
        "external template",
    ),
    (
        "svg-pattern-length-calc",
        DeclaredByBestEffort,
        "pattern width uses a CSS function",
    ),
    (
        "svg-pattern-length-css-comments",
        DeclaredByBestEffort,
        "pattern width contains a CSS comment",
    ),
    (
        "svg-pattern-length-css-wide",
        DeclaredByBestEffort,
        "pattern width uses the CSS-wide value",
    ),
    (
        "svg-pattern-length-unit",
        DeclaredByBestEffort,
        "length unit whose basis this slice does not consume",
    ),
    (
        "svg-pattern-length-used-range",
        DeclaredByBestEffort,
        "pattern x exceeds the admitted Web used-value range",
    ),
    (
        "svg-pattern-length-var",
        DeclaredByBestEffort,
        "pattern width resolves through var()",
    ),
    (
        "svg-pattern-nested-composition-precision",
        DeclaredByBestEffort,
        "picture-shader composition precision boundary",
    ),
    (
        "svg-pattern-nesting-too-deep",
        DeclaredByBestEffort,
        "nested pattern paint chain exceeds the resolved 8-program limit",
    ),
    (
        "svg-pattern-number-precision-alias",
        DeclaredByBestEffort,
        "numeric precision alias",
    ),
    (
        "svg-pattern-source-clip-precision",
        DeclaredByBestEffort,
        "picture-shader source-effect precision boundary",
    ),
    (
        "svg-pattern-source-coverage-precision",
        DeclaredByBestEffort,
        "picture-shader source-coverage precision boundary",
    ),
    (
        "svg-pattern-source-effect-precision",
        DeclaredByBestEffort,
        "picture-shader source-effect precision boundary",
    ),
    (
        "svg-pattern-source-unsupported",
        DeclaredByBestEffort,
        "source cannot compile completely",
    ),
    (
        "svg-pattern-source-viewport",
        DeclaredByBestEffort,
        "nested <svg> viewport outside the admitted pattern-source program",
    ),
    (
        "svg-pattern-tile-phase-precision",
        DeclaredByBestEffort,
        "picture-shader phase precision boundary",
    ),
    (
        "svg-pattern-tile-sampling-precision",
        DeclaredByBestEffort,
        "picture-shader sampling precision boundary",
    ),
    (
        "svg-pattern-transform-none-provenance",
        DeclaredByBestEffort,
        "transform:none on a derived pattern",
    ),
    (
        "svg-preserve-aspect-ratio-case-folded",
        BothRefuse,
        "preserveAspectRatio",
    ),
    (
        "svg-preserve-aspect-ratio-defer",
        BothRefuse,
        "preserveAspectRatio",
    ),
    (
        "svg-preserve-aspect-ratio-invalid-align",
        BothRefuse,
        "preserveAspectRatio",
    ),
    (
        "svg-smil-animate-transform",
        DeclaredByBestEffort,
        "animation element <animateTransform>",
    ),
    (
        "svg-smil-number-precision-alias",
        DeclaredByBestEffort,
        "source number loses Chromium used-value provenance",
    ),
    (
        "svg-smil-number-source-syntax",
        DeclaredByBestEffort,
        "not a unitless SVG number",
    ),
    ("svg-smil-retarget-href", BothRefuse, "href"),
    (
        "svg-smil-set-load-active",
        DeclaredByBestEffort,
        "animation element <set>",
    ),
    (
        "svg-stroke-dasharray-escape",
        DeclaredByBestEffort,
        "CSS escape",
    ),
    (
        "svg-stroke-dasharray-font-basis",
        DeclaredByBestEffort,
        "font-size",
    ),
    (
        "svg-stroke-dasharray-sheet-unit",
        DeclaredByBestEffort,
        "stroke-dasharray in",
    ),
    ("svg-stroke-dasharray-var", DeclaredByBestEffort, "var()"),
    (
        "svg-stroke-dashoffset-escape",
        DeclaredByBestEffort,
        "escape",
    ),
    (
        "svg-stroke-dashoffset-font-basis",
        DeclaredByBestEffort,
        "font-size",
    ),
    (
        "svg-stroke-dashoffset-percentage-precision-alias",
        DeclaredByBestEffort,
        "stroke-dashoffset percentage precision alias",
    ),
    (
        "svg-stroke-dashoffset-sheet-unit",
        DeclaredByBestEffort,
        "stroke-dashoffset in",
    ),
    ("svg-stroke-dashoffset-var", DeclaredByBestEffort, "var()"),
    (
        "svg-stroke-sheet-unit-width",
        DeclaredByBestEffort,
        "stroke-width in",
    ),
    (
        "svg-stroke-width-calc-mixed",
        DeclaredByBestEffort,
        "mixing lengths and percentages",
    ),
    (
        "svg-stroke-width-font-basis",
        DeclaredByBestEffort,
        "font-size",
    ),
    (
        "svg-stroke-width-percentage-precision-alias",
        DeclaredByBestEffort,
        "stroke-width percentage precision alias",
    ),
    ("svg-stroke-width-var", DeclaredByBestEffort, "var()"),
    ("svg-switch", DeclaredByBestEffort, "<switch>"),
    // The text rung's residue: `<text>` itself graduated (its fixtures are
    // baked cells in `fixtures/web-first/text/`), and what remains refused
    // holds a row. The hermetic default is the load-bearing one — a run
    // whose ordered request cannot resolve in the declared font environment
    // refuses by name rather than reaching for an ambient face, so there is
    // no tofu and no machine-local pixel anywhere on this path.
    (
        "svg-text-anchor-inherited",
        DeclaredByBestEffort,
        "text-anchor",
    ),
    (
        "svg-text-cluster-mapping",
        DeclaredByBestEffort,
        "shaping cluster mapping",
    ),
    (
        "svg-text-combining-malformed",
        DeclaredByBestEffort,
        "sole admitted mark",
    ),
    (
        "svg-text-combining-missing-glyph",
        DeclaredByBestEffort,
        "no declared face can shape the complete cluster",
    ),
    (
        "svg-text-combining-unlisted-mark",
        DeclaredByBestEffort,
        "outside textlayout-v8's admitted",
    ),
    (
        "svg-text-css-layout",
        DeclaredByBestEffort,
        "letter-spacing",
    ),
    (
        "svg-text-face-descriptor-fractional-weight",
        DeclaredByBestEffort,
        "font-weight source",
    ),
    (
        "svg-text-face-descriptor-oblique",
        DeclaredByBestEffort,
        "font-style source",
    ),
    (
        "svg-text-face-descriptor-source-precision",
        DeclaredByBestEffort,
        "source-precision boundary",
    ),
    (
        "svg-text-face-synthesis-required",
        DeclaredByBestEffort,
        "requires unsupported synthetic",
    ),
    (
        "svg-text-family-ambiguous",
        DeclaredByBestEffort,
        "matches 2 declared resources",
    ),
    (
        "svg-text-family-generic",
        DeclaredByBestEffort,
        "generic font family \"serif\" at candidate 1 has no declared mapping",
    ),
    ("svg-text-final-ctm", DeclaredByBestEffort, "text final CTM"),
    (
        "svg-text-font-shorthand",
        DeclaredByBestEffort,
        "text layout property font",
    ),
    (
        "svg-text-font-size-basis",
        DeclaredByBestEffort,
        "font-size basis",
    ),
    (
        "svg-text-font-size-comment-string",
        DeclaredByBestEffort,
        "quoted text and CSS comment delimiters",
    ),
    (
        "svg-text-font-size-escape",
        DeclaredByBestEffort,
        "CSS escape",
    ),
    (
        "svg-text-font-size-source",
        DeclaredByBestEffort,
        "Stylo font-size quantization",
    ),
    ("svg-text-font-size-var", DeclaredByBestEffort, "var()"),
    (
        "svg-text-geometry-grid",
        DeclaredByBestEffort,
        "SVG text query grid",
    ),
    (
        "svg-text-undeclared-font",
        DeclaredByBestEffort,
        "no requested font family is in the declared environment",
    ),
    (
        "svg-text-tspan-nested",
        DeclaredByBestEffort,
        "nested <tspan>",
    ),
    (
        "svg-text-tspan-paint-boundary",
        DeclaredByBestEffort,
        "opacity must remain 1",
    ),
    (
        "svg-text-tspan-position-combining",
        DeclaredByBestEffort,
        "absolute <tspan> positioning at combining mark",
    ),
    (
        "svg-text-tspan-position-value-grammar",
        DeclaredByBestEffort,
        "complete unitless SVG-number-list grammar",
    ),
    (
        "svg-text-tspan-position-whitespace",
        DeclaredByBestEffort,
        "canonical collapsed-space form",
    ),
    (
        "svg-text-tspan-positioning",
        DeclaredByBestEffort,
        "attribute rotate",
    ),
    (
        "svg-text-tspan-shaping-style",
        DeclaredByBestEffort,
        "parent run resolves",
    ),
    // The use/defs rung's residue: `<use>` itself graduated (its fixture
    // is a baked cell), and the named refusals that remain each hold a row.
    (
        "svg-use-authored-children",
        DeclaredByBestEffort,
        "authored element children",
    ),
    (
        "svg-use-external",
        DeclaredByBestEffort,
        "same-document fragment",
    ),
    ("svg-use-stylesheet", DeclaredByBestEffort, "author CSS"),
    (
        "svg-use-svg-viewport",
        DeclaredByBestEffort,
        "instance-sized viewport",
    ),
    (
        "svg-use-symbol",
        DeclaredByBestEffort,
        "unsupported element <symbol>",
    ),
    (
        "svg-vector-effect-attribute-attr",
        DeclaredByBestEffort,
        "vector-effect presentation attribute uses attr()",
    ),
    (
        "svg-vector-effect-attribute-env",
        DeclaredByBestEffort,
        "vector-effect presentation attribute uses env()",
    ),
    (
        "svg-vector-effect-attribute-if",
        DeclaredByBestEffort,
        "vector-effect presentation attribute uses if()",
    ),
    (
        "svg-vector-effect-attribute-var",
        DeclaredByBestEffort,
        "vector-effect presentation attribute uses var()",
    ),
    (
        "svg-vector-effect-css-property",
        DeclaredByBestEffort,
        "vector-effect",
    ),
    ("svg-viewbox-invalid-token", BothRefuse, "viewBox"),
    ("svg-viewbox-repeated-comma", BothRefuse, "viewBox"),
    ("svg-viewbox-trailing-comma", BothRefuse, "viewBox"),
    ("svg-width-percentage", BothRefuse, "percentage width"),
];

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/web-first/unsupported")
}

#[test]
fn the_corpus_on_disk_is_exactly_the_declared_one() {
    let disk: BTreeSet<String> = fs::read_dir(corpus_root())
        .expect("read the unsupported corpus")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".svg") || name.ends_with(".html"))
        .map(|name| {
            Path::new(&name)
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let declared: BTreeSet<String> = CORPUS.iter().map(|(id, _, _)| (*id).to_string()).collect();

    assert_eq!(
        disk, declared,
        "a fixture in unsupported/ is undeclared, or a declared one is missing from disk"
    );
}

#[test]
fn every_unsupported_fixture_departs_by_name_in_both_admissions() {
    for (id, departure, named) in CORPUS {
        let strict = unsupported_fixture::compile(&corpus_root(), id, false)
            .err()
            .unwrap_or_else(|| panic!("{id}: strict must refuse an unsupported fixture"));
        assert!(
            strict.to_string().contains(named),
            "{id}: the strict refusal must name {named:?}; got {strict}"
        );

        match departure {
            BothRefuse => {
                let best = unsupported_fixture::compile(&corpus_root(), id, true)
                    .err()
                    .unwrap_or_else(|| {
                        panic!("{id}: a document-level contract refuses in both admissions")
                    });
                assert!(
                    best.to_string().contains(named),
                    "{id}: the best-effort refusal must name {named:?}; got {best}"
                );
            }
            DeclaredByBestEffort => {
                let best = unsupported_fixture::compile(&corpus_root(), id, true)
                    .unwrap_or_else(|error| panic!("{id}: best-effort compiles: {error}"));
                let declared: Vec<&websem::Degradation> = best
                    .degradations()
                    .iter()
                    .filter(|d| d.action() != DegradationAction::SamplesAsBase)
                    .collect();
                assert!(
                    !declared.is_empty(),
                    "{id}: best-effort rendered it with nothing declared — a silent hole"
                );
                assert!(
                    declared.iter().any(|d| d.reason().contains(named)),
                    "{id}: a declaration must name {named:?}; got {declared:?}"
                );
                assert!(
                    declared.iter().all(|d| !d.path().is_empty()),
                    "{id}: every declaration carries a structural path"
                );
                if id.starts_with("svg-group-blend-linear-extent-") {
                    let path = if id.ends_with("-viewport") {
                        "svg/svg[1]/g[1]"
                    } else {
                        "svg/g[1]"
                    };
                    assert!(
                        declared
                            .iter()
                            .any(|d| d.path() == path && d.reason().contains(named)),
                        "{id}: source-extent refusal must stay at {path}: {declared:?}"
                    );
                }
            }
        }
    }
}
