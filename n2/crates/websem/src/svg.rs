//! The SVG semantic compiler — the shared machinery both grammar entries use.
//!
//! One namespace-aware document (`csscascade::DemoDom`) and one browser-grade
//! cascade (`csscascade::CascadeDriver`, Stylo) resolve the source. Two
//! grammar entries reach that shared machinery: inline SVG inside an HTML
//! document (html5ever, compiled in place from the one document) and
//! conforming standalone SVG/XML (xml5ever in csscascade — namespace-aware,
//! case-preserving, recorded recoveries refused). This compiler then reads
//! *resolved* facts — geometry from presentation attributes, paint as typed
//! computed SVG values from the one cascade — and emits the source-neutral
//! [`rframe::Frame`]. It never touches the legacy SVG-only matcher, never
//! serializes-and-reparses inline SVG, and never paints.
//!
//! The admitted surface is a slice, and it is enumerated rather than implied.
//! Shapes: `<rect>`, `<circle>`, `<ellipse>`, `<path>`, `<line>`, `<polygon>`
//! and `<polyline>`, each with a solid or gradient `fill` and `stroke`
//! (`stroke-width`, `-linecap`, `-linejoin`, `-miterlimit`, and `fill-rule`
//! on a path). Containers: `<g>`, `<a>`, `<use>`/`<defs>`, direct non-root
//! `<svg>` viewports, and the whole `transform` grammar, flattened into
//! per-node affines and ordinary resolved scopes rather than represented —
//! except element `opacity` (the group-scope rung), which
//! resolves on a lone opacity pass as either a solid-paint fold or a post-paint alpha
//! factor, and otherwise emits a real [`rframe::Scope`] by the measured rule.
//! Root sizing follows SVG2 §8.2: explicit
//! `width`/`height` win; a missing dimension is `auto` and resolves to 100%
//! of the host-established [`InitialViewport`] (standalone entry only — the
//! inline HTML entry refuses until CSS replaced-element sizing is
//! implemented); `viewBox` maps user units into the viewport under the full
//! `preserveAspectRatio` grammar. A direct non-root `<svg>` resolves its own
//! placement, mapping, nearest percentage bases, and computed overflow clip
//! entirely on the producer side; no viewport object crosses `rframe`. Time:
//! one retained exact-time
//! `<animate attributeName="x">` on a top-level `<rect>`.
//!
//! Everything outside that list departs by name. [`CompileError`] makes the
//! static rejections explicit and [`crate::AnimationError`] closes the sampled
//! standalone dynamic inventory. Inline HTML remains Base-only until its
//! document-wide inventory is closed. This is a bounded slice with a stated
//! edge, not an exhaustive SVG-surface validator and not a capability claim.
//!
//! Two admission modes share this one compiler. Strict refuses on the first
//! beyond-slice construct — the dev harness. Best-effort (the product
//! default at the CLI) compiles the admitted subset and declares every
//! beyond-slice construct as a [`Degradation`]: subtree constructs are
//! skipped by name, a blocked dynamic surface resolves sample requests to
//! the Base view. Neither mode ever guesses pixels, and document-level
//! contracts (well-formed XML, the script-free standalone parse, the `svg`
//! root, the outer viewport sizing/mapping, the root patrols) refuse
//! identically in both.
//!
//! The admitted surface is patrolled per attribute and per cascaded
//! property, not just per element: known rendering-relevant SVG attributes
//! the slice does not consume refuse or skip by name
//! (`RENDERING_ATTRIBUTES_NOT_CONSUMED`), while attributes outside the
//! SVG rendering vocabulary stay ignored exactly as Chromium ignores them;
//! the cascaded surface is patrolled for enumerated unconsumed values such as
//! `display: contents`, beside the consumed reads — typed
//! `fill`/`fill-opacity`, the stroke family (including resolved dash patterns
//! and their authored-unit/provenance patrols), the visibility
//! rung's `display: none`/`visibility` disposition, and the group-scope
//! rung's `opacity`. Cascaded properties beyond that
//! enumeration remain a **named open boundary** of the slice — not a
//! coverage claim.
//!
//! ## Where things are
//!
//! This file is large because the compiler is one algorithm, not six: a rung
//! that admits a construct touches the error type, a patrol table, a shape
//! compiler and a paint read together, and splitting those apart would scatter
//! every future rung's diff. So the map is prose rather than directories:
//!
//! | region | what lives there |
//! | --- | --- |
//! | entries and session | `SourceEntry`, `CompileMode`, [`SvgFrameSource`], the two `compile_*` functions, the child walk |
//! | departures | [`CompileError`], [`Degradation`], and every `patrol_*` — the attribute tables, the cascaded-property reads, the stylesheet scans, the unit patrol |
//! | shapes | `compile_rect`/`_circle`/`_ellipse`/`_path`/`_line` and `shape_node` |
//! | paint | `resolve_fill`, `resolve_stroke`, `resolve_fill_rule`, and the admitted colour and paint-server surface |
//! | viewport | [`InitialViewport`], root/nested `viewBox`, nearest percentage bases, the `preserveAspectRatio` grammar and viewport mappings |
//!
//! Two conversions *are* separate files, because they are value-in/value-out
//! and owe the compiler nothing: `svg_path` for the `d` grammar and
//! `svg_transform` for the computed `transform` operation list (the
//! *attribute* grammar lives in csscascade, which rewrites it into the one
//! CSS property at presentation-hint level).
//!
//! ## SVG paint boundary
//! Paint is consumed from the one Stylo cascade as typed values:
//! `resolve_fill` reads the computed SVG `fill` longhand, which
//! presentation hints (admitted set: `fill`), stylesheet rules, and inline
//! style attributes all feed with SVG2 precedence — csscascade owns every
//! ingress. `currentColor` resolves against the cascaded `color`; invalid
//! authored values fall back exactly as invalid CSS declarations. The
//! admitted value surface is sRGB solid colors, opaque or translucent —
//! the colour's alpha, the paint-level opacity (`fill-opacity`,
//! `stroke-opacity`), and a direct-solid element `opacity` multiply in float
//! and quantize once. A valid paint server instead keeps element opacity as a
//! post-paint factor. The Chromium-baked primitive suite gates both routes
//! pixel-exactly — plus same-document linear and radial gradient paint
//! servers (the gradient rung), bounded same-document repeating vector
//! patterns, and standard `context-fill` / `context-stroke` relationships
//! under expanded `<use>` instances. Context relationships resolve completely
//! here — including recursive selection, currentColor and gradient reference
//! spaces — and never cross `rframe`. Unsupported pattern composition and
//! precision branches refuse by their own stable names. Other paint gaps also
//! refuse explicitly, including Stylo's non-standard context-paint fallback
//! extension, context-valued opacities, and non-sRGB color spaces.
//!
//! ## Document lifetime
//! Each retained source owns one [`csscascade::adapter::DocumentSession`].
//! Stylo handles are tied to that session, so independent documents can
//! remain live and resolve colliding arena-local node identifiers without
//! ambient state. Every frame request — Base at construction, each
//! Sample(time) afterward — compiles the same retained document through the
//! same compiler; a request differs only in the effective-value view its
//! attribute reads resolve through.

use std::collections::HashMap;

use csscascade::adapter::{DocumentSession, HtmlElement};
use csscascade::cascade::CascadeDriver;
use csscascade::dom::{DemoDom, DemoNodeData, NodeId};

use style::color::{AbsoluteColor, ColorSpace};
use style::computed_values::isolation::T as StyloIsolation;
use style::computed_values::mix_blend_mode::T as StyloBlend;
use style::computed_values::stroke_linecap::T as StyloLinecap;
use style::computed_values::stroke_linejoin::T as StyloLinejoin;
use style::computed_values::visibility::T as Visibility;
use style::dom::TElement;

use crate::svg_paint_server::{
    ClassifiedServer, GradientBases, PaintServers, ParsedColorAttribute, ResolvedPaintServer,
    parse_color_attribute,
};
use crate::svg_transform::{TransformRefusal, computed_transform_to_affine};
use style::properties::ComputedValues;
use style::thread_state::{self, ThreadState};
use style::values::computed::font::{
    FontStretch as StyloFontStretch, FontStyle as StyloFontStyle, GenericFontFamily,
    SingleFontFamily,
};
use style::values::computed::{Length, SVGOpacity, SVGPaint, Size};
use style::values::generics::basic_shape::FillRule as StyloFillRule;
use style::values::generics::svg::{SVGLength, SVGPaintKind, SVGStrokeDashArray};
use style::values::specified::box_::Overflow as StyloOverflow;

use cg::{CGColor, CGColor32F};
use math2::Rectangle;
use math2::transform::AffineTransform;
use rframe::{
    ClipGeometry, ClipLayer, ClipPath, FillRule, Filter, FilterBlend, FilterChannelTables,
    FilterColorSpace, FilterComposite, FilterConvolveEdgeMode, FilterDisplacementChannel,
    FilterInput, FilterLightSource, FilterMorphology, FilterNode, FilterPrimitive, FilterProgram,
    FilterTurbulenceKind, Frame, FrameItem, FrameItems, FrameItemsError, FrameNode, Geometry,
    Identity, MAX_FILTER_CONVOLVE_KERNEL_VALUES, Mask, MaskMode, PaintAlphaFactor, PaintStack,
    PathData, PatternPaint, Provenance, Scope, ScopeBlend, ScopeBlendMode, ScopeEffect,
    ScopeOpacity, Stroke, StrokeCap, StrokeDash, StrokeDashIntervals, StrokeDashIntervalsError,
    StrokeJoin, StrokeSpace, VisualRef,
};
use std::sync::Arc;

use crate::effective_values::EffectiveValues;
use crate::svg_animation::{AnimationError, AnimationInventory, is_animation_element};

/// Which grammar entry retained the source.
///
/// The entry selects the parser and the closed dynamic-inventory scope; both
/// entries produce the same semantic document shape and compile through the
/// same SVG compiler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceEntry {
    /// Conforming standalone SVG/XML through csscascade's namespace-aware,
    /// case-preserving XML grammar. Recorded XML5 recoveries are refused.
    StandaloneSvg,
    /// Inline SVG inside an HTML document (html5ever; the HTML document's
    /// own leniency rules apply).
    InlineHtml,
}

/// How beyond-slice constructs are handled: refused (the dev harness) or
/// declared and degraded (the product default).
///
/// Document-level contracts are identical in both modes: no `<svg>` root,
/// malformed standalone XML, and the outer viewport sizing/mapping checks
/// refuse either way — best-effort degrades subtree content, it never
/// invents the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompileMode {
    /// Refuse on the first beyond-slice construct.
    Strict,
    /// Compile the admitted subset; record every beyond-slice construct as a
    /// [`Degradation`] — dropped or resolved to Base, never guessed pixels.
    BestEffort,
}

/// How the best-effort mode handles one beyond-slice construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradationAction {
    /// The element (and its subtree) was left out of the frame entirely.
    Skipped,
    /// A standing policy, not a past event: every sample request of this
    /// source resolves to the Base view, because the declared construct is
    /// outside the closed sampling inventory. Present from construction
    /// even if the consumer only ever requests Base — a Base request is not
    /// degraded by it.
    SamplesAsBase,
    /// The element rendered, but a declaration that would have changed its
    /// pixels was not honored as authored — the cascade cannot represent it,
    /// or represents it but resolves it against a basis this build lacks —
    /// and it is not attributable to one element without selector matching.
    /// Nothing was left out of the frame, so this is neither [`Self::Skipped`]
    /// nor a sampling policy.
    DeclarationIgnored,
}

/// One declared best-effort degradation: a construct the strict admission
/// would refuse — at compile time for subtree constructs ([`Skipped`]), at
/// sample time for the dynamic surface ([`SamplesAsBase`]) — handled by
/// dropping it or resolving it to Base instead, with the construct named,
/// never silently.
///
/// The set is a property of the retained source, fixed at construction: Base
/// and every Sample request share it. `path` follows the same stable
/// structural convention as [`crate::AnimationError`] (e.g. `svg/circle[1]`);
/// it is not an XML line or column.
///
/// Order is by *contract level*, then document order within a level:
/// document-level findings (a stylesheet the cascade cannot represent) come
/// first because they are established before the element walk, then the
/// walk's skips in document order, then the sampling policy entries.
///
/// [`Skipped`]: DegradationAction::Skipped
/// [`SamplesAsBase`]: DegradationAction::SamplesAsBase
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Degradation {
    path: String,
    action: DegradationAction,
    reason: String,
}

impl Degradation {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub const fn action(&self) -> DegradationAction {
        self.action
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl std::fmt::Display for Degradation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.action {
            DegradationAction::Skipped => {
                write!(formatter, "skipped {}: {}", self.path, self.reason)
            }
            DegradationAction::SamplesAsBase => {
                write!(
                    formatter,
                    "samples as base ({}): {}",
                    self.path, self.reason
                )
            }
            DegradationAction::DeclarationIgnored => {
                write!(
                    formatter,
                    "declaration ignored at {}: {}",
                    self.path, self.reason
                )
            }
        }
    }
}

/// The initial viewport (SVG2 §8.2) the embedding environment establishes
/// for a standalone SVG document — the n0 host's requested raster size, the
/// oracle harness's declared fixture dimensions. A missing root
/// `width`/`height` is `auto`, and `auto` resolves to 100% of this viewport,
/// exactly as Chromium sizes a standalone SVG document to its window
/// (Blink: `core/layout/svg/layout_svg_root.cc`). Authored dimensions always
/// win over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InitialViewport {
    width: f32,
    height: f32,
}

impl InitialViewport {
    /// The host contract requires finite, strictly positive dimensions —
    /// hosts validate their own size input (the CLI parses `WxH` as positive
    /// integers) before establishing a viewport, so a violation is a host
    /// bug, not a document refusal.
    ///
    /// # Panics
    /// If either dimension is non-finite or not strictly positive.
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        assert!(
            width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0,
            "initial viewport must be finite and strictly positive, got {width}x{height}"
        );
        Self { width, height }
    }

    #[must_use]
    pub const fn width(self) -> f32 {
        self.width
    }

    #[must_use]
    pub const fn height(self) -> f32 {
        self.height
    }
}

/// An explicit failure in the proving shell's enumerated grammar checks.
///
/// This list is not yet exhaustive over SVG attributes or computed style; the
/// closed primitive suite defines the shell's positive coverage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    /// No `<svg>` element was found in the document. For the standalone
    /// entry this includes a root element outside the SVG namespace or with
    /// a local name other than exactly `svg` — XML is case-sensitive and
    /// namespaces come from authored `xmlns` declarations.
    NoSvgRoot,
    /// The standalone source is not well-formed XML: the XML5 grammar
    /// recorded a recovery, and recovered-from input is refused rather than
    /// silently accepted. (Recovery classes XML5 deliberately leaves
    /// unrecorded — e.g. unquoted attribute values — are a named open
    /// boundary pinned in csscascade's entry laws, not a claim here.)
    MalformedXml(String),
    /// An element the slice does not support. The admitted set is the shape
    /// and container dispatch in [`compile_shape`] and the child walk; the
    /// statement of record is the host README.
    UnsupportedElement(String),
    /// A `fill` value the slice cannot resolve.
    UnsupportedFill(String),
    /// A stroke value the slice cannot resolve: an untrustworthy length basis
    /// or spelling, an unsupported paint resource, or a resolved magnitude the
    /// frame contract cannot represent.
    UnsupportedStroke(String),
    /// A shape-geometry value whose Chromium used value cannot be recovered
    /// from this compiler's raw `f32` parse without guessing which authored
    /// decimal was present.
    UnsupportedGeometry(String),
    /// A clip-path value or resource that requires a semantic route outside
    /// the admitted resolved geometric path strategy.
    UnsupportedClipPath(String),
    /// A mask value, resource, or source subtree that cannot be resolved into
    /// the admitted two-phase source-neutral image-mask contract.
    UnsupportedMask(String),
    /// A filter value, graph, or operation that cannot be resolved into the
    /// admitted source-neutral image-filter program.
    UnsupportedFilter(String),
    /// A marker reference, placement value, authored vertex projection, or
    /// source subtree outside the admitted bounded marker program.
    UnsupportedMarker(String),
    /// A numeric attribute failed to parse.
    BadNumber { attr: String, value: String },
    /// Viewport sizing needs a default/CSS sizing path this slice lacks.
    UnsupportedSizing(String),
    /// A viewport dimension is syntactically numeric but invalid.
    InvalidDimension { attr: String, value: String },
    /// A `viewBox` whose four-number grammar or positive extent is invalid.
    BadViewBox(String),
    /// A `preserveAspectRatio` the SVG2 grammar Chromium implements does
    /// not parse: an unknown or case-folded alignment keyword, a bad
    /// `meet`/`slice` token, or the dropped SVG 1.1 `defer` prefix.
    /// Chromium silently falls back to the default `xMidYMid meet` for
    /// these; the slice refuses by name instead of silently defaulting.
    BadPreserveAspectRatio(String),
    /// A producer-normalized path stream the resolved contract rejected.
    /// Source `d` errors and authored point-list errors are finalized before
    /// this boundary; this variant therefore names a compiler
    /// arithmetic/contract failure, not malformed source data.
    BadPathData {
        element: String,
        /// Reserved source offset; normalized-stream failures use zero.
        offset: usize,
        /// The contract rejection, clipped for a stable diagnostic.
        excerpt: String,
    },
    /// A composed transform that overflowed to a non-finite matrix. Every
    /// computed component is finite, but composition can overflow, and the
    /// downstream contract refuses a non-finite frame transform with no
    /// element named — which would turn one bad list into a blank render.
    /// The refusal lands here, where the element is known.
    NonFiniteTransform { element: String },
    /// A `<use>` this slice must refuse by name rather than walk: an
    /// external reference (the engine is declared resource-free, and
    /// Chromium with a network would render the target), authored element
    /// children (Chromium renders the shadow content in their place), a
    /// referenced `<svg>` root whose viewport is sized by the `<use>`, an
    /// expansion overflow (an indirect reference cycle or pathological
    /// fan-out beyond the measured shapes), or a document carrying author CSS
    /// (the measured shadow boundary scopes selector matching to the cloned
    /// subtree alone, which the one flattened tree cannot express — the
    /// shadow-matching rung's earned work).
    UnsupportedUse(String),
    /// Container nesting deeper than the compiler descends. A recursive
    /// walk cannot honor unbounded depth, so the limit is explicit rather
    /// than a stack overflow.
    ContainerTooDeep(usize),
    /// Resolved opacity and clip effects nest deeper than the frame contract.
    /// Container depth alone does not bound this once one element can own
    /// more than one effect, so the checked stream refusal is source-facing.
    EffectScopeTooDeep(usize),
    /// An element carried no computed style (cascade did not reach it).
    MissingComputedStyle,
    /// A known rendering-relevant SVG attribute the slice does not consume.
    /// Attributes outside the SVG rendering vocabulary are ignored exactly
    /// as Chromium ignores them; this variant fires only for attributes
    /// that would change Chromium's pixels.
    UnsupportedAttribute { element: String, attr: String },
    /// A cascaded computed value the painter would otherwise silently
    /// ignore (e.g. a stylesheet-set `opacity` or `stroke`).
    UnsupportedStyle(String),
    /// `<script>` suspends xml5ever's standalone XML parse and everything
    /// after it is silently absent from the document, so script-bearing
    /// standalone documents refuse in both admissions.
    ScriptSuspendsParse,
    /// `<script>` inside the compiled inline-SVG subtree of an HTML
    /// document: a load-time script can rewrite the authored state that the
    /// Base view renders, at any nesting depth, so it refuses in both
    /// admissions rather than rendering a possibly-stale authored state
    /// silently. (Scripts elsewhere on the page stay under the pinned
    /// first-SVG-only entry contract and the closed sampling inventory.)
    ScriptInCompiledSvg,
    /// An animation element outside the closed sampling inventory. SMIL's
    /// default `begin` is offset `0s`, so such an element is active the
    /// moment Chromium loads the document: rendering its target's authored
    /// state would be a wrong pixel, not a sampling gap. Strict refuses at
    /// construction; best-effort skips the target and declares it. One that
    /// cannot be attributed to a skippable element — an `href` retarget, a
    /// root-`<svg>` target — refuses in both admissions, like `<script>`.
    UnsupportedAnimation(AnimationError),
}

/// One retained, styled Web SVG source.
///
/// The source text and its single owned cascade session live for the full
/// lifetime of this value. Base and exact-time samples are immutable frame
/// products with stable visual identity; sampling never writes values back
/// into the DOM.
pub struct SvgFrameSource {
    source: Arc<str>,
    session: DocumentSession,
    svg_root: NodeId,
    base: Frame,
    animation: AnimationInventory,
    mode: CompileMode,
    degradations: Vec<Degradation>,
    /// The host-established initial viewport, `Some` for the standalone
    /// entry only. Fixed at construction so every sample recompile resolves
    /// root sizing identically to Base.
    initial_viewport: Option<InitialViewport>,
    /// Targets of load-active authored-state overrides, by node, with the
    /// declared reason. Best-effort only, fixed at construction: Base and
    /// every sample recompile leave these elements out identically, so a
    /// skip is a property of the retained source, never of one view.
    override_skips: HashMap<NodeId, String>,
    /// The declared font environment, fixed at construction: Base and every
    /// sample recompile resolve text against exactly the same fonts, so a
    /// run's geometry is a property of the retained source, never of one
    /// view.
    fonts: textlayout::Environment,
}

impl std::fmt::Debug for SvgFrameSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SvgFrameSource")
            .field("source_len", &self.source.len())
            .field("svg_root", &self.svg_root)
            .field("base", &self.base)
            .field("has_animation_elements", &self.has_animation_elements())
            .finish_non_exhaustive()
    }
}

impl SvgFrameSource {
    /// Retain an HTML document and compile its first inline SVG in place under
    /// the document's one Stylo cascade. Strict: the first beyond-slice
    /// construct refuses.
    pub fn from_html_inline_svg(source: impl Into<Arc<str>>) -> Result<Self, CompileError> {
        Self::from_source(
            source.into(),
            SourceEntry::InlineHtml,
            CompileMode::Strict,
            None,
        )
    }

    /// The best-effort variant of [`Self::from_html_inline_svg`]: beyond-slice
    /// constructs inside the first inline SVG are declared in
    /// [`Self::degradations`] instead of refusing. Document-level contracts
    /// (no inline `<svg>`, the outer viewport checks) still refuse.
    pub fn from_html_inline_svg_best_effort(
        source: impl Into<Arc<str>>,
    ) -> Result<Self, CompileError> {
        Self::from_source(
            source.into(),
            SourceEntry::InlineHtml,
            CompileMode::BestEffort,
            None,
        )
    }

    /// Retain one conforming standalone SVG/XML document under the
    /// host-established initial viewport.
    ///
    /// The source parses through csscascade's namespace-aware, case-preserving
    /// XML grammar into the same semantic document shape the HTML entry
    /// produces. Recorded XML recoveries are refused explicitly, and the root
    /// element must be exactly `svg` in the SVG namespace (from an authored
    /// `xmlns` declaration). These enumerated refusals track Chromium's
    /// treatment of standalone SVG documents; the recovery classes XML5
    /// leaves unrecorded (see [`CompileError::MalformedXml`]) remain a named
    /// leniency boundary, not a universal Chromium-alignment claim.
    ///
    /// `initial_viewport` is what a browser window is to a standalone SVG
    /// document: a missing root `width`/`height` is `auto` and resolves to
    /// 100% of it; explicit dimensions win over it.
    pub fn from_standalone_svg(
        source: impl Into<Arc<str>>,
        initial_viewport: InitialViewport,
    ) -> Result<Self, CompileError> {
        Self::from_source(
            source.into(),
            SourceEntry::StandaloneSvg,
            CompileMode::Strict,
            Some(initial_viewport),
        )
    }

    /// The best-effort variant of [`Self::from_standalone_svg`]: beyond-slice
    /// constructs are declared in [`Self::degradations`] instead of refusing.
    /// Document-level contracts (well-formed XML, the `svg` root, the outer
    /// viewport sizing/mapping checks) still refuse.
    pub fn from_standalone_svg_best_effort(
        source: impl Into<Arc<str>>,
        initial_viewport: InitialViewport,
    ) -> Result<Self, CompileError> {
        Self::from_source(
            source.into(),
            SourceEntry::StandaloneSvg,
            CompileMode::BestEffort,
            Some(initial_viewport),
        )
    }

    /// Retain a standalone SVG document together with the fonts a `<text>`
    /// run may resolve against. The environment is a manifest of exact bytes
    /// the host has already verified against their declared digests — this
    /// crate reads no font file and consults no ambient font database.
    pub fn from_standalone_svg_with_fonts(
        source: impl Into<Arc<str>>,
        initial_viewport: InitialViewport,
        fonts: textlayout::Environment,
    ) -> Result<Self, CompileError> {
        Self::from_source_with_fonts(
            source.into(),
            SourceEntry::StandaloneSvg,
            CompileMode::Strict,
            Some(initial_viewport),
            fonts,
        )
    }

    /// The best-effort variant of [`Self::from_standalone_svg_with_fonts`].
    pub fn from_standalone_svg_best_effort_with_fonts(
        source: impl Into<Arc<str>>,
        initial_viewport: InitialViewport,
        fonts: textlayout::Environment,
    ) -> Result<Self, CompileError> {
        Self::from_source_with_fonts(
            source.into(),
            SourceEntry::StandaloneSvg,
            CompileMode::BestEffort,
            Some(initial_viewport),
            fonts,
        )
    }

    fn from_source(
        source: Arc<str>,
        entry: SourceEntry,
        mode: CompileMode,
        initial_viewport: Option<InitialViewport>,
    ) -> Result<Self, CompileError> {
        // No declared fonts: a `<text>` run refuses by name rather than
        // reaching for an ambient face. That is the hermetic default the
        // text-oracle method ratified, not an omission.
        Self::from_source_with_fonts(
            source,
            entry,
            mode,
            initial_viewport,
            textlayout::Environment::default(),
        )
    }

    fn from_source_with_fonts(
        source: Arc<str>,
        entry: SourceEntry,
        mode: CompileMode,
        initial_viewport: Option<InitialViewport>,
        fonts: textlayout::Environment,
    ) -> Result<Self, CompileError> {
        // Idempotent for the same state; safe to call per retained source.
        thread_state::initialize(ThreadState::LAYOUT);

        let dom = match entry {
            SourceEntry::StandaloneSvg => DemoDom::parse_xml_from_bytes(source.as_bytes()),
            SourceEntry::InlineHtml => DemoDom::parse_from_bytes(source.as_bytes()),
        }
        .expect("parse document");
        if entry == SourceEntry::StandaloneSvg && !dom.errors.is_empty() {
            return Err(CompileError::MalformedXml(dom.errors.join("; ")));
        }
        let mut session = DocumentSession::new(dom);
        CascadeDriver::new(&mut session).style_document();

        let mut degradations = Vec::new();
        let (svg_root, compilation, animation, override_skips) = {
            let document = session.document();
            let root = document.root_element().ok_or(CompileError::NoSvgRoot)?;
            // xml5ever suspends its tokenizer at any <script> and the
            // blocking parse never resumes: everything after the element is
            // silently absent from the DOM with no recorded recovery. That
            // would be an undeclared hole, so the standalone entry refuses
            // script-bearing documents in both admissions.
            if entry == SourceEntry::StandaloneSvg && subtree_contains_script(root) {
                return Err(CompileError::ScriptSuspendsParse);
            }
            // A stylesheet declaration this compiler cannot honor as authored
            // — dropped by the cascade, or kept but resolved against a basis
            // this build lacks — changes pixels wherever its selector matches,
            // and it is not attributable to one element without selector
            // matching. So it is document-level: strict refuses, and
            // best-effort declares it once against the sheet and renders — a
            // named departure, never a silent one. (An *attribute* the slice
            // cannot consume is attributable, so that stays a per-element
            // hole. The asymmetry is the cost of not running selector
            // matching.) The scan starts at the document root: the HTML
            // entry's stylesheet commonly lives in <head>, outside the
            // compiled SVG subtree.
            for (reason, path) in stylesheet_findings(root) {
                match mode {
                    CompileMode::Strict => return Err(CompileError::UnsupportedStyle(reason)),
                    CompileMode::BestEffort => degradations.push(Degradation {
                        path,
                        action: DegradationAction::DeclarationIgnored,
                        reason,
                    }),
                }
            }
            let svg = match entry {
                SourceEntry::StandaloneSvg => (root.is_svg_element()
                    && root.local_name_string() == "svg")
                    .then_some(root)
                    .ok_or(CompileError::NoSvgRoot)?,
                SourceEntry::InlineHtml => find_svg(root).ok_or(CompileError::NoSvgRoot)?,
            };
            // A script anywhere inside the compiled subtree — nested in an
            // admitted shape included — can rewrite the authored state at
            // load; rendering that state silently would be wrong pixels
            // versus Chromium's static page, so it refuses in both modes.
            if entry == SourceEntry::InlineHtml && subtree_contains_script(svg) {
                return Err(CompileError::ScriptInCompiledSvg);
            }
            let host_opacities = match entry {
                SourceEntry::InlineHtml => host_ancestor_opacities(svg)?,
                SourceEntry::StandaloneSvg => Vec::new(),
            };
            let mut walk_degradations = Vec::new();
            let compilation = compile_svg_element(
                svg,
                &EffectiveValues::base(),
                mode,
                &mut walk_degradations,
                initial_viewport,
                &host_opacities,
                &HashMap::new(),
                &fonts,
            )?;
            let animation = AnimationInventory::inspect(svg, &compilation.top_level_shapes, entry);
            // A beyond-inventory animation element is active at document
            // load (SMIL defaults `begin` to offset 0s): Chromium paints
            // the overridden value, so the target's authored state cannot
            // render as the Base view. Strict refuses on the first, like
            // any beyond-slice construct. One that cannot be attributed to
            // a skippable element — an `href` retarget, a root-`<svg>`
            // target — is document-level and refuses in both admissions,
            // exactly as `<script>` does. Best-effort recompiles with the
            // targets left out, so each becomes a declared hole in every
            // view rather than a wrong pixel in any.
            let (compilation, walk_degradations, override_skips) =
                if let Some(first) = animation.overrides().first() {
                    if mode == CompileMode::Strict {
                        return Err(CompileError::UnsupportedAnimation(first.error().clone()));
                    }
                    if let Some(document_level) = animation
                        .overrides()
                        .iter()
                        .find(|the_override| the_override.document_level())
                    {
                        return Err(CompileError::UnsupportedAnimation(
                            document_level.error().clone(),
                        ));
                    }
                    let override_skips: HashMap<NodeId, String> = animation
                        .overrides()
                        .iter()
                        .map(|the_override| {
                            (
                                the_override.target(),
                                format!(
                                    "its authored state is overridden at document load by \
                                     the unsupported animation at {}: {}",
                                    the_override.error().path(),
                                    the_override.error().reason()
                                ),
                            )
                        })
                        .collect();
                    let mut declared = Vec::new();
                    let compilation = compile_svg_element(
                        svg,
                        &EffectiveValues::base(),
                        mode,
                        &mut declared,
                        initial_viewport,
                        &host_opacities,
                        &override_skips,
                        &fonts,
                    )
                    .expect(
                        "narrowing the walk with declared skips cannot change \
                         document-level compilability",
                    );
                    (compilation, declared, override_skips)
                } else {
                    (compilation, walk_degradations, HashMap::new())
                };
            degradations.extend(walk_degradations);
            (svg.node_id(), compilation, animation, override_skips)
        };
        if mode == CompileMode::BestEffort {
            for blocker in animation.blockers() {
                degradations.push(Degradation {
                    path: blocker.path().to_string(),
                    action: DegradationAction::SamplesAsBase,
                    reason: blocker.reason().to_string(),
                });
            }
        }

        Ok(Self {
            source,
            session,
            svg_root,
            base: compilation.frame,
            animation,
            mode,
            degradations,
            initial_viewport,
            override_skips,
            fonts,
        })
    }

    /// The exact retained UTF-8 source snapshot.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Whether the selected SVG subtree contains an SVG animation element,
    /// admitted or unsupported.
    pub const fn has_animation_elements(&self) -> bool {
        self.animation.has_animation_elements()
    }

    /// The authored Base frame. Animation contributes no values.
    pub fn base_frame(&self) -> Frame {
        self.base.clone()
    }

    /// Every declared best-effort degradation of this retained source: the
    /// [`DegradationAction::Skipped`] entries in document order, then every
    /// [`DegradationAction::SamplesAsBase`] entry in inspection order.
    /// Always empty for a strict source — strict handles the same
    /// constructs by refusing instead: at construction for subtree
    /// constructs, at sample time for the dynamic surface. Skips affect
    /// Base and Sample alike; a `SamplesAsBase` entry describes sample
    /// requests only.
    pub fn degradations(&self) -> &[Degradation] {
        &self.degradations
    }

    /// Produce one immutable frame at the caller-supplied exact time.
    ///
    /// The request resolves to the Web-owned effective-value view, then the
    /// retained document recompiles through the same compiler Base used —
    /// time changes effective values, never which compiler runs. No compiled
    /// frame is ever mutated afterward.
    ///
    /// The first slice closes the dynamic inventory only for the standalone
    /// SVG entry. For a strict source, inline HTML sampling and every other
    /// beyond-inventory dynamic surface fail explicitly (with the first
    /// recorded reason); a best-effort source resolves such requests to the
    /// Base view instead, with every reason declared in
    /// [`Self::degradations`] as [`DegradationAction::SamplesAsBase`].
    pub fn sample_frame(
        &self,
        time: animation_sampling::SampleTime,
    ) -> Result<Frame, crate::svg_animation::AnimationError> {
        let values = match self.animation.effective_values(time) {
            Ok(values) => values,
            Err(error) => match self.mode {
                CompileMode::Strict => return Err(error),
                CompileMode::BestEffort => EffectiveValues::base(),
            },
        };

        // Same idempotent per-thread state the construction compile used.
        thread_state::initialize(ThreadState::LAYOUT);
        let document = self.session.document();
        let root = document
            .root_element()
            .expect("retained document keeps its root element");
        let svg = find_svg(root).expect("retained document keeps its <svg> root");
        assert_eq!(
            svg.node_id(),
            self.svg_root,
            "retained document structure is immutable"
        );
        // The degradation set is a property of the retained source, declared
        // once at construction; the sample recompile reproduces the same
        // skips — the walk's and the authored-state overrides' alike —
        // deterministically, and its sink is discarded.
        let host_opacities = if self.initial_viewport.is_none() {
            host_ancestor_opacities(svg)
                .expect("retained static cascade keeps host opacity representable")
        } else {
            Vec::new()
        };
        let compilation = compile_svg_element(
            svg,
            &values,
            self.mode,
            &mut Vec::new(),
            self.initial_viewport,
            &host_opacities,
            &self.override_skips,
            &self.fonts,
        )
        .expect("time changes effective values, not compilability of the retained source");
        Ok(compilation.frame)
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompileError::NoSvgRoot => write!(
                f,
                "no <svg> element in document (the standalone entry requires a root `svg` \
                 element in the SVG namespace, from an authored xmlns declaration)"
            ),
            CompileError::MalformedXml(errors) => {
                write!(f, "standalone SVG is not well-formed XML: {errors}")
            }
            CompileError::UnsupportedElement(t) => write!(f, "unsupported element <{t}>"),
            CompileError::UnsupportedFill(v) => write!(f, "unsupported fill value {v:?}"),
            CompileError::UnsupportedStroke(v) => write!(f, "unsupported stroke value {v:?}"),
            CompileError::UnsupportedGeometry(reason) => {
                write!(f, "unsupported SVG geometry: {reason}")
            }
            CompileError::UnsupportedClipPath(reason) => {
                write!(f, "unsupported SVG clip-path: {reason}")
            }
            CompileError::UnsupportedMask(reason) => {
                write!(f, "unsupported SVG mask: {reason}")
            }
            CompileError::UnsupportedFilter(reason) => {
                write!(f, "unsupported SVG filter: {reason}")
            }
            CompileError::UnsupportedMarker(reason) => {
                write!(f, "unsupported SVG marker: {reason}")
            }
            CompileError::BadNumber { attr, value } => {
                write!(f, "attribute {attr}={value:?} is not a number")
            }
            CompileError::UnsupportedSizing(reason) => {
                write!(f, "unsupported SVG viewport sizing: {reason}")
            }
            CompileError::InvalidDimension { attr, value } => {
                write!(f, "invalid SVG viewport dimension {attr}={value:?}")
            }
            CompileError::BadViewBox(v) => write!(f, "viewBox {v:?} is invalid"),
            CompileError::BadPreserveAspectRatio(v) => {
                write!(f, "preserveAspectRatio {v:?} is invalid")
            }
            CompileError::BadPathData {
                element,
                offset,
                excerpt,
            } => write!(
                f,
                "path data on <{element}> is invalid at byte {offset} (near {excerpt:?})"
            ),
            CompileError::NonFiniteTransform { element } => {
                write!(f, "the composed transform on <{element}> is not finite")
            }
            CompileError::UnsupportedUse(reason) => {
                write!(f, "unsupported <use>: {reason}")
            }
            CompileError::ContainerTooDeep(limit) => {
                write!(f, "container nesting deeper than {limit} is not compiled")
            }
            CompileError::EffectScopeTooDeep(limit) => write!(
                f,
                "resolved opacity/clip effect nesting deeper than {limit} is not compiled"
            ),
            CompileError::MissingComputedStyle => write!(f, "element has no computed style"),
            CompileError::UnsupportedAttribute { element, attr } => write!(
                f,
                "unsupported rendering attribute {attr} on <{element}> (not yet consumed)"
            ),
            CompileError::UnsupportedStyle(reason) => {
                write!(f, "unsupported computed style: {reason}")
            }
            CompileError::ScriptSuspendsParse => write!(
                f,
                "<script> suspends the standalone XML parse; content after it would be \
                 silently lost, so script-bearing standalone documents are refused"
            ),
            CompileError::ScriptInCompiledSvg => write!(
                f,
                "<script> inside the compiled inline SVG can rewrite the authored state \
                 the Base view renders, so it is refused in both admissions"
            ),
            CompileError::UnsupportedAnimation(error) => write!(
                f,
                "{error}; it is active at document load, so the authored state it \
                 overrides cannot render as the Base view"
            ),
        }
    }
}

impl std::error::Error for CompileError {}

/// Compile an HTML document containing inline `<svg>` into an SVG-local
/// [`Frame`]. The inline SVG's descendant style comes from the surrounding
/// HTML cascade (e.g. `color` from a `<style>` rule), never a nested renderer.
pub fn compile_html_inline_svg(html: &str) -> Result<Frame, CompileError> {
    SvgFrameSource::from_html_inline_svg(html).map(|source| source.base_frame())
}

/// Compile one conforming standalone SVG/XML document into an SVG-local
/// [`Frame`], through csscascade's namespace-aware XML grammar and the same
/// compiler as the inline entry, under the host-established initial
/// viewport.
pub fn compile_standalone_svg(
    svg: &str,
    initial_viewport: InitialViewport,
) -> Result<Frame, CompileError> {
    SvgFrameSource::from_standalone_svg(svg, initial_viewport).map(|source| source.base_frame())
}

/// Whether any element in the subtree is a `<script>` (exact local name —
/// XML is case-sensitive, and only the exact tag suspends xml5ever).
fn subtree_contains_script(el: HtmlElement<'_>) -> bool {
    // Iterative: this runs before the compiler's own bounded descent, so a
    // deep document must not exhaust the stack here instead of reaching the
    // compiler's explicit refusal.
    let mut stack = vec![el];
    while let Some(element) = stack.pop() {
        if element.local_name_string() == "script" {
            return true;
        }
        let mut child = element.first_element_child();
        while let Some(c) = child {
            stack.push(c);
            child = c.next_element_sibling();
        }
    }
    false
}

/// Whether a resource source subtree contains a viewport-establishing SVG.
/// Resource programs own separate completeness and raster-profile contracts;
/// admitting direct document viewports must not widen those programs through
/// their shared child compiler.
fn subtree_contains_nested_svg(el: HtmlElement<'_>) -> bool {
    let mut stack = Vec::new();
    let mut child = el.first_element_child();
    while let Some(next) = child {
        stack.push(next);
        child = next.next_element_sibling();
    }
    while let Some(element) = stack.pop() {
        if element.local_name_string() == "svg" {
            return true;
        }
        let mut child = element.first_element_child();
        while let Some(next) = child {
            stack.push(next);
            child = next.next_element_sibling();
        }
    }
    false
}

/// Whether the whole document carries any author stylesheet. Scanned from
/// the outermost element — the HTML entry's `<style>` commonly lives in
/// `<head>`, outside the compiled SVG subtree — and iterative for the same
/// stack-safety reason as [`subtree_contains_script`]. This is the
/// `<use>` patrol's document fact: the measured shadow boundary scopes
/// selector matching to the cloned subtree alone, and the one flattened
/// tree cannot express that scoping, so author CSS and `<use>` refuse
/// together until the shadow-matching rung.
/// The outermost element of the document `el` belongs to.
fn document_root(el: HtmlElement<'_>) -> HtmlElement<'_> {
    let mut top = el;
    while let Some(parent) = top.traversal_parent() {
        top = parent;
    }
    top
}

/// Non-identity computed opacity on the HTML ancestors of the compiled inline
/// SVG, ordered outermost first.
///
/// The inline entry deliberately contributes only the first SVG's local
/// raster, but every ancestor opacity still composites that raster in
/// Chromium. Each ancestor remains a distinct layer: multiplying the factors
/// would erase the per-layer alpha quantization that nested opacity preserves.
fn host_ancestor_opacities(svg: HtmlElement<'_>) -> Result<Vec<f32>, CompileError> {
    let mut inner_to_outer = Vec::new();
    let mut ancestor = svg.traversal_parent();
    while let Some(element) = ancestor {
        if let Some(style) = get_attr(element, "style")
            && (style.contains('\\') || css_declares_property(&style, "filter"))
        {
            return Err(CompileError::UnsupportedFilter(
                "CSS filter on an HTML ancestor of the compiled <svg> needs that ancestor's CSS box and host-layer graph"
                    .to_string(),
            ));
        }
        let data = element
            .borrow_data()
            .ok_or(CompileError::MissingComputedStyle)?;
        if data.styles.primary().clone_mix_blend_mode() != StyloBlend::Normal
            || data.styles.primary().clone_isolation() != StyloIsolation::Auto
        {
            return Err(CompileError::UnsupportedStyle(
                "mix-blend-mode/isolation on an HTML ancestor needs the host backdrop and layer graph".to_string()
            ));
        }
        let opacity = data.styles.primary().clone_opacity().clamp(0.0, 1.0);
        if opacity < 1.0 {
            inner_to_outer.push(opacity);
        }
        drop(data);
        ancestor = element.traversal_parent();
    }
    inner_to_outer.reverse();
    Ok(inner_to_outer)
}

fn document_has_author_css(el: HtmlElement<'_>) -> bool {
    let top = document_root(el);
    let mut stack = vec![top];
    while let Some(element) = stack.pop() {
        if element.local_name_string() == "style" {
            return true;
        }
        let mut child = element.first_element_child();
        while let Some(c) = child {
            stack.push(c);
            child = c.next_element_sibling();
        }
    }
    false
}

/// Known rendering-relevant SVG attributes the slice does not consume. An
/// authored attribute from this set changes Chromium's pixels, so an
/// admitted element carrying one refuses (strict) or skips-and-declares
/// (best-effort) instead of painting wrong pixels. Attributes outside the
/// SVG rendering vocabulary — `data-*`, case-folded junk like `viewbox`,
/// foreign names — stay ignored exactly as Chromium ignores them (pinned by
/// the standalone entry laws). `preserveAspectRatio` is absent here because
/// the viewport mapping consumes it.
const RENDERING_ATTRIBUTES_NOT_CONSUMED: &[&str] = &[
    "transform-origin",
    // `opacity` is absent here since the group-scope rung: it is an
    // admitted presentation hint (csscascade), read as a computed value
    // and consumed as a solid fold, post-paint factor, or compositing scope.
    // `display` and `visibility` are absent for the same reason (the
    // visibility rung).
    "overflow",
    "clip",
    // `color` is absent here since the use/defs rung: it is an admitted
    // presentation hint (csscascade), the currentColor basis the paint
    // resolvers already read from the cascade.
    // `paint-order` is resolved directly at each painted leaf because this
    // Stylo pin has no Servo longhand for it. Container and resource-root
    // attributes participate through that inherited walk; authored CSS stays
    // quarantined by `CASCADE_PROPERTIES_NOT_REPRESENTED` below.
    // The direct marker resolver owns marker-start/mid/end on Chromium's four
    // applicable shapes, including inheritance. Current Chromium drops those
    // attributes on the other admitted shapes, so a global patrol would
    // over-refuse the measured correct nothing. CSS spellings remain in the
    // pinned-cascade patrol below; no matcher is added around Stylo.
    "shape-rendering",
    "image-rendering",
    "color-rendering",
    "color-interpolation",
    "requiredFeatures",
    "requiredExtensions",
    "systemLanguage",
];

/// Rendering attributes additionally rejected on `<text>`.
///
/// The text slice resolves one run at one position: every attribute here
/// moves, re-measures, or re-splits that run in Chromium, so an authored one
/// refuses rather than painting a run that ignores it. `x`/`y` are consumed —
/// but only in their single-number form; the SVG list spellings that
/// position glyphs individually are a different construct, refused by the
/// number grammar itself.
const TEXT_RENDERING_ATTRIBUTES_NOT_CONSUMED: &[&str] = &[
    "dx",
    "dy",
    "rotate",
    "textLength",
    "lengthAdjust",
    "xml:space",
    "writing-mode",
    "direction",
    "unicode-bidi",
    "letter-spacing",
    "word-spacing",
    "text-decoration",
    "dominant-baseline",
    "alignment-baseline",
    "baseline-shift",
    "font-variant",
    "font",
];

/// Cascaded text facts the text oracle does not consume.
///
/// Unlike [`CASCADE_PROPERTIES_NOT_REPRESENTED`], most of these longhands do
/// exist in the pinned Stylo build. That makes them more dangerous, not less:
/// they compute successfully and would reach a `<text>` run that currently
/// resolves only family, size, position, anchor, and fill. The authored scan
/// is text-scoped so ordinary shape documents keep using those properties as
/// inert CSS, while a visible run refuses instead of silently shaping the
/// default. The `font` shorthand is included because it can set or reset
/// several of these without naming any one longhand.
const TEXT_CASCADE_PROPERTIES_NOT_CONSUMED: &[&str] = &[
    "alignment-baseline",
    "baseline-shift",
    "direction",
    "dominant-baseline",
    "font",
    "font-feature-settings",
    "font-kerning",
    "font-language-override",
    "font-optical-sizing",
    "font-palette",
    "font-size-adjust",
    "font-synthesis",
    "font-synthesis-position",
    "font-synthesis-small-caps",
    "font-synthesis-style",
    "font-synthesis-weight",
    "font-variant",
    "font-variant-alternates",
    "font-variant-caps",
    "font-variant-east-asian",
    "font-variant-emoji",
    "font-variant-ligatures",
    "font-variant-numeric",
    "font-variant-position",
    "font-variation-settings",
    "glyph-orientation-horizontal",
    "glyph-orientation-vertical",
    "letter-spacing",
    "line-height",
    "tab-size",
    "text-align",
    "text-align-last",
    "text-autospace",
    "text-combine-upright",
    "text-decoration",
    "text-decoration-color",
    "text-decoration-line",
    "text-decoration-skip-ink",
    "text-decoration-style",
    "text-decoration-thickness",
    "text-emphasis",
    "text-emphasis-color",
    "text-emphasis-position",
    "text-emphasis-style",
    "text-indent",
    "text-orientation",
    "text-rendering",
    "text-shadow",
    "text-transform",
    "unicode-bidi",
    "vertical-align",
    "white-space",
    "white-space-collapse",
    "word-spacing",
    "writing-mode",
];

/// Presentation attributes that may inherit or otherwise alter a descendant
/// text run. A direct `<text>` spelling is either consumed (`text-anchor`) or
/// guarded by [`TEXT_RENDERING_ATTRIBUTES_NOT_CONSUMED`]; this companion list
/// closes only the ancestor route, where a generic container patrol cannot
/// know that a later descendant is text.
const TEXT_ANCESTOR_ATTRIBUTES_NOT_CONSUMED: &[&str] = &[
    "alignment-baseline",
    "baseline-shift",
    "direction",
    "dominant-baseline",
    "font",
    "font-size-adjust",
    "font-variant",
    "glyph-orientation-horizontal",
    "glyph-orientation-vertical",
    "letter-spacing",
    "text-anchor",
    "text-decoration",
    "text-rendering",
    "unicode-bidi",
    "word-spacing",
    "writing-mode",
];

/// Rendering attributes additionally rejected on the root `<svg>`.
///
/// `transform` is admitted on containers and shapes, where it maps user
/// space. On the *outermost* `<svg>` it means something else — Chromium
/// applies it to the element's CSS box, outside the viewBox mapping, so
/// composing it like a container's would place the content wrongly. Until
/// that rung, the root's own transform refuses by name rather than being
/// silently dropped.
const ROOT_RENDERING_ATTRIBUTES_NOT_CONSUMED: &[&str] = &["transform"];

/// CSS property names that move, clip, or recolor Chromium's pixels and that no
/// computed-value read here would catch. Three mechanisms put a name in this
/// list, and the distinction is worth keeping straight because it decides
/// whether a future rung could read the property instead:
///
/// - **Not represented: engine-gated.** `d`, `vector-effect`,
///   `shape-rendering`, `clip-rule`, `paint-order`, `transform-box`,
///   `marker-start`/`-mid`/`-end` and `offset-distance`/`offset-rotate` are
///   `engine = "gecko"` in the pinned Stylo `longhands.toml` (`marker` and
///   `offset` likewise in `shorthands.toml`), so the cascade drops the
///   declaration at parse and there is no computed value to read. (`d` is the
///   sharpest of these: Chromium renders a stylesheet's `d: path(…)` in place
///   of the attribute — measured — so a document could otherwise paint one
///   geometry here and another in the browser.)
/// - **Not represented: pref-gated.** `backdrop-filter`, `mask-image`,
///   `mask` and `offset-path` carry `servo_pref = "layout.unimplemented"`,
///   which this build pins off, so they are dropped exactly as the
///   engine-gated names are.
/// - **Represented but unconsumed.** `translate`, `rotate`, `scale`,
///   `transform-origin`, the function variants of `filter`, `mix-blend-mode`
///   and `isolation` *do* compute in this build; this compiler simply does
///   not read them. The URL variant of `filter` is Gecko-only at this pin,
///   which is why the admitted SVG resource route decodes only the direct
///   presentation attribute and keeps authored CSS here. (`transform` was the
///   first name to leave this list: the transform rung reads its computed
///   value in [`compose_element_transform`], so a cascaded declaration is
///   consumed, not smuggled. The individual `translate`/`rotate`/`scale`
///   properties stay — Chromium composes them *with* `transform`, so reading
///   one without the others would compose a different matrix.)
///
/// Either way a cascaded declaration would paint in Chromium and not here, so
/// the scan below reads the authored CSS text — the only ingresses this
/// document model has are `<style>` elements and `style` attributes, and both
/// are scanned.
///
/// Two kinds of entry are **not** longhands and must not be dropped as
/// redundant. A **shorthand** changes the listed properties without naming any
/// of them (`all` resets every one; `mask`, `marker` and `offset` expand into
/// listed longhands), so it needs its own entry. And a **vendor alias** is the
/// same property under another spelling — those are handled by prefix
/// stripping in [`unrepresented_property`] rather than by listing each one.
///
/// Attribute spellings that remain wholly unconsumed are refused separately
/// by [`RENDERING_ATTRIBUTES_NOT_CONSUMED`]. Graduated direct-resource routes
/// such as `filter` own narrower value and resource patrols beside their
/// decoder. This is a closed list of known-dangerous names, not a claim about
/// every property: the remainder stays the named open boundary the module doc
/// declares.
const CASCADE_PROPERTIES_NOT_REPRESENTED: &[&str] = &[
    // The shorthand that resets everything, including every name below it.
    // Measured: `all: initial` and `all: unset` make Chromium paint nothing
    // where this compiler would still paint attribute geometry.
    "all",
    "d",
    // Consumed as attributes by the basic-shapes/conic rungs, and Chromium
    // honors the CSS spelling over the attribute (measured) — but the pinned
    // cascade cannot represent these longhands, so a stylesheet declaring one
    // would paint attribute geometry here and property geometry there.
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x",
    "y",
    "vector-effect",
    "marker",
    "marker-start",
    "marker-mid",
    "marker-end",
    "shape-rendering",
    "transform-origin",
    "transform-box",
    "translate",
    "rotate",
    "scale",
    "clip-rule",
    "filter",
    "backdrop-filter",
    "mask",
    "mask-image",
    "mask-mode",
    "mask-repeat",
    "mask-position",
    "mask-clip",
    "mask-origin",
    "mask-size",
    "mask-composite",
    "mask-type",
    "mask-border",
    "mask-border-source",
    "mask-border-mode",
    "mask-border-slice",
    "mask-border-width",
    "mask-border-outset",
    "mask-border-repeat",
    // mix-blend-mode and isolation are read from the one computed cascade.
    // Their unadmitted modes and composition contexts have value patrols.
    "paint-order",
    // The gradient rung's sheet-level patrol: Chromium consumes these from
    // the cascade (measured: `stop { stop-color: red }` beats the
    // attribute), but the pinned servo cascade has no such longhands — a
    // sheet declaring one was a silent drop before this row.
    "stop-color",
    "stop-opacity",
    "color-interpolation",
    // Filter-resource presentation properties are absent from this Servo
    // Stylo pin. Their direct attribute route is decoded with the resource;
    // CSS ingress must remain quarantined until a computed route exists.
    "color-interpolation-filters",
    "flood-color",
    "flood-opacity",
    "lighting-color",
    // The text rung's row, the same shape one rung later: Chromium consumes
    // `text-anchor` from the cascade (measured: a rule anchors an
    // attribute-free `<text>`, and `text-anchor: end` beats
    // `text-anchor="middle"`), but the property is `engine = "gecko"` at the
    // Stylo pin, so the servo build has no such longhand and a sheet
    // declaring one is a silent drop. The *attribute* spelling is admitted
    // and read directly by the text compiler.
    "text-anchor",
    // CSS motion path: measured to translate and rotate an SVG shape — and a
    // whole `<g>` subtree — off its authored position.
    "offset",
    "offset-path",
    "offset-distance",
    "offset-rotate",
    "offset-anchor",
    "offset-position",
];

/// Vendor prefixes stripped before a scanned property name is compared against
/// [`CASCADE_PROPERTIES_NOT_REPRESENTED`].
///
/// Chromium honors `-webkit-clip-path`, `-webkit-transform` and
/// `-webkit-filter` on an SVG shape with full effect (measured), and the
/// unprefixed names of the *refused* pair are on the list — so the alias was
/// never a new capability question, only a spelling the scan missed. Stripping
/// is the safer shape than enumerating aliases: it can only ever *add* a
/// refusal, and the alias family keeps growing. A name that graduates off the
/// list takes its aliases with it, and that is checked, not assumed:
/// `-webkit-transform` passes this scan *and* computes — the pinned Stylo
/// implements the alias (a precedence row pins it), so the spelling Chromium
/// applies is the spelling the cascade carries.
const VENDOR_PREFIXES: &[&str] = &["-webkit-", "-moz-", "-ms-", "-o-"];

/// The first [`CASCADE_PROPERTIES_NOT_REPRESENTED`] property name declared
/// in a CSS fragment — a `style` attribute's declaration block or a
/// `<style>` element's whole text.
///
/// This reads the authored text rather than the cascade because the cascade is
/// exactly what discards these declarations.
///
/// **It is not a CSS tokenizer, and the gap is bounded deliberately.** A scan
/// over `{`/`}`/`;`-delimited chunks sees a *different string* than Chromium's
/// tokenizer does wherever CSS syntax lets a name be spelled indirectly, and
/// each such spelling was a measured leak: `d/**/: path(…)` and `/**/d: path(…)`
/// both render in Chromium, and so does the ident escape `\000064: path(…)`.
/// So the scan now
///
/// - strips `/* … */` comments first, which is what makes the name contiguous;
/// - strips a [vendor prefix](VENDOR_PREFIXES) before the lookup;
/// - and refuses *any* declaration whose property name carries a backslash,
///   without decoding it — an escape can spell any name at all, and this
///   compiler consumes exactly two CSS properties (`fill`, `fill-rule`, plus
///   the enumerated patrols), so a document that escapes a property name is one
///   this slice should not be quietly rendering either way.
///
/// The honest fix is to tokenize with the CSS parser the document already
/// carries; until then the direction of every rule here is the same — it can
/// only ever *add* a refusal, never admit one.
///
/// `admitted` is an element-local exception list for declarations measured
/// inert at that exact resource seat. It never changes the global cascade
/// inventory.
fn unrepresented_property_except(css: &str, admitted: &[&str]) -> Option<String> {
    let css = strip_css_comments(css);
    for chunk in css.split([';', '{', '}']) {
        let Some((name, _)) = chunk.split_once(':') else {
            continue;
        };
        let name = trim_svg_whitespace(name).to_ascii_lowercase();
        if name.contains('\\') {
            return Some(name);
        }
        let unprefixed = VENDOR_PREFIXES
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix))
            .unwrap_or(name.as_str());
        if CASCADE_PROPERTIES_NOT_REPRESENTED.contains(&unprefixed)
            && !admitted.contains(&unprefixed)
        {
            return Some(name);
        }
    }
    None
}

fn unrepresented_property(css: &str) -> Option<String> {
    unrepresented_property_except(css, &[])
}

/// The first basis-less length unit declared for `stroke-width` in a CSS
/// fragment, or `None`.
///
/// The unit list and the token test are [`has_unit_without_a_basis`]'s, so a
/// sheet refuses on exactly the units the two attribute ingresses refuse on —
/// one rule, three spellings. Only the declaration's value is scanned, not the
/// whole fragment, because a sheet carries every rule in the document and
/// scanning it whole would refuse on a `1ex` belonging to some other property.
///
/// It shares [`unrepresented_property`]'s chunking and its bounded gap: this is
/// not a CSS tokenizer. An escaped property name is already refused wholesale by
/// that scan, so `\000073troke-width` needs no handling here.
fn stylesheet_stroke_length_unit(css: &str, property: &str) -> Option<&'static str> {
    let css = strip_css_comments(css);
    css.split([';', '{', '}'])
        .filter_map(|chunk| chunk.split_once(':'))
        .filter(|(name, _)| trim_svg_whitespace(name).eq_ignore_ascii_case(property))
        .find_map(|(_, value)| has_unit_without_a_basis(value))
}

fn stylesheet_stroke_width_unit(css: &str) -> Option<&'static str> {
    stylesheet_stroke_length_unit(css, "stroke-width")
}

fn stylesheet_stroke_dasharray_unit(css: &str) -> Option<&'static str> {
    stylesheet_stroke_length_unit(css, "stroke-dasharray")
}

fn stylesheet_stroke_dashoffset_unit(css: &str) -> Option<&'static str> {
    stylesheet_stroke_length_unit(css, "stroke-dashoffset")
}

/// Whether a sheet declares a `stroke-width` through `var()` — an indirection
/// the unit scan above cannot follow (measured: `--w: 1vw` substituted to a
/// silent 12.8 where Chromium paints 0.64).
fn stylesheet_stroke_length_var(css: &str, property: &str) -> bool {
    let css = strip_css_comments(css);
    css.split([';', '{', '}'])
        .filter_map(|chunk| chunk.split_once(':'))
        .filter(|(name, _)| trim_svg_whitespace(name).eq_ignore_ascii_case(property))
        .any(|(_, value)| value.to_ascii_lowercase().contains("var("))
}

fn stylesheet_stroke_width_var(css: &str) -> bool {
    stylesheet_stroke_length_var(css, "stroke-width")
}

fn stylesheet_stroke_dasharray_var(css: &str) -> bool {
    stylesheet_stroke_length_var(css, "stroke-dasharray")
}

fn stylesheet_stroke_dashoffset_var(css: &str) -> bool {
    stylesheet_stroke_length_var(css, "stroke-dashoffset")
}

/// Whether a CSS fragment declares one stroke property's percentage whose
/// authored numeric provenance the computed Stylo value cannot preserve.
///
/// This deliberately shares the existing declaration-block patrol rather than
/// matching selectors or parsing CSS a second time. A stylesheet finding is
/// document-level because the one cascade, not this scan, decides which
/// elements the declaration matches.
fn stylesheet_stroke_percentage_precision_alias(css: &str, property: &str) -> bool {
    let css = strip_css_comments(css);
    css.split([';', '{', '}'])
        .filter_map(|chunk| chunk.split_once(':'))
        .filter(|(name, _)| trim_svg_whitespace(name).eq_ignore_ascii_case(property))
        .any(|(_, value)| stroke_percentage_source_loses_provenance(value))
}

/// Whether a sheet declares a `stroke-width` in `em`/`rem` — admitted units
/// whose basis is the cascaded `font-size`, which must then be trustworthy
/// everywhere (see [`poisons_font_basis`]).
fn stylesheet_stroke_length_font_relative(css: &str, property: &str) -> Option<&'static str> {
    let css = strip_css_comments(css);
    css.split([';', '{', '}'])
        .filter_map(|chunk| chunk.split_once(':'))
        .filter(|(name, _)| trim_svg_whitespace(name).eq_ignore_ascii_case(property))
        .find_map(|(_, value)| has_font_relative_unit(value))
}

fn stylesheet_stroke_width_font_relative(css: &str) -> Option<&'static str> {
    stylesheet_stroke_length_font_relative(css, "stroke-width")
}

fn stylesheet_stroke_dasharray_font_relative(css: &str) -> Option<&'static str> {
    stylesheet_stroke_length_font_relative(css, "stroke-dasharray")
}

fn stylesheet_stroke_dashoffset_font_relative(css: &str) -> Option<&'static str> {
    stylesheet_stroke_length_font_relative(css, "stroke-dashoffset")
}

/// Whether a sheet's `font-size` (or `font` shorthand) declaration would set
/// an `em` basis this build cannot reproduce.
fn stylesheet_font_size_poison(css: &str) -> Option<&'static str> {
    let css = strip_css_comments(css);
    css.split([';', '{', '}'])
        .filter_map(|chunk| chunk.split_once(':'))
        .filter(|(name, _)| {
            let name = trim_svg_whitespace(name);
            name.eq_ignore_ascii_case("font-size") || name.eq_ignore_ascii_case("font")
        })
        .find_map(|(_, value)| poisons_font_basis(value))
}

/// Remove `/* … */` comments so a property name split by one becomes
/// contiguous, exactly as it is to the CSS tokenizer. An unterminated comment
/// runs to the end of the fragment, which is also what CSS says.
fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// Whether a CSS declaration fragment names one exact property after comments
/// are removed. Property names are ASCII-case-insensitive; escaped names are
/// refused earlier by [`unrepresented_property`] rather than decoded here.
fn css_declares_property(css: &str, property: &str) -> bool {
    let css = strip_css_comments(css);
    css.split([';', '{', '}'])
        .filter_map(|chunk| chunk.split_once(':'))
        .any(|(name, _)| trim_svg_whitespace(name).eq_ignore_ascii_case(property))
}

/// The font-size quantizer at the pinned Stylo revision.
///
/// This is a patrol shadow only: it never supplies a value to shaping. The
/// source profile below rejects a direct value whose authored binary32 would
/// be changed here, before the computed-value read can mistake the bucket for
/// the author's value. The wider-bin probe at 5120 is the discriminating
/// witness: an authored 5119 becomes 5120 in this build and painted 149 wrong
/// pixels while passing the old multiple-of-five check.
fn pinned_stylo_font_size_quantization(size: f32) -> f32 {
    const BITS_TO_DROP: u32 = 14;
    const SCALE_PLUS_ONE: f32 = ((1 << BITS_TO_DROP) + 1) as f32;
    const LIMIT: f32 = f32::MAX / SCALE_PLUS_ONE;
    if size >= LIMIT {
        return LIMIT;
    }
    let d = size * SCALE_PLUS_ONE;
    let t = d - size;
    d - t
}

/// Why one authored font-size source is outside the v1 text source profile.
///
/// The computed longhand is not enough evidence: its environment is pinned
/// to a 1280×720 device and placeholder font metrics, and Stylo quantizes the
/// result before [`compile_text`] reads it. Chromium instead resolves against
/// the SVG viewport and declared font. Until those environments and source
/// provenance are carried, this patrol admits only a direct finite
/// non-negative unitless/`px` value that is invariant under the cascade's
/// quantizer, plus transparent `inherit`/`unset`. The existing numeric-domain
/// gate still independently requires the resulting size to be an integer
/// multiple of five. Every wider unit/value family has its own unchecked
/// checklist row.
fn text_font_size_source_refusal(value: &str, allow_unitless: bool) -> Option<String> {
    let without_comments = strip_css_comments(value);
    let source = trim_svg_whitespace(&without_comments);
    let lower = source.to_ascii_lowercase();

    if matches!(lower.as_str(), "inherit" | "unset") {
        return None;
    }
    if let Some(unit) = has_unit_without_a_basis(source) {
        return Some(format!(
            "authored font-size basis uses {unit}, which this cascade cannot resolve against the SVG text environment"
        ));
    }
    if lower.contains("var(") {
        return Some(
            "authored font-size resolves through var(), whose source provenance this text patrol cannot follow"
                .to_string(),
        );
    }
    if source.contains('\\') {
        return Some(
            "authored font-size carries a CSS escape whose source spelling this text patrol cannot prove"
                .to_string(),
        );
    }

    let number = if let Some(number) = lower.strip_suffix("px") {
        trim_svg_whitespace(number)
    } else if allow_unitless {
        source
    } else {
        return Some(format!(
            "authored font-size {source:?} is outside the direct px source profile"
        ));
    };
    let Some(source_f64) = number.parse::<f64>().ok().filter(|value| value.is_finite()) else {
        return Some(format!(
            "authored font-size {source:?} is outside the direct number/px source profile"
        ));
    };
    let Some(source_f32) = number.parse::<f32>().ok().filter(|value| value.is_finite()) else {
        return Some(format!(
            "authored font-size {source:?} is outside the finite binary32 source profile"
        ));
    };
    if source_f64 < 0.0 || source_f32 < 0.0 {
        return Some(format!(
            "authored font-size {source:?} is negative and outside the text source profile"
        ));
    }
    if f64::from(source_f32) != source_f64 {
        return Some(format!(
            "authored font-size {source:?} loses decimal provenance before the numeric-domain check"
        ));
    }
    if pinned_stylo_font_size_quantization(source_f32).to_bits() != source_f32.to_bits() {
        return Some(format!(
            "authored font-size {source:?} changes under Stylo font-size quantization before the numeric-domain check"
        ));
    }
    None
}

const TEXT_FACE_DESCRIPTOR_PROPERTIES: [&str; 3] = ["font-weight", "font-style", "font-stretch"];

fn text_face_descriptor_source_refusal(property: &str, value: &str) -> Option<String> {
    let without_comments = strip_css_comments(value);
    let source = trim_svg_whitespace(&without_comments);
    let source = match source.rsplit_once('!') {
        Some((value, important))
            if trim_svg_whitespace(important).eq_ignore_ascii_case("important") =>
        {
            trim_svg_whitespace(value)
        }
        _ => source,
    };
    let lower = source.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ) {
        return None;
    }

    match property {
        "font-weight" => {
            if matches!(lower.as_str(), "normal" | "bold" | "bolder" | "lighter") {
                return None;
            }
            if !source.is_empty()
                && source.bytes().all(|byte| byte.is_ascii_digit())
                && source
                    .parse::<u16>()
                    .is_ok_and(|weight| (1..=1000).contains(&weight))
            {
                return None;
            }
            Some(format!(
                "authored font-weight source {source:?} is outside T5b's integral static face-descriptor profile"
            ))
        }
        "font-style" => {
            if matches!(lower.as_str(), "normal" | "italic") {
                return None;
            }
            Some(format!(
                "authored font-style source {source:?} is outside T5b's normal/italic static face-descriptor profile"
            ))
        }
        "font-stretch" => {
            if matches!(
                lower.as_str(),
                "ultra-condensed"
                    | "extra-condensed"
                    | "condensed"
                    | "semi-condensed"
                    | "normal"
                    | "semi-expanded"
                    | "expanded"
                    | "extra-expanded"
                    | "ultra-expanded"
                    | "50%"
                    | "62.5%"
                    | "75%"
                    | "87.5%"
                    | "100%"
                    | "112.5%"
                    | "125%"
                    | "150%"
                    | "200%"
            ) {
                return None;
            }
            Some(format!(
                "authored font-stretch source {source:?} crosses T5b's source-precision boundary and is outside its nine exact static face-descriptor points"
            ))
        }
        _ => None,
    }
}

fn patrol_text_face_descriptor_attributes(
    element: HtmlElement<'_>,
    element_name: &str,
) -> Result<(), CompileError> {
    for property in TEXT_FACE_DESCRIPTOR_PROPERTIES {
        if let Some(value) = get_attr(element, property)
            && let Some(reason) = text_face_descriptor_source_refusal(property, &value)
        {
            return Err(CompileError::UnsupportedStyle(format!(
                "<{element_name}> {reason}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod text_face_descriptor_source_tests {
    use super::text_face_descriptor_source_refusal;

    #[test]
    fn exact_static_descriptor_sources_are_the_only_admitted_profile() {
        for (property, values) in [
            (
                "font-weight",
                &["1", "400", "1000", "normal", "bold", "bolder", "lighter"][..],
            ),
            (
                "font-style",
                &["normal", "italic", "INITIAL", "inherit"][..],
            ),
            (
                "font-stretch",
                &[
                    "ultra-condensed",
                    "condensed",
                    "normal",
                    "ultra-expanded",
                    "62.5%",
                    "75%",
                    "112.5%",
                    "200%",
                ][..],
            ),
        ] {
            for value in values {
                assert_eq!(
                    text_face_descriptor_source_refusal(property, value),
                    None,
                    "{property}: {value}"
                );
            }
        }
    }

    #[test]
    fn wider_numeric_function_and_oblique_sources_refuse_before_the_cascade_bucket() {
        for (property, values) in [
            (
                "font-weight",
                &["0", "1001", "400.5", "4e2", "calc(700)", "var(--w)"][..],
            ),
            ("font-style", &["oblique", "oblique 23deg", "var(--s)"][..]),
            (
                "font-stretch",
                &["74.999%", "80%", "calc(75%)", "var(--s)"][..],
            ),
        ] {
            for value in values {
                let reason = text_face_descriptor_source_refusal(property, value)
                    .unwrap_or_else(|| panic!("{property}: {value} must refuse"));
                assert!(
                    reason.contains(property) && reason.contains("face-descriptor"),
                    "{property}: {value}: {reason}"
                );
            }
        }
    }
}

/// First text-layout declaration in a CSS fragment that this source profile
/// cannot honor. A style sheet is deliberately scanned without selector
/// matching: when a visible text run exists, over-refusing an unrelated rule
/// is safer than letting a matching rule silently reshape it.
fn text_css_source_refusal(css: &str) -> Option<String> {
    // This patrol is intentionally a classifier, not a second CSS parser. An
    // escape can hide a property name or value token, and a comment opener in
    // quoted text is data to the CSS tokenizer but would fool the coarse
    // comment stripper below into deleting later declarations. Reject both
    // ambiguous source shapes before scanning; every direction is one-way.
    if css.contains('\\') {
        return Some(
            "text CSS carries an escape whose property and value identities this patrol cannot prove"
                .to_string(),
        );
    }
    if (css.contains('\'') || css.contains('"')) && (css.contains("/*") || css.contains("*/")) {
        return Some(
            "text CSS mixes quoted text and CSS comment delimiters, which this source patrol cannot classify"
                .to_string(),
        );
    }
    let css = strip_css_comments(css);
    for chunk in css.split([';', '{', '}']) {
        let Some((name, value)) = chunk.split_once(':') else {
            continue;
        };
        let name = trim_svg_whitespace(name).to_ascii_lowercase();
        if name.eq_ignore_ascii_case("font-size") {
            if let Some(reason) = text_font_size_source_refusal(value, false) {
                return Some(reason);
            }
            continue;
        }
        if TEXT_FACE_DESCRIPTOR_PROPERTIES.contains(&name.as_str()) {
            if let Some(reason) = text_face_descriptor_source_refusal(&name, value) {
                return Some(reason);
            }
            continue;
        }
        if TEXT_CASCADE_PROPERTIES_NOT_CONSUMED.contains(&name.as_str()) {
            return Some(format!(
                "text layout property {name} is represented or browser-consumed but not carried by the current text oracle"
            ));
        }
    }
    None
}

/// Patrol every authored text-semantic ingress before shaping.
///
/// Presentation attributes and style declarations inherit down the ancestor
/// chain. A sheet can match any member of that chain, so it is scanned from
/// the document root. This is intentionally a refusal patrol, never a second
/// cascade: the one Stylo cascade still decides every admitted value.
fn patrol_text_authored_semantics(el: HtmlElement<'_>) -> Result<(), CompileError> {
    let mut root = el;
    let mut ancestor = Some(el);
    while let Some(element) = ancestor {
        patrol_text_face_descriptor_attributes(element, "text")?;
        if let Some(value) = get_attr(element, "font-size")
            && let Some(reason) = text_font_size_source_refusal(&value, true)
        {
            return Err(CompileError::UnsupportedStyle(format!("<text> {reason}")));
        }
        if element.node_id() != el.node_id()
            && let Some(attribute) = TEXT_ANCESTOR_ATTRIBUTES_NOT_CONSUMED
                .iter()
                .find(|attribute| get_attr(element, attribute).is_some())
        {
            return Err(CompileError::UnsupportedStyle(format!(
                "text layout presentation attribute {attribute} in the ancestor chain is not carried by the current text oracle"
            )));
        }
        if let Some(style) = get_attr(element, "style")
            && let Some(reason) = text_css_source_refusal(&style)
        {
            return Err(CompileError::UnsupportedStyle(format!("<text> {reason}")));
        }
        root = element;
        ancestor = element.traversal_parent();
    }

    let mut stack = vec![root];
    while let Some(element) = stack.pop() {
        if element.local_name_string() == "style" {
            let mut sheet = String::new();
            for child_id in &element.dom_node().children {
                if let DemoNodeData::Text(text) = &element.dom().node(*child_id).data {
                    sheet.push_str(text);
                }
            }
            if let Some(reason) = text_css_source_refusal(&sheet) {
                return Err(CompileError::UnsupportedStyle(format!(
                    "<text> stylesheet {reason}"
                )));
            }
        }
        let mut child = element.first_element_child();
        while let Some(c) = child {
            stack.push(c);
            child = c.next_element_sibling();
        }
    }
    Ok(())
}

/// Enforce rung A's final-device numeric domain on the complete local→frame
/// mapping. The ratified first profile admits identity linear mapping plus an
/// integer translation only. Checking the composed CTM (not authored
/// transform syntax) correctly admits cancelling ancestors and includes
/// viewBox and `<use>` placement in the same decision.
fn patrol_text_final_ctm(transform: AffineTransform) -> Result<(), CompileError> {
    let [[a, c, tx], [b, d, ty]] = transform.matrix;
    let integer_translation = tx.fract() == 0.0 && ty.fract() == 0.0;
    if a == 1.0 && b == 0.0 && c == 0.0 && d == 1.0 && integer_translation {
        return Ok(());
    }
    Err(CompileError::UnsupportedStyle(format!(
        "text final CTM {transform:?} is outside the admitted numeric domain; rung A admits only identity linear mapping with integer device translation"
    )))
}

/// Patrol an element's authored `style` attribute for a declaration the
/// cascade drops but Chromium paints with.
fn patrol_style_attribute(
    element: HtmlElement<'_>,
    element_name: &str,
) -> Result<(), CompileError> {
    if let Some(style) = get_attr(element, "style")
        && let Some(property) = unrepresented_property(&style)
    {
        return Err(CompileError::UnsupportedStyle(format!(
            "style attribute on <{element_name}> declares {property}, which this cascade \
             does not represent"
        )));
    }
    Ok(())
}

/// Every reason a `<style>` element in the document forces a departure, each
/// with the sheet's structural path.
///
/// Two scans, because a sheet can go wrong in two ways. It can declare a
/// property the cascade drops but Chromium paints with, and it can declare one
/// the cascade *keeps* but resolves against a basis this build lacks — a
/// `stroke-width` in `ex` or `vw`. The second was the leak this scan was added
/// for: [`patrol_stroke_width_units`] catches those units on the presentation
/// attribute and the `style` attribute, but a sheet is not attributable to an
/// element, so the same declaration rendered at a silently wrong width from a
/// sheet while both attribute spellings refused by name.
///
/// A stylesheet is not attributable to one element without running selector
/// matching, so the caller treats each finding as document-level: strict
/// refuses on the first, best-effort declares them all and renders. All of
/// them, not just the first — a second sheet declaring a different property
/// would otherwise render as-absent with nothing said.
///
/// The walk is iterative. A recursive one would be a second descent over the
/// same tree the compiler bounds, and it runs *before* the compiler, so a
/// deep document would exhaust the stack here instead of reaching the
/// compiler's explicit refusal.
///
/// The sheet text is **concatenated across every text child**, which is what
/// the cascade compiles (`csscascade::cascade::collect_author_styles`) and what
/// a browser's `textContent` yields. Scanning each text node separately let a
/// comment node inside `<style>` split a declaration across two nodes — the
/// concatenated sheet was valid to Chromium while neither fragment named a
/// listed property (measured). Whatever is in force is what must be patrolled.
fn stylesheet_findings(root: HtmlElement<'_>) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut blend_declaration = false;
    let mut keyframe_sheets = Vec::new();
    // A sheet can declare a stroke-width in `em`/`rem` — an admitted unit whose
    // font-size basis may be poisoned anywhere: in the same sheet, another
    // sheet, or an element's own attributes. The walk visits all of them, so
    // both halves are collected and judged after it.
    let mut sheet_width_font_relative: Option<(&'static str, String)> = None;
    let mut sheet_dasharray_font_relative: Option<(&'static str, String)> = None;
    let mut sheet_dashoffset_font_relative: Option<(&'static str, String)> = None;
    let mut font_poison: Option<&'static str> = None;
    let mut stack = vec![(root, root.local_name_string())];
    while let Some((element, path)) = stack.pop() {
        if element.local_name_string() == "style" {
            let mut sheet = String::new();
            for child_id in &element.dom_node().children {
                if let DemoNodeData::Text(text) = &element.dom().node(*child_id).data {
                    sheet.push_str(text);
                }
            }
            blend_declaration |= css_declares_property(&sheet, "mix-blend-mode")
                || css_declares_property(&sheet, "isolation");
            if sheet.to_ascii_lowercase().contains("keyframes") {
                keyframe_sheets.push(path.clone());
            }
            if sheet.contains('\\') {
                // An escape can hide a property name or a unit from every scan
                // below (`1\76 w` is `1vw` to the tokenizer) — measured painting
                // a silent 12.8 before this finding existed.
                found.push((
                    "a stylesheet carries a CSS escape these patrols cannot read; its \
                     declarations cannot be checked by name"
                        .to_string(),
                    path.clone(),
                ));
            }
            if let Some(property) = unrepresented_property(&sheet) {
                found.push((
                    format!(
                        "a stylesheet declares {property}, which this cascade does not \
                         represent; elements it matches render without it"
                    ),
                    path.clone(),
                ));
            }
            if let Some(unit) = stylesheet_stroke_width_unit(&sheet) {
                found.push((
                    format!(
                        "a stylesheet declares a stroke-width in {unit}, which needs a basis \
                         this cascade does not have; elements it matches render at the wrong \
                         width"
                    ),
                    path.clone(),
                ));
            }
            if stylesheet_stroke_width_var(&sheet) {
                found.push((
                    "a stylesheet declares a stroke-width through var(), an indirection this \
                     patrol cannot follow; elements it matches may render at the wrong width"
                        .to_string(),
                    path.clone(),
                ));
            }
            if let Some(unit) = stylesheet_stroke_dasharray_unit(&sheet) {
                found.push((
                    format!(
                        "a stylesheet declares a stroke-dasharray in {unit}, which needs a \
                         basis this cascade does not have; elements it matches render the \
                         wrong dash cycle"
                    ),
                    path.clone(),
                ));
            }
            if stylesheet_stroke_dasharray_var(&sheet) {
                found.push((
                    "a stylesheet declares a stroke-dasharray through var(), an indirection \
                     this patrol cannot follow; elements it matches may render the wrong dash \
                     cycle"
                        .to_string(),
                    path.clone(),
                ));
            }
            if let Some(unit) = stylesheet_stroke_dashoffset_unit(&sheet) {
                found.push((
                    format!(
                        "a stylesheet declares a stroke-dashoffset in {unit}, which needs a \
                         basis this cascade does not have; elements it matches render the \
                         wrong dash phase"
                    ),
                    path.clone(),
                ));
            }
            if stylesheet_stroke_dashoffset_var(&sheet) {
                found.push((
                    "a stylesheet declares a stroke-dashoffset through var(), an indirection \
                     this patrol cannot follow; elements it matches may render the wrong dash \
                     phase"
                        .to_string(),
                    path.clone(),
                ));
            }
            if sheet_width_font_relative.is_none()
                && let Some(unit) = stylesheet_stroke_width_font_relative(&sheet)
            {
                sheet_width_font_relative = Some((unit, path.clone()));
            }
            if sheet_dasharray_font_relative.is_none()
                && let Some(unit) = stylesheet_stroke_dasharray_font_relative(&sheet)
            {
                sheet_dasharray_font_relative = Some((unit, path.clone()));
            }
            if sheet_dashoffset_font_relative.is_none()
                && let Some(unit) = stylesheet_stroke_dashoffset_font_relative(&sheet)
            {
                sheet_dashoffset_font_relative = Some((unit, path.clone()));
            }
            if font_poison.is_none() {
                font_poison = stylesheet_font_size_poison(&sheet);
            }
        }
        if let Some(style) = get_attr(element, "style") {
            blend_declaration |= css_declares_property(&style, "mix-blend-mode")
                || css_declares_property(&style, "isolation");
        }
        if font_poison.is_none() {
            for text in [
                get_attr(element, "font-size"),
                get_attr(element, "style")
                    .filter(|style| style.to_ascii_lowercase().contains("font")),
            ]
            .into_iter()
            .flatten()
            {
                font_poison = poisons_font_basis(&text);
                if font_poison.is_some() {
                    break;
                }
            }
        }
        let mut ordinals = HashMap::<String, usize>::new();
        let mut children = Vec::new();
        let mut child = element.first_element_child();
        while let Some(c) = child {
            let tag = c.local_name_string();
            let ordinal = ordinals.entry(tag.clone()).or_default();
            *ordinal += 1;
            children.push((c, format!("{path}/{tag}[{ordinal}]")));
            child = c.next_element_sibling();
        }
        // Depth-first in document order: the stack pops in reverse.
        stack.extend(children.into_iter().rev());
    }
    // Static cascade does not apply CSS animation values. Do not match a
    // second selector tree: keyframes and blend declarations anywhere can
    // meet through custom properties, including an HTML-head stylesheet.
    if blend_declaration {
        for path in keyframe_sheets {
            found.push(("CSS keyframes with mix-blend-mode/isolation need the animated group-composition profile".to_string(), path));
        }
    }
    if let (Some((unit, path)), Some(poison)) = (sheet_width_font_relative, font_poison) {
        found.push((
            format!(
                "a stylesheet declares a stroke-width in {unit} while an authored font-size \
                 carries {poison}; the em basis cannot be trusted and elements it matches may \
                 render at the wrong width"
            ),
            path,
        ));
    }
    if let (Some((unit, path)), Some(poison)) = (sheet_dasharray_font_relative, font_poison) {
        found.push((
            format!(
                "a stylesheet declares a stroke-dasharray in {unit} while an authored \
                 font-size carries {poison}; the em basis cannot be trusted and elements it \
                 matches may render the wrong dash cycle"
            ),
            path,
        ));
    }
    if let (Some((unit, path)), Some(poison)) = (sheet_dashoffset_font_relative, font_poison) {
        found.push((
            format!(
                "a stylesheet declares a stroke-dashoffset in {unit} while an authored \
                 font-size carries {poison}; the em basis cannot be trusted and elements it \
                 matches may render the wrong dash phase"
            ),
            path,
        ));
    }
    found
}

fn patrol_rendering_attributes(
    element: HtmlElement<'_>,
    element_name: &str,
    extra: &[&str],
) -> Result<(), CompileError> {
    patrol_rendering_attributes_except(element, element_name, extra, &[])
}

fn patrol_rendering_attributes_except(
    element: HtmlElement<'_>,
    element_name: &str,
    extra: &[&str],
    admitted: &[&str],
) -> Result<(), CompileError> {
    if let DemoNodeData::Element(e) = &element.dom_node().data {
        for a in &e.attrs {
            let local = a.name.local.as_ref();
            if (RENDERING_ATTRIBUTES_NOT_CONSUMED.contains(&local) || extra.contains(&local))
                && !admitted.contains(&local)
            {
                return Err(CompileError::UnsupportedAttribute {
                    element: element_name.to_string(),
                    attr: local.to_string(),
                });
            }
        }
    }
    Ok(())
}

/// Patrol the cascaded properties a stylesheet or `style` attribute could
/// smuggle past the attribute patrol and the painter would otherwise
/// silently ignore. The patrolled set is enumerated — `opacity`,
/// `display: none`, `visibility`, and (for shapes) `stroke` paint, beside
/// the typed `fill`/`fill-opacity` reads in [`resolve_fill`]. Cascaded
/// properties beyond this enumeration remain a named open boundary of the
/// slice, not a covered claim.
///
/// `include_css_sizing` patrols cascaded `width`/`height` only where SVG2's
/// geometry-property applicability table makes them geometry — of the
/// admitted elements, the root `<svg>` and `<rect>`; on
/// `<circle>`/`<ellipse>` both properties are
/// inert in Chromium, so a cascaded value there is not a smuggled size and
/// must not over-refuse. The geometry properties that *do* apply to those
/// elements (`cx`/`cy`/`r`/`rx`/`ry`) do not exist as longhands in the
/// pinned servo-mode Stylo build (`engine = "gecko"`-gated, like the bare
/// `x`/`y` longhands) — they stay inside the named open boundary above.
/// What the cascaded values decide about an element's participation in the
/// frame — the visibility rung's consumed pair, beside the patrols that
/// still refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RenderDisposition {
    /// The element participates normally.
    Renders,
    /// `visibility: hidden | collapse` (identical for shapes — measured):
    /// the element's own paint is off, and that is the whole effect.
    /// `visibility` inherits, so a descendant whose computed value is
    /// `visible` un-hides itself (measured) — the walk therefore still
    /// descends; each element's *own* computed value decides its node.
    HiddenPaint,
    /// `display: none`: the element generates no box, so the whole subtree
    /// is pruned — a `visibility: visible` descendant stays gone
    /// (measured). Nothing else about the element matters.
    PrunedSubtree,
}

/// What the disposition-and-opacity patrol reads for one element: whether
/// it renders at all, and its own computed `opacity` — clamped to [0, 1]
/// exactly as Chromium uses it (measured: `1.5` paints opaque, `-0.5`
/// paints nothing). The caller decides what the opacity means at its
/// level: a shape or container folds or scopes it (the group-scope rung),
/// while the root scopes the complete SVG-local item stream.
struct ComputedPatrol {
    disposition: RenderDisposition,
    opacity: f32,
}

/// The computed group fact, not a second declaration parser. CSS attribute
/// lookalikes are deliberately absent from the presentation-hint inventory.
fn computed_blend_scope(element: HtmlElement<'_>) -> Result<Option<ScopeBlend>, CompileError> {
    let data = element
        .borrow_data()
        .ok_or(CompileError::MissingComputedStyle)?;
    let style = data.styles.primary();
    let mode = match style.clone_mix_blend_mode() {
        StyloBlend::Normal => ScopeBlendMode::Normal,
        StyloBlend::Multiply => ScopeBlendMode::Multiply,
        StyloBlend::Screen => ScopeBlendMode::Screen,
        other => {
            return Err(CompileError::UnsupportedStyle(format!(
                "mix-blend-mode {other:?} is outside the admitted normal/multiply/screen group profile"
            )));
        }
    };
    if mode == ScopeBlendMode::Normal && style.clone_isolation() == StyloIsolation::Auto {
        return Ok(None);
    }
    let tag = element.local_name_string();
    if !matches!(
        tag.as_str(),
        "svg"
            | "g"
            | "a"
            | "use"
            | "rect"
            | "circle"
            | "ellipse"
            | "line"
            | "path"
            | "polyline"
            | "polygon"
    ) {
        return Err(CompileError::UnsupportedStyle(format!(
            "mix-blend-mode/isolation on <{tag}> needs its own source composition profile"
        )));
    }
    let opacity = style.clone_opacity().clamp(0.0, 1.0);
    Ok(Some(ScopeBlend::new(
        mode,
        if opacity > 0.0 && opacity < 1.0 {
            Some(ScopeOpacity::new(opacity).expect("checked computed opacity"))
        } else {
            None
        },
    )))
}

#[derive(Debug, Clone, Copy)]
enum MeasuredGeometry {
    /// An admitted subtree whose geometry is known to be empty.
    Empty,
    /// A complete geometry box.
    Rect(Rectangle),
    /// A subtree containing geometry this prepass cannot measure. This is
    /// deliberately distinct from `Empty`: using the admitted siblings'
    /// partial union would silently move a context gradient.
    Unknown,
}

impl MeasuredGeometry {
    fn include(&mut self, next: Self) {
        *self = match (*self, next) {
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            (Self::Empty, other) | (other, Self::Empty) => other,
            (Self::Rect(current), Self::Rect(next)) => Self::Rect(math2::union(&[current, next])),
        };
    }

    fn transformed(self, transform: AffineTransform) -> Self {
        match self {
            Self::Empty => Self::Empty,
            Self::Rect(rect) => Self::Rect(measured_geometry_box(rect, transform)),
            Self::Unknown => Self::Unknown,
        }
    }

    fn reference_box(self) -> Option<Rectangle> {
        match self {
            Self::Empty => Some(Rectangle::empty()),
            Self::Rect(rect) => Some(rect),
            Self::Unknown => None,
        }
    }
}

/// Chromium defines a context element's object box from each descendant's
/// transformed *local AABB*, including for rotated/skewed curves. That is not
/// the tight affine bounds of the rendered curve; the capability probe's
/// tight-bounds controls discriminate this rule.
fn measured_geometry_box(geometry: Rectangle, transform: AffineTransform) -> Rectangle {
    math2::rect_transform(geometry, &transform)
}

/// Paint-independent geometry inventory shared by context paint and geometric
/// clipping. Each entry is in the element's own user space, before that
/// element's computed transform (and, for `<use>`, before its `x`/`y`
/// translation). Visibility and opacity do not remove geometry;
/// `display:none` does.
///
/// Keeping one inventory is load-bearing: an object-bounding-box gradient and
/// an object-bounding-box clip on the same target must not learn two different
/// boxes from two walks.
#[derive(Default)]
struct GeometryMeasurements {
    /// Expanded `<use>` boxes consumed by context paint.
    use_boxes: HashMap<NodeId, Option<Rectangle>>,
    /// The fill-geometry box of every renderable element in its own user space.
    effect_boxes: HashMap<NodeId, Option<Rectangle>>,
}

fn measure_geometry(
    svg: HtmlElement<'_>,
    values: &EffectiveValues,
    bases: PercentBases,
    fonts: &textlayout::Environment,
    override_skips: &HashMap<NodeId, String>,
) -> Result<GeometryMeasurements, CompileError> {
    let mut measurements = GeometryMeasurements::default();
    measure_use_boxes_in_subtree(
        svg,
        values,
        bases,
        fonts,
        override_skips,
        &mut measurements.use_boxes,
        0,
    )?;
    measure_effect_boxes_in_subtree(
        svg,
        values,
        bases,
        fonts,
        override_skips,
        &mut measurements.effect_boxes,
        0,
    )?;
    Ok(measurements)
}

/// Preserve the context-paint rung's indexing law: each `<use>` is measured
/// independently, and an error inside one expansion prevents later nested
/// uses in that expansion from acquiring a misleading partial box.
fn measure_use_boxes_in_subtree(
    parent: HtmlElement<'_>,
    values: &EffectiveValues,
    bases: PercentBases,
    fonts: &textlayout::Environment,
    override_skips: &HashMap<NodeId, String>,
    boxes: &mut HashMap<NodeId, Option<Rectangle>>,
    depth: usize,
) -> Result<(), CompileError> {
    if depth >= MAX_CONTAINER_DEPTH {
        return Err(CompileError::ContainerTooDeep(MAX_CONTAINER_DEPTH));
    }
    let mut child = parent.first_element_child();
    while let Some(el) = child {
        let tag = el.local_name_string();
        if override_skips.contains_key(&el.node_id()) {
            child = el.next_element_sibling();
            continue;
        }
        if tag == "defs" {
            let _ = measure_use_boxes_in_subtree(
                el,
                values,
                bases,
                fonts,
                override_skips,
                boxes,
                depth + 1,
            );
            child = el.next_element_sibling();
            continue;
        }
        if tag == "mask" {
            // The resource contributes no box where it is authored, but its
            // descendants may contain `<use>` targets needed when the mask is
            // compiled lazily for a referencing element.
            let _ = measure_use_boxes_in_subtree(
                el,
                values,
                bases,
                fonts,
                override_skips,
                boxes,
                depth + 1,
            );
            child = el.next_element_sibling();
            continue;
        }
        if tag == "filter" {
            child = el.next_element_sibling();
            continue;
        }
        if is_non_rendering_element(&tag)
            || is_animation_element(&tag)
            || tag == "clipPath"
            || tag == "linearGradient"
            || tag == "radialGradient"
            || tag == "pattern"
            || tag == "marker"
        {
            child = el.next_element_sibling();
            continue;
        }
        let Some(data) = el.borrow_data() else {
            return Err(CompileError::MissingComputedStyle);
        };
        let display_none = data.styles.primary().clone_display().is_none();
        drop(data);
        if display_none {
            child = el.next_element_sibling();
            continue;
        }
        if tag == "use" {
            let measured = match measure_subtree_geometry(
                el,
                values,
                bases,
                fonts,
                override_skips,
                boxes,
                AffineTransform::identity(),
                depth + 1,
            ) {
                Ok(measured) => measured.reference_box(),
                Err(_) => None,
            };
            boxes.insert(el.node_id(), measured);
        } else if tag == "svg" {
            // A nested viewport changes the percentage basis for every use
            // below it. Failure remains owned by the viewport's compiler
            // position; this indexing prepass never promotes it to a
            // document-level error.
            if let Ok(viewport) = nested_viewport_geometry(el, values, bases)
                && viewport.renders
            {
                let _ = measure_use_boxes_in_subtree(
                    el,
                    values,
                    viewport.child_bases,
                    fonts,
                    override_skips,
                    boxes,
                    depth + 1,
                );
            }
        } else {
            // A nested use is indexed independently. An unrelated malformed
            // or unsupported subtree cannot make a context-free document fail
            // merely because the prepass saw it.
            let _ = measure_use_boxes_in_subtree(
                el,
                values,
                bases,
                fonts,
                override_skips,
                boxes,
                depth + 1,
            );
        }
        child = el.next_element_sibling();
    }
    Ok(())
}

/// Index the local fill-geometry box of every possible clip target without
/// mutating the context-paint use table above. A malformed target becomes an
/// unknown box; its ordinary compiler position still owns the actual refusal.
fn measure_effect_boxes_in_subtree(
    parent: HtmlElement<'_>,
    values: &EffectiveValues,
    bases: PercentBases,
    fonts: &textlayout::Environment,
    override_skips: &HashMap<NodeId, String>,
    effect_boxes: &mut HashMap<NodeId, Option<Rectangle>>,
    depth: usize,
) -> Result<(), CompileError> {
    if depth >= MAX_CONTAINER_DEPTH {
        return Err(CompileError::ContainerTooDeep(MAX_CONTAINER_DEPTH));
    }
    let mut child = parent.first_element_child();
    while let Some(el) = child {
        let tag = el.local_name_string();
        if override_skips.contains_key(&el.node_id()) {
            effect_boxes.insert(el.node_id(), Some(Rectangle::empty()));
            child = el.next_element_sibling();
            continue;
        }
        if tag == "defs" {
            let _ = measure_effect_boxes_in_subtree(
                el,
                values,
                bases,
                fonts,
                override_skips,
                effect_boxes,
                depth + 1,
            );
            child = el.next_element_sibling();
            continue;
        }
        if tag == "mask" {
            // Index potential mask-source targets without letting the
            // never-rendered resource contribute to any authored parent box.
            let _ = measure_effect_boxes_in_subtree(
                el,
                values,
                bases,
                fonts,
                override_skips,
                effect_boxes,
                depth + 1,
            );
            child = el.next_element_sibling();
            continue;
        }
        if tag == "filter" {
            child = el.next_element_sibling();
            continue;
        }
        if is_non_rendering_element(&tag)
            || is_animation_element(&tag)
            || tag == "clipPath"
            || tag == "linearGradient"
            || tag == "radialGradient"
            || tag == "pattern"
            || tag == "marker"
        {
            child = el.next_element_sibling();
            continue;
        }
        let Some(data) = el.borrow_data() else {
            return Err(CompileError::MissingComputedStyle);
        };
        let display_none = data.styles.primary().clone_display().is_none();
        drop(data);
        if display_none {
            effect_boxes.insert(el.node_id(), Some(Rectangle::empty()));
            child = el.next_element_sibling();
            continue;
        }

        let nested_viewport = if tag == "svg" {
            nested_viewport_geometry(el, values, bases).ok()
        } else {
            None
        };
        let measured = if let Some(viewport) = nested_viewport {
            if viewport.renders {
                let mut scratch_use_boxes = HashMap::new();
                measure_subtree_geometry(
                    el,
                    values,
                    viewport.child_bases,
                    fonts,
                    override_skips,
                    &mut scratch_use_boxes,
                    AffineTransform::identity(),
                    depth + 1,
                )
            } else {
                Ok(MeasuredGeometry::Empty)
            }
        } else if tag == "svg" {
            Err(CompileError::UnsupportedSizing(
                "nested <svg> geometry could not be measured".to_string(),
            ))
        } else if matches!(tag.as_str(), "g" | "a" | "use") {
            let mut scratch_use_boxes = HashMap::new();
            measure_subtree_geometry(
                el,
                values,
                bases,
                fonts,
                override_skips,
                &mut scratch_use_boxes,
                AffineTransform::identity(),
                depth + 1,
            )
        } else {
            measure_leaf_geometry(el, values, bases, fonts)
        };
        effect_boxes.insert(
            el.node_id(),
            measured.ok().and_then(MeasuredGeometry::reference_box),
        );

        if matches!(tag.as_str(), "g" | "a" | "use" | "svg") {
            let child_bases = nested_viewport.map_or(bases, |viewport| viewport.child_bases);
            let _ = measure_effect_boxes_in_subtree(
                el,
                values,
                child_bases,
                fonts,
                override_skips,
                effect_boxes,
                depth + 1,
            );
        }
        child = el.next_element_sibling();
    }
    Ok(())
}

fn measure_subtree_geometry(
    parent: HtmlElement<'_>,
    values: &EffectiveValues,
    bases: PercentBases,
    fonts: &textlayout::Environment,
    override_skips: &HashMap<NodeId, String>,
    boxes: &mut HashMap<NodeId, Option<Rectangle>>,
    transform: AffineTransform,
    depth: usize,
) -> Result<MeasuredGeometry, CompileError> {
    if depth >= MAX_CONTAINER_DEPTH {
        return Err(CompileError::ContainerTooDeep(MAX_CONTAINER_DEPTH));
    }
    let mut union = MeasuredGeometry::Empty;
    let mut child = parent.first_element_child();
    while let Some(el) = child {
        let tag = el.local_name_string();
        if override_skips.contains_key(&el.node_id()) {
            child = el.next_element_sibling();
            continue;
        }
        if is_non_rendering_element(&tag)
            || is_animation_element(&tag)
            || tag == "defs"
            || tag == "clipPath"
            || tag == "mask"
            || tag == "filter"
            || tag == "linearGradient"
            || tag == "radialGradient"
            || tag == "pattern"
            || tag == "marker"
        {
            child = el.next_element_sibling();
            continue;
        }
        let Some(data) = el.borrow_data() else {
            return Err(CompileError::MissingComputedStyle);
        };
        let style: &ComputedValues = data.styles.primary();
        if style.clone_display().is_none() {
            child = el.next_element_sibling();
            continue;
        }
        drop(data);
        let next = if tag == "g" || tag == "a" {
            let own = compose_element_transform(el, transform, &tag, bases)?;
            measure_subtree_geometry(
                el,
                values,
                bases,
                fonts,
                override_skips,
                boxes,
                own,
                depth + 1,
            )?
        } else if tag == "use" {
            let use_space = compose_element_transform(el, transform, "use", bases)?;
            let x = geometry_attr_f32(el, "x", values, bases)?.unwrap_or(0.0);
            let y = geometry_attr_f32(el, "y", values, bases)?.unwrap_or(0.0);
            let child_space = AffineTransform::from_acebdf(1.0, 0.0, x, 0.0, 1.0, y);
            let local = measure_subtree_geometry(
                el,
                values,
                bases,
                fonts,
                override_skips,
                boxes,
                AffineTransform::identity(),
                depth + 1,
            )?;
            boxes.insert(el.node_id(), local.reference_box());
            local.transformed(use_space.compose(&child_space))
        } else if tag == "svg" {
            let viewport = nested_viewport_geometry(el, values, bases)?;
            if !viewport.renders {
                MeasuredGeometry::Empty
            } else {
                let element_space = compose_element_transform(el, transform, "svg", bases)?;
                let placement =
                    AffineTransform::from_acebdf(1.0, 0.0, viewport.x, 0.0, 1.0, viewport.y);
                let content_space = element_space
                    .compose(&placement)
                    .compose(&viewport.content_mapping);
                measure_subtree_geometry(
                    el,
                    values,
                    viewport.child_bases,
                    fonts,
                    override_skips,
                    boxes,
                    AffineTransform::identity(),
                    depth + 1,
                )?
                .transformed(content_space)
            }
        } else {
            let own = compose_element_transform(el, transform, &tag, bases)?;
            measure_leaf_geometry(el, values, bases, fonts)?.transformed(own)
        };
        union.include(next);
        child = el.next_element_sibling();
    }
    Ok(union)
}

fn measure_leaf_geometry(
    el: HtmlElement<'_>,
    values: &EffectiveValues,
    bases: PercentBases,
    fonts: &textlayout::Environment,
) -> Result<MeasuredGeometry, CompileError> {
    let rect = match el.local_name_string().as_str() {
        "rect" => {
            let x = geometry_attr_f32(el, "x", values, bases)?.unwrap_or(0.0);
            let y = geometry_attr_f32(el, "y", values, bases)?.unwrap_or(0.0);
            let w = box_extent(geometry_attr_f32(el, "width", values, bases)?.unwrap_or(0.0));
            let h = box_extent(geometry_attr_f32(el, "height", values, bases)?.unwrap_or(0.0));
            Rectangle::from_xywh(x, y, w, h)
        }
        "circle" => {
            let Some(r) = geometry_attr_f32(el, "r", values, bases)?.filter(|r| *r > 0.0) else {
                return Ok(MeasuredGeometry::Empty);
            };
            let cx = geometry_attr_f32(el, "cx", values, bases)?.unwrap_or(0.0);
            let cy = geometry_attr_f32(el, "cy", values, bases)?.unwrap_or(0.0);
            circle_geometry_rect(cx, cy, r)?
        }
        "ellipse" => {
            let cx = geometry_attr_f32(el, "cx", values, bases)?.unwrap_or(0.0);
            let cy = geometry_attr_f32(el, "cy", values, bases)?.unwrap_or(0.0);
            let rx = ellipse_radius(el, "rx", values, bases)?;
            let ry = ellipse_radius(el, "ry", values, bases)?;
            let (rx, ry) = match (rx, ry) {
                (Some(rx), Some(ry)) => (rx, ry),
                (Some(rx), None) => (rx, rx),
                (None, Some(ry)) => (ry, ry),
                (None, None) => (0.0, 0.0),
            };
            Rectangle::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0)
        }
        "path" => {
            let Some(value) = get_attr(el, "d") else {
                return Ok(MeasuredGeometry::Empty);
            };
            let commands = crate::svg_path::parse_path_data(&value);
            if commands.is_empty() {
                return Ok(MeasuredGeometry::Empty);
            }
            PathData::new(commands, resolve_fill_rule(el)?)
                .map_err(|error| CompileError::BadPathData {
                    element: "path".to_string(),
                    offset: 0,
                    excerpt: error.to_string(),
                })?
                .local_bounds()
        }
        "line" => {
            let x1 = geometry_attr_f32(el, "x1", values, bases)?.unwrap_or(0.0);
            let y1 = geometry_attr_f32(el, "y1", values, bases)?.unwrap_or(0.0);
            let x2 = geometry_attr_f32(el, "x2", values, bases)?.unwrap_or(0.0);
            let y2 = geometry_attr_f32(el, "y2", values, bases)?.unwrap_or(0.0);
            Rectangle::from_points(&[[x1, y1], [x2, y2]])
        }
        "polygon" | "polyline" => {
            let Some(value) = get_attr(el, "points") else {
                return Ok(MeasuredGeometry::Empty);
            };
            let points = crate::svg_path::parse_points(&value);
            if points.is_empty() {
                return Ok(MeasuredGeometry::Empty);
            }
            let points: Vec<[f32; 2]> = points.into_iter().map(|(x, y)| [x, y]).collect();
            Rectangle::from_points(&points)
        }
        // Text geometry depends on the declared oracle; re-use it only when
        // it can be resolved without changing any paint fact.
        "text" => {
            patrol_text_authored_semantics(el)?;
            let request = text_font_request(el)?;
            let mut raw = String::new();
            for child_id in &el.dom_node().children {
                match &el.dom().node(*child_id).data {
                    DemoNodeData::Text(text) => raw.push_str(text),
                    DemoNodeData::Element(_) => return Ok(MeasuredGeometry::Unknown),
                    _ => {}
                }
            }
            let content = crate::svg_text::collapse_whitespace(&raw);
            let x = geometry_attr_f32(el, "x", values, bases)?.unwrap_or(0.0);
            let y = geometry_attr_f32(el, "y", values, bases)?.unwrap_or(0.0);
            let anchor = get_attr(el, "text-anchor")
                .and_then(|value| crate::svg_text::Anchor::parse(&value))
                .unwrap_or(crate::svg_text::Anchor::Start);
            let Some(path) = crate::svg_text::resolve_text_path(
                &content,
                request.families,
                request.face_descriptor,
                request.size,
                x,
                y,
                anchor,
                fonts,
            )
            .map_err(|error| CompileError::UnsupportedStyle(error.to_string()))?
            else {
                return Ok(MeasuredGeometry::Empty);
            };
            path.local_bounds()
        }
        _ => return Ok(MeasuredGeometry::Unknown),
    };
    Ok(MeasuredGeometry::Rect(rect))
}

fn patrol_computed_style(
    element: HtmlElement<'_>,
    include_css_sizing: bool,
) -> Result<ComputedPatrol, CompileError> {
    let data = element
        .borrow_data()
        .ok_or(CompileError::MissingComputedStyle)?;
    let style: &ComputedValues = data.styles.primary();
    // Order is load-bearing: a pruned or hidden element paints nothing in
    // Chromium regardless of its other properties, so those dispositions
    // are decided before the refusing patrols — an unconsumed property on
    // an element that paints nothing must not turn a correct nothing into
    // a refusal. (`include_css_sizing` still runs below for the root: the
    // canvas contract is sizing's, not visibility's.)
    let display = style.clone_display();
    // `display: contents` generates no box but paints its children in the
    // parent's place: a container loses its transform and a shape never
    // paints. Rendering it as an ordinary element would diverge silently,
    // and pruning it would drop children Chromium paints — refuse by name.
    if display.is_contents() {
        return Err(CompileError::UnsupportedStyle(
            "display: contents is not yet consumed".to_string(),
        ));
    }
    let disposition = if display.is_none() {
        RenderDisposition::PrunedSubtree
    } else if !matches!(style.clone_visibility(), Visibility::Visible) {
        RenderDisposition::HiddenPaint
    } else {
        RenderDisposition::Renders
    };
    let opacity = style.clone_opacity().clamp(0.0, 1.0);
    if disposition == RenderDisposition::PrunedSubtree && !include_css_sizing {
        return Ok(ComputedPatrol {
            disposition,
            opacity,
        });
    }
    // Also patrol resource-root and text consumers which do not enter the
    // ordinary child walk. They must not silently discard a group fact.
    computed_blend_scope(element)?;
    // SVG2 makes width/height geometry properties where they apply: a
    // cascaded (stylesheet or style-attribute) value beats both the
    // authored attribute and the auto default in Chromium, while this
    // compiler reads geometry from attributes only. Only `fill` enters the
    // cascade as a presentation hint (csscascade's admitted set), so a
    // non-auto computed width or height here can only be a smuggled CSS
    // value — refuse it by name rather than paint at the attribute-derived
    // size. (The bare SVG geometry longhands `x`/`y`/`rx`/`ry` — and the
    // `cx`/`cy`/`r` family — do not exist in this Stylo build, so they
    // stay inside the named open boundary above and the authored-text patrol.)
    if include_css_sizing {
        let width = style.clone_width();
        if !matches!(width, Size::Auto) {
            return Err(CompileError::UnsupportedStyle(format!(
                "CSS width ({width:?}) is not yet consumed"
            )));
        }
        let height = style.clone_height();
        if !matches!(height, Size::Auto) {
            return Err(CompileError::UnsupportedStyle(format!(
                "CSS height ({height:?}) is not yet consumed"
            )));
        }
    }
    Ok(ComputedPatrol {
        disposition,
        opacity,
    })
}

/// The percentage bases of the nearest viewport (SVG2 §7.10): a shape
/// geometry percentage resolves against that viewport's user-unit extent —
/// its `viewBox` when one maps the viewport, its own extent otherwise — with
/// x-axis lengths against its width, y-axis lengths
/// against its height, and the "other" lengths (a radius, a stroke width)
/// against the normalized diagonal `sqrt(w² + h²)/√2` (measured: `10%` on
/// a 64x64 viewport paints 6.4 units). Root sizing percentages stay a
/// document-level refusal: their basis is the host window itself, a cell
/// the element-capture baker cannot express, so they graduate only with a
/// host-level oracle.
#[derive(Debug, Clone, Copy)]
struct PercentBases {
    width: f32,
    height: f32,
}

impl PercentBases {
    fn diagonal(self) -> f32 {
        (self.width * self.width + self.height * self.height).sqrt() / std::f32::consts::SQRT_2
    }

    fn axis(self, attr: &str) -> f32 {
        match attr {
            "x" | "x1" | "x2" | "cx" | "rx" | "width" => self.width,
            "y" | "y1" | "y2" | "cy" | "ry" | "height" => self.height,
            _ => self.diagonal(),
        }
    }
}

/// Producer-side facts for one direct non-root `<svg>` viewport. Nothing in
/// this structure crosses `rframe`: source geometry, the nearest percentage
/// bases, and `viewBox` have all disappeared by the time child items enter the
/// resolved frame.
#[derive(Debug, Clone, Copy)]
struct NestedViewportGeometry {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    content_mapping: AffineTransform,
    child_bases: PercentBases,
    renders: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum NestedViewBox {
    None,
    Degenerate,
    Mapped((f32, f32, f32, f32)),
}

fn nested_viewport_geometry(
    svg: HtmlElement<'_>,
    values: &EffectiveValues,
    parent_bases: PercentBases,
) -> Result<NestedViewportGeometry, CompileError> {
    let x = geometry_attr_f32(svg, "x", values, parent_bases)?.unwrap_or(0.0);
    let y = geometry_attr_f32(svg, "y", values, parent_bases)?.unwrap_or(0.0);
    let width = nested_viewport_extent(svg, "width", values, parent_bases)?;
    let height = nested_viewport_extent(svg, "height", values, parent_bases)?;

    // Chromium validates preserveAspectRatio even when no viewBox ultimately
    // contributes a mapping. Keep that grammar ownership aligned with the
    // outer viewport route.
    let par = match get_attr(svg, "preserveAspectRatio") {
        Some(value) => parse_preserve_aspect_ratio(&value)?,
        None => PreserveAspectRatio::default(),
    };
    let view_box = match get_attr(svg, "viewBox") {
        Some(value) => parse_nested_viewbox(&value)?,
        None => NestedViewBox::None,
    };
    let (content_mapping, child_bases, mapped_renders) = match view_box {
        NestedViewBox::Mapped(view_box) => (
            viewbox_to_viewport_transform((width, height), view_box, par),
            PercentBases {
                width: view_box.2,
                height: view_box.3,
            },
            true,
        ),
        NestedViewBox::None => (
            AffineTransform::identity(),
            PercentBases { width, height },
            true,
        ),
        NestedViewBox::Degenerate => (
            AffineTransform::identity(),
            PercentBases { width, height },
            false,
        ),
    };
    Ok(NestedViewportGeometry {
        x,
        y,
        width,
        height,
        content_mapping,
        child_bases,
        // A negative inner extent is an element-geometry error in SVG: the
        // viewport paints nothing, but it does not invalidate the document or
        // its siblings. Zero has the same no-render result.
        renders: width > 0.0 && height > 0.0 && mapped_renders,
    })
}

/// Missing and explicit `auto` extents both use 100% of the nearest viewport.
/// Other valid-but-unadmitted CSS length spellings continue through the
/// geometry parser's named refusal; their grammar has its own checklist rows.
fn nested_viewport_extent(
    svg: HtmlElement<'_>,
    name: &str,
    values: &EffectiveValues,
    parent_bases: PercentBases,
) -> Result<f32, CompileError> {
    if values.scalar(svg.node_id(), name).is_none() {
        match get_attr(svg, name) {
            None => return Ok(parent_bases.axis(name)),
            Some(value) if trim_svg_whitespace(&value).eq_ignore_ascii_case("auto") => {
                return Ok(parent_bases.axis(name));
            }
            Some(_) => {}
        }
    }
    geometry_attr_f32(svg, name, values, parent_bases)?.ok_or_else(|| {
        CompileError::UnsupportedSizing(format!(
            "nested <svg> {name} did not resolve to a viewport extent"
        ))
    })
}

fn nested_viewport_overflow_clips(svg: HtmlElement<'_>) -> Result<bool, CompileError> {
    let data = svg
        .borrow_data()
        .ok_or(CompileError::MissingComputedStyle)?;
    Ok(matches!(
        data.styles.primary().get_box().overflow_x,
        StyloOverflow::Hidden | StyloOverflow::Clip | StyloOverflow::Scroll
    ))
}

fn nested_viewport_clip(
    viewport_to_frame: AffineTransform,
    width: f32,
    height: f32,
) -> Result<ClipPath, CompileError> {
    let geometry = ClipGeometry::new(
        viewport_to_frame,
        Geometry::Rect(Rectangle::from_xywh(0.0, 0.0, width, height)),
    )
    .map_err(|error| {
        CompileError::UnsupportedSizing(format!(
            "nested <svg> viewport clip cannot enter the resolved frame: {error}"
        ))
    })?;
    let layer = ClipLayer::new(Arc::<[ClipGeometry]>::from([geometry])).map_err(|error| {
        CompileError::UnsupportedSizing(format!(
            "nested <svg> viewport clip cannot enter the resolved frame: {error}"
        ))
    })?;
    // The fractional-edge probe is byte-identical to ordinary SVG clip-path
    // coverage. This is deliberately the default antialiased mode, not the
    // marker viewport's independently measured hard edge.
    ClipPath::new(Arc::<[ClipLayer]>::from([layer])).map_err(|error| {
        CompileError::UnsupportedSizing(format!(
            "nested <svg> viewport clip cannot enter the resolved frame: {error}"
        ))
    })
}

/// First `<svg>` element in document order.
fn find_svg<'session>(el: HtmlElement<'session>) -> Option<HtmlElement<'session>> {
    if el.local_name_string().eq_ignore_ascii_case("svg") {
        return Some(el);
    }
    let mut child = el.first_element_child();
    while let Some(c) = child {
        if let Some(found) = find_svg(c) {
            return Some(found);
        }
        child = c.next_element_sibling();
    }
    None
}

/// Compile an `<svg>` element and its children into an SVG-local frame.
struct FrameCompilation {
    frame: Frame,
    /// The materialized nodes that are direct children of the root `<svg>`
    /// — the animation inventory's candidate target set, which it narrows
    /// further to `<rect>`. A shape inside a `<g>` is deliberately not a
    /// candidate: admitting overrides there would widen the sampling slice
    /// past what the animation corpus bakes.
    top_level_shapes: Vec<NodeId>,
}

/// The one SVG compiler. Base and Sample(time) both enter here; the only
/// difference between them is the [`EffectiveValues`] view the attribute
/// reads resolve through. `mode` decides what a beyond-slice child does:
/// strict returns its error, best-effort records it in `degradations` and
/// leaves the child out of the frame. The checks up to and including the
/// outer viewport mapping are document-level and refuse in both modes.
#[allow(clippy::too_many_arguments)]
fn compile_svg_element(
    svg: HtmlElement<'_>,
    values: &EffectiveValues,
    mode: CompileMode,
    degradations: &mut Vec<Degradation>,
    initial_viewport: Option<InitialViewport>,
    host_opacities: &[f32],
    override_skips: &HashMap<NodeId, String>,
    fonts: &textlayout::Environment,
) -> Result<FrameCompilation, CompileError> {
    // The outer <svg> is the canvas contract: a rendering attribute or a
    // cascaded value the slice cannot honor here would wrong every pixel,
    // so the root patrols are document-level in both modes.
    patrol_rendering_attributes(svg, "svg", ROOT_RENDERING_ATTRIBUTES_NOT_CONSUMED)?;
    patrol_style_attribute(svg, "svg")?;
    if matches!(
        mask_resource::authored_mask(svg)?,
        mask_resource::AuthoredMask::Fragment(_)
    ) {
        return Err(CompileError::UnsupportedMask(
            "mask on the root <svg> uses the host CSS-layer coordinate route".to_string(),
        ));
    }
    if matches!(
        filter_resource::authored_filter(svg)?,
        filter_resource::AuthoredFilter::Fragment(_)
    ) {
        return Err(CompileError::UnsupportedFilter(
            "filter on the root <svg> uses the host CSS-layer coordinate route".to_string(),
        ));
    }
    // A root `display: none` splits by entry, and the split is measured:
    // a *standalone* document's outermost `<svg>` ignores it — the baked
    // `svg-display-none-root` oracle paints normally — while an *embedded*
    // (inline-HTML) root generates no box, so its subtree contributes the
    // empty canvas. The entry is legible here as the initial viewport: the
    // standalone entry always carries one. A *hidden* root is inert in
    // both entries: the root paints nothing itself, and each descendant's
    // own computed (inherited) visibility decides its node.
    let root_patrol = patrol_computed_style(svg, true)?;
    let root_composite = computed_blend_scope(svg)?;
    if root_patrol.opacity > 0.0
        && root_patrol.opacity < 1.0
        && root_composite.is_some_and(|scope| scope.mode() != ScopeBlendMode::Normal)
    {
        return Err(CompileError::UnsupportedStyle(
            "mix-blend-mode with partial opacity on the root <svg> crosses the root-layer precision boundary".to_string()
        ));
    }
    if initial_viewport.is_none()
        && root_composite.is_some_and(|scope| scope.mode() != ScopeBlendMode::Normal)
    {
        return Err(CompileError::UnsupportedStyle(
            "mix-blend-mode on an inline <svg> root needs the host backdrop and layer graph"
                .to_string(),
        ));
    }
    let root_disposition = root_patrol.disposition;
    reject_host_or_root_clip_path(svg)?;
    // The root's opacity composites the complete SVG-local raster,
    // identically in the standalone and inline-HTML entries. The same
    // source-neutral isolated scope used by a group can enclose the complete
    // root item stream below, independent of the host's eventual backdrop. A
    // zero root states the correct empty frame without constructing a scope.
    // The root's transform applies to its CSS box *outside* the viewBox
    // mapping (the reason its attribute spelling is a root refusal), and
    // since the transform rung both spellings meet in the computed value —
    // the attribute enters as a presentation hint and a stylesheet can
    // reach the root directly. Composing it like a container's would place
    // every pixel wrongly, so a non-`none` computed transform on the root
    // refuses by name in both admissions. The attribute patrol above still
    // fires first for the attribute spelling, keeping its message.
    {
        let data = svg
            .borrow_data()
            .ok_or(CompileError::MissingComputedStyle)?;
        if !data.styles.primary().clone_transform().0.is_empty() {
            return Err(CompileError::UnsupportedStyle(
                "transform on the root <svg> is not yet consumed (it applies to the CSS box \
                 outside the viewBox mapping)"
                    .to_string(),
            ));
        }
    }
    reject_percentage_dimension(svg, "width")?;
    reject_percentage_dimension(svg, "height")?;
    let width_attr = root_dimension_f32(svg, "width", values)?;
    let height_attr = root_dimension_f32(svg, "height", values)?;
    // A missing root width/height is `auto` and resolves to 100% of the
    // initial viewport the embedding environment establishes (SVG2 §8.2) —
    // the standalone entry carries the host's viewport, exactly as Chromium
    // sizes a standalone SVG document to its window. The inline HTML entry
    // has no initial-viewport semantics until CSS replaced-element sizing
    // (auto -> 300x150 and the aspect-ratio rules) is implemented, so a
    // missing dimension there stays a named document-level refusal.
    let (width, height) = match initial_viewport {
        Some(viewport) => (
            width_attr.unwrap_or_else(|| viewport.width()),
            height_attr.unwrap_or_else(|| viewport.height()),
        ),
        None => (
            width_attr.ok_or_else(|| {
                CompileError::UnsupportedSizing(
                    "missing width on the inline HTML entry; CSS replaced-element sizing \
                     (auto -> 300x150 and the aspect-ratio rules) is not yet implemented"
                        .to_string(),
                )
            })?,
            height_attr.ok_or_else(|| {
                CompileError::UnsupportedSizing(
                    "missing height on the inline HTML entry; CSS replaced-element sizing \
                     (auto -> 300x150 and the aspect-ratio rules) is not yet implemented"
                        .to_string(),
                )
            })?,
        ),
    };
    reject_negative_dimension("width", width)?;
    reject_negative_dimension("height", height)?;
    // width="0" / height="0" is admitted and disables rendering (SVG2 §8.2):
    // the frame keeps a zero-extent viewport clip and every pixel stays
    // transparent — an honest nothing, not a refusal.
    let par = match get_attr(svg, "preserveAspectRatio") {
        // Parsed before the viewBox and even without one: a malformed value
        // refuses regardless, and a valid value without a viewBox is inert,
        // as in Chromium.
        Some(value) => parse_preserve_aspect_ratio(&value)?,
        None => PreserveAspectRatio::default(),
    };
    let viewbox = match get_attr(svg, "viewBox") {
        Some(v) => Some(parse_viewbox(&v)?),
        None => None,
    };
    let viewport = match viewbox {
        Some(viewbox) => viewbox_to_viewport_transform((width, height), viewbox, par),
        None => AffineTransform::identity(),
    };
    let frame_bounds = Rectangle::from_xywh(0.0, 0.0, width, height);

    // The percentage bases are the viewport's user-unit extent: the
    // viewBox when one maps the viewport, the root's own extent otherwise.
    let bases = match viewbox {
        Some((_, _, vb_width, vb_height)) => PercentBases {
            width: vb_width,
            height: vb_height,
        },
        None => PercentBases { width, height },
    };
    if root_patrol.opacity == 0.0 || host_opacities.contains(&0.0) {
        return Ok(FrameCompilation {
            frame: Frame {
                owner: VisualRef::new(Identity::new(0), Provenance::new(0)),
                bounds: frame_bounds,
                items: FrameItems::default(),
            },
            top_level_shapes: Vec::new(),
        });
    }
    // The paint-resource id table: whole-document, document-ordered,
    // first-id-wins, shadow-content excluded. It classifies every id so a
    // pattern can never masquerade as a missing gradient; `url(#id)` resolves
    // against the document, and a gradient outside this compiled subtree
    // refuses rather than paints.
    let servers = PaintServers::collect(document_root(svg), svg);
    let clips = clip_path::Resources::collect(document_root(svg), svg);
    let masks = mask_resource::Resources::collect(document_root(svg), svg);
    let filters = filter_resource::Resources::collect(document_root(svg), svg);
    let markers = marker_resource::Resources::collect(document_root(svg), svg);
    let has_author_css = document_has_author_css(svg);
    let patterns = PatternCompiler {
        values,
        override_skips,
        has_author_css,
        servers: &servers,
        clips: &clips,
        masks: &masks,
        filters: &filters,
        markers: &markers,
        fonts,
    };
    let GeometryMeasurements {
        use_boxes,
        effect_boxes,
    } = measure_geometry(svg, values, bases, fonts, override_skips)?;
    let mut walk = ChildWalk {
        values,
        mode,
        degradations,
        override_skips,
        has_author_css,
        servers: &servers,
        clips: &clips,
        masks: &masks,
        filters: &filters,
        markers: &markers,
        patterns: &patterns,
        use_boxes,
        effect_boxes,
        paint_contexts: Vec::new(),
        context_paint_transform: viewport,
        fonts,
        items: Vec::new(),
        elided_blends: Vec::new(),
        top_level_shapes: Vec::new(),
        active_masks: Vec::new(),
        active_patterns: Vec::new(),
        active_markers: Vec::new(),
        next_id: 0,
    };
    let mut root_facts = SpanFacts::default();
    if root_disposition != RenderDisposition::PrunedSubtree || initial_viewport.is_some() {
        let depth = host_opacities.len() + usize::from(root_patrol.opacity < 1.0);
        if depth > MAX_CONTAINER_DEPTH {
            return Err(CompileError::ContainerTooDeep(MAX_CONTAINER_DEPTH));
        }
        root_facts = walk.compile_children(svg, viewport, bases, "svg", depth, 1.0)?;
    }
    let adds_root_blend_boundary =
        root_composite.is_some() || (root_facts.escaping_blend && root_patrol.opacity == 1.0);
    if adds_root_blend_boundary && root_facts.has_image_effect {
        return Err(CompileError::UnsupportedStyle(
            "mix-blend-mode/isolation with a filter or mask needs its own image-effect composition profile".to_string()
        ));
    }
    if initial_viewport.is_none()
        && root_facts.escaping_blend
        && root_composite.is_none()
        && root_patrol.opacity == 1.0
    {
        return Err(CompileError::UnsupportedStyle(
            "unisolated mix-blend-mode in inline SVG needs the host backdrop and layer graph"
                .to_string(),
        ));
    }
    if adds_root_blend_boundary && let Some(reason) = root_facts.blend_precision_boundary {
        return Err(blend_precision_refusal(reason));
    }
    let has_root_blend_source = adds_root_blend_boundary
        || (root_facts.has_blend && root_patrol.opacity > 0.0 && root_patrol.opacity < 1.0);
    // Only compile_child consumes complete source domains. Do not let its
    // omitted-stroke exemption reach the separately materialized root source.
    // Even a bare ramp with no omitted stroke exposes a different root raster
    // profile under authored non-normal blending. A full-canvas background
    // masking that difference does not establish the general admission.
    if (has_root_blend_source && root_facts.has_linear_source && root_facts.needs_source_domain)
        || (root_facts.has_linear_source
            && root_composite.is_some_and(|scope| scope.mode() != ScopeBlendMode::Normal))
    {
        return Err(blend_linear_source_refusal(
            "with an unproved root linear source",
        ));
    }
    if has_root_blend_source && let Some(reason) = blend_linear_source_boundary(root_facts) {
        return Err(blend_linear_source_refusal(reason));
    }
    walk.compact_elided_blends();
    let ChildWalk {
        mut items,
        top_level_shapes,
        mut next_id,
        ..
    } = walk;
    if let Some(composite) = root_composite.filter(|scope| {
        scope.mode() != ScopeBlendMode::Normal
            || (scope.opacity().is_none() && root_facts.escaping_blend)
    }) && !items.is_empty()
    {
        items.insert(0, blend_scope_item(&mut next_id, composite));
        items.push(FrameItem::ScopeEnd);
    } else if root_patrol.opacity < 1.0 && !items.is_empty() {
        let scope = opacity_source_scope_item(
            &mut next_id,
            root_patrol.opacity,
            &items,
            viewport,
            root_facts,
            &[],
        )?;
        items.insert(0, scope);
        items.push(FrameItem::ScopeEnd);
        root_facts.has_opacity_source_paint = false;
    }
    // A standalone SVG's initial backdrop is transparent, not the arbitrary
    // destination the eventual Frame consumer supplies. Resolve that source
    // boundary here; never turn every Frame into an implicitly isolated tree.
    if initial_viewport.is_some()
        && !items.is_empty()
        && (root_composite.is_some_and(|scope| scope.mode() != ScopeBlendMode::Normal)
            || (root_facts.escaping_blend
                && root_composite.is_none()
                && root_patrol.opacity == 1.0))
    {
        items.insert(
            0,
            blend_scope_item(&mut next_id, ScopeBlend::new(ScopeBlendMode::Normal, None)),
        );
        items.push(FrameItem::ScopeEnd);
    }
    for opacity in host_opacities.iter().rev() {
        if !items.is_empty() {
            let scope = opacity_source_scope_item(
                &mut next_id,
                *opacity,
                &items,
                viewport,
                root_facts,
                &[],
            )?;
            items.insert(0, scope);
            items.push(FrameItem::ScopeEnd);
            root_facts.has_opacity_source_paint = false;
        }
    }

    let items = match FrameItems::try_new(items) {
        Ok(items) => items,
        Err(FrameItemsError::ScopeTooDeep { .. } | FrameItemsError::MaskTooDeep { .. }) => {
            return Err(CompileError::EffectScopeTooDeep(rframe::MAX_SCOPE_DEPTH));
        }
        Err(error) => panic!("the walk emitted an invalid scope stream: {error}"),
    };

    Ok(FrameCompilation {
        frame: Frame {
            owner: VisualRef::new(Identity::new(0), Provenance::new(0)),
            bounds: frame_bounds,
            // Balance and non-emptiness are compiler laws. Depth is also a
            // source bound now that one element can add opacity and clip
            // scopes, so that checked rejection was mapped above.
            items,
        },
        top_level_shapes,
    })
}

/// How deep a container subtree this compiler descends before refusing.
///
/// A document may nest `<g>` arbitrarily and this walk is recursive, so an
/// adversarial or generated file could otherwise exhaust the stack. The
/// bound is generous against real documents and the refusal is explicit
/// rather than a crash. Every other walk over the same tree
/// ([`subtree_contains_script`], [`unrepresented_stylesheet_properties`],
/// and the animation inventory's own inspection) is iterative or bounded
/// for the same reason — a bound here alone would not prevent the crash it
/// exists to prevent.
pub(crate) const MAX_CONTAINER_DEPTH: usize = 64;

/// What one compiled span (a child, or a whole subtree) contributes to its
/// enclosing container's opacity decision.
///
/// Visible draws and opacity passes are deliberately separate. Chromium's
/// opacity fold follows recorded paint/effect structure: a valid transparent
/// paint or stopless server contributes a pass even though the resolved frame
/// correctly carries no visual paint. Filters, on the other hand, need the
/// visible-draw fact to decide whether their SourceGraphic is transparent.
#[derive(Debug, Clone, Copy, Default)]
struct SpanFacts {
    /// Bare paint passes in the span (nested scopes' contents excluded).
    draws: usize,
    /// Bare Chromium opacity-fold passes (nested scopes' contents excluded).
    opacity_passes: usize,
    /// The span contains a compositing scope.
    has_scope: bool,
    /// A non-identity element-opacity stage already landed in the span.
    has_opacity: bool,
    /// The span contains non-pruned geometry, even if it selects no paint.
    has_geometry: bool,
    /// A non-`none` computed transform sits on an element in the span —
    /// which breaks an enclosing one-pass route (measured: an intermediate
    /// transformed container, or a transformed draw, forces the layer; the
    /// scope element's own transform does not).
    transformed: bool,
    /// Explicit blend/isolation participation, even if its boundary is elided.
    has_blend: bool,
    /// A descendant still reads this span's enclosing backdrop. A real
    /// isolated group consumes this fact; geometric viewport clipping does not.
    escaping_blend: bool,
    /// B1 keeps image-effect composition outside its admitted group profile.
    has_image_effect: bool,
    /// Classify source material once; adding an isolation/blend later must not
    /// silently switch its raster origin or its coverage/alpha materialization.
    blend_precision_boundary: Option<&'static str>,
    /// A linear ramp still painted into this source, not an already completed
    /// blend image. Its dither origin needs an exact source-space extent.
    has_linear_source: bool,
    /// Contributor facts that cannot be recovered from the resolved drawlist.
    linear_source_boundary: Option<&'static str>,
    /// Complete local drawable enclosures for the untransformed rectangle
    /// profile. These are separate from painted geometry and opacity passes.
    source_domain_bounds: Option<Rectangle>,
    source_domain_incomplete: bool,
    needs_source_domain: bool,
    /// An authored contributor was resolved away without a complete drawable
    /// enclosure. It must not disappear from a later opacity source declaration.
    opacity_source_incomplete: bool,
    /// Bare ramp/pattern draws, consumed when their image is completed. This
    /// bottom-up fact keeps neutral/solid opacity spans off the enclosure walk.
    has_opacity_source_paint: bool,
    /// A descendant's checked opacity enclosure remains in the item stream.
    has_opacity_source_domain: bool,
}

impl SpanFacts {
    /// A valid filter may suppress every command without proving that its
    /// target is absent from an enclosing source enclosure. Preserve only
    /// that composition boundary, not fake geometry or an opacity pass.
    fn filter_hidden() -> Self {
        Self {
            linear_source_boundary: Some("with a filter-hidden source contributor"),
            opacity_source_incomplete: true,
            ..Self::default()
        }
    }

    fn absorb(&mut self, other: SpanFacts) {
        self.draws += other.draws;
        self.opacity_passes += other.opacity_passes;
        self.has_scope |= other.has_scope;
        self.has_opacity |= other.has_opacity;
        self.has_geometry |= other.has_geometry;
        self.transformed |= other.transformed;
        self.has_blend |= other.has_blend;
        self.escaping_blend |= other.escaping_blend;
        self.has_image_effect |= other.has_image_effect;
        self.blend_precision_boundary = self
            .blend_precision_boundary
            .or(other.blend_precision_boundary);
        self.has_linear_source |= other.has_linear_source;
        self.linear_source_boundary = self.linear_source_boundary.or(other.linear_source_boundary);
        self.source_domain_bounds = match (self.source_domain_bounds, other.source_domain_bounds) {
            (Some(left), Some(right)) => Some(math2::union(&[left, right])),
            (left, right) => left.or(right),
        };
        self.source_domain_incomplete |= other.source_domain_incomplete;
        self.needs_source_domain |= other.needs_source_domain;
        self.opacity_source_incomplete |= other.opacity_source_incomplete;
        self.has_opacity_source_paint |= other.has_opacity_source_paint;
        self.has_opacity_source_domain |= other.has_opacity_source_domain;
    }
}

fn blend_linear_source_boundary(facts: SpanFacts) -> Option<&'static str> {
    if !facts.has_linear_source {
        return None;
    }
    if facts.needs_source_domain && facts.source_domain_incomplete {
        return Some("with an unrepresented rectangular source domain");
    }
    facts.linear_source_boundary.or_else(|| {
        (facts.transformed || facts.has_scope || facts.has_opacity)
            .then_some("with a transformed or nested linear-gradient source")
    })
}

fn blend_linear_source_refusal(reason: &str) -> CompileError {
    CompileError::UnsupportedStyle(format!(
        "mix-blend-mode/isolation {reason} needs the linear-gradient source-extent profile"
    ))
}

fn blend_precision_refusal(reason: &str) -> CompileError {
    CompileError::UnsupportedStyle(format!(
        "mix-blend-mode/isolation {reason} crosses the group-source precision boundary"
    ))
}

/// The bounded rectangle's local visual enclosure, before source composition.
/// Blink encloses its local decorated box before effect-space mapping. The
/// untransformed profile retains that resolved domain without inventing paint.
/// The integer envelope is restricted so both endpoints and unions remain
/// exactly representable in f32; wider arithmetic retains the named patrol.
fn blend_rect_source_domain(node: &FrameNode, omitted_width: Option<f32>) -> Option<Rectangle> {
    let Geometry::Rect(rect) = node.geometry else {
        return None;
    };
    if node.transform != AffineTransform::identity()
        || node.paints.pattern().is_some()
        || blend_node_precision_boundary(node).is_some()
        || node
            .stroke
            .as_ref()
            .is_some_and(|stroke| stroke.paints().pattern().is_some())
        || rect.width <= 0.0
        || rect.height <= 0.0
    {
        return None;
    }
    let width = omitted_width
        .or_else(|| node.stroke.as_ref().map(Stroke::width))
        .unwrap_or(0.0);
    let half = width / 2.0;
    let x = rect.x - half;
    let y = rect.y - half;
    let right = x + (rect.width + width);
    let bottom = y + (rect.height + width);
    if [x, y, right, bottom]
        .into_iter()
        .any(|v| !v.is_finite() || v.abs() > 8_388_608.0)
    {
        return None;
    }
    let (x, y, right, bottom) = (x.floor(), y.floor(), right.ceil(), bottom.ceil());
    // The consumer's complete-domain contract also requires enclosure of the
    // painted rectangle. f32 decoration can round an endpoint inward across
    // an integer even when the authored numbers themselves are unaliased.
    // Keep that conservative boundary attributable here, not a late renderer
    // error that best-effort could no longer roll back by SVG owner path.
    let painted_half = f64::from(node.stroke.as_ref().map_or(0.0, Stroke::width)) / 2.0;
    if f64::from(rect.x) - painted_half < f64::from(x)
        || f64::from(rect.y) - painted_half < f64::from(y)
        || f64::from(rect.x) + f64::from(rect.width) + painted_half > f64::from(right)
        || f64::from(rect.y) + f64::from(rect.height) + painted_half > f64::from(bottom)
    {
        return None;
    }
    (right > x && bottom > y).then(|| Rectangle::from_xywh(x, y, right - x, bottom - y))
}

fn blend_node_precision_boundary(node: &FrameNode) -> Option<&'static str> {
    if node.paints.is_empty() && node.stroke.is_none() {
        return None;
    }
    if !matches!(node.geometry, Geometry::Rect(_)) {
        return Some("with non-rectangular source geometry");
    }
    if node
        .paints
        .iter()
        .any(|paint| matches!(paint, cg::Paint::RadialGradient(_)))
    {
        return Some("with a radial source paint");
    }
    if let Some(stroke) = &node.stroke
        && (stroke.cap() != StrokeCap::Butt
            || stroke.join() != StrokeJoin::Miter
            || stroke.dash().is_some()
            || stroke.dash_intervals().is_some()
            || stroke.space() != StrokeSpace::Local
            || stroke
                .paints()
                .iter()
                .any(|paint| matches!(paint, cg::Paint::RadialGradient(_))))
    {
        return Some("with a complex source stroke");
    }
    None
}

fn blend_clip_precision_boundary(clip: &ClipPath) -> bool {
    clip.layers().iter().any(|layer| {
        layer.geometries().iter().any(|geometry| {
            let [[a, c, _], [b, d, _]] = geometry.transform().matrix;
            let bounds = geometry.bounds();
            !matches!(geometry.geometry(), Geometry::Rect(_))
                || !((b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0))
                || [bounds.x, bounds.y, bounds.width, bounds.height]
                    .into_iter()
                    .any(|value| value.fract() != 0.0)
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PatternUnits {
    UserSpaceOnUse,
    ObjectBoundingBox,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum PatternViewBox {
    None,
    Degenerate,
    Mapped((f32, f32, f32, f32)),
}

/// The three semantic outcomes of resolving a valid same-document pattern
/// reference. `Invalid` lets the paint property's authored fallback fire;
/// `Paint` may contain an empty program, which is a valid transparent paint
/// and deliberately suppresses that fallback.
enum PatternResolution {
    Invalid,
    Paint(PatternPaint),
}

/// Immutable document-side inputs needed to turn one `<pattern>` into a
/// source-neutral program for one consuming paint box.
///
/// Resolution is deliberately per client: object-box units and inherited
/// source state can make two references to the same DOM element produce
/// different tile and coordinate facts. The selected source subtree is
/// compiled transactionally through a fresh strict [`ChildWalk`]; no partially
/// compiled tile can escape.
struct PatternCompiler<'a> {
    values: &'a EffectiveValues,
    override_skips: &'a HashMap<NodeId, String>,
    has_author_css: bool,
    servers: &'a PaintServers<'a>,
    clips: &'a clip_path::Resources<'a>,
    masks: &'a mask_resource::Resources<'a>,
    filters: &'a filter_resource::Resources<'a>,
    markers: &'a marker_resource::Resources<'a>,
    fonts: &'a textlayout::Environment,
}

impl<'a> PatternCompiler<'a> {
    #[allow(clippy::too_many_arguments)]
    fn resolve(
        &self,
        fragment: &str,
        first: HtmlElement<'a>,
        reference_box: Rectangle,
        owner_to_destination: AffineTransform,
        bases: PercentBases,
        paint_opacity: f32,
        active_patterns: &[NodeId],
    ) -> Result<PatternResolution, String> {
        if active_patterns.len() >= rframe::MAX_PATTERN_DEPTH {
            return Err(format!(
                "nested pattern paint chain exceeds the resolved {}-program limit",
                rframe::MAX_PATTERN_DEPTH
            ));
        }
        if active_patterns.contains(&first.node_id()) {
            return Err(format!(
                "nested pattern paint cycle reaches #{fragment} while its tile program is active"
            ));
        }

        let (chain, external_tail) = self.template_chain(first)?;
        for element in &chain {
            if let Some(reason) = self.override_skips.get(&element.node_id()) {
                return Err(format!(
                    "pattern #{fragment} authored state is overridden at document load: {reason}"
                ));
            }
            patrol_rendering_attributes(*element, "pattern", &[])
                .map_err(|error| error.to_string())?;
            patrol_style_attribute(*element, "pattern").map_err(|error| error.to_string())?;
            computed_blend_scope(*element).map_err(|error| error.to_string())?;
        }

        let content_owner = chain
            .iter()
            .copied()
            .find(|element| element.first_element_child().is_some());

        // Crossing the document boundary is harmless only when no fact could
        // be inherited through it. Otherwise the external resource might
        // change the tile and this resource-free compiler must refuse rather
        // than silently use local defaults.
        if external_tail
            && (content_owner.is_none()
                || [
                    "x",
                    "y",
                    "width",
                    "height",
                    "patternUnits",
                    "patternContentUnits",
                    "patternTransform",
                    "viewBox",
                    "preserveAspectRatio",
                ]
                .iter()
                .any(|name| pattern_chain_attr(&chain, name).is_none()))
        {
            return Err(format!(
                "pattern #{fragment} needs attributes or content from an external template, and external resources are not resolved"
            ));
        }

        // No selected element child means no content source at all. Chromium
        // treats that as an invalid pattern and selects the URL fallback. By
        // contrast, a selected `<title>`, `<defs>`, or other non-painting
        // element child is a valid source owner and compiles to an empty
        // program below, suppressing fallback.
        let Some(content_owner) = content_owner else {
            return Ok(PatternResolution::Invalid);
        };

        let pattern_units =
            resolve_pattern_units(&chain, "patternUnits", PatternUnits::ObjectBoundingBox);
        let content_units =
            resolve_pattern_units(&chain, "patternContentUnits", PatternUnits::UserSpaceOnUse);
        let x = pattern_length(&chain, "x", pattern_units, reference_box, bases)?;
        let y = pattern_length(&chain, "y", pattern_units, reference_box, bases)?;
        let width = pattern_length(&chain, "width", pattern_units, reference_box, bases)?;
        let height = pattern_length(&chain, "height", pattern_units, reference_box, bases)?;
        if !(width > 0.0 && height > 0.0) {
            return Ok(PatternResolution::Invalid);
        }

        let (tile_x, tile_y) = match pattern_units {
            PatternUnits::UserSpaceOnUse => (x, y),
            PatternUnits::ObjectBoundingBox => (reference_box.x + x, reference_box.y + y),
        };
        if ![tile_x, tile_y, width, height]
            .into_iter()
            .all(f32::is_finite)
        {
            return Err(format!(
                "pattern #{fragment} tile geometry resolves outside the finite frame range"
            ));
        }

        let view_box = pattern_view_box(&chain);
        if view_box == PatternViewBox::Degenerate {
            return Ok(PatternResolution::Invalid);
        }
        let par = match pattern_chain_attr(&chain, "preserveAspectRatio") {
            Some(value) => parse_preserve_aspect_ratio(&value).map_err(|error| {
                format!("pattern #{fragment} preserveAspectRatio is unsupported: {error}")
            })?,
            None => PreserveAspectRatio::default(),
        };
        let pattern_transform = self.pattern_transform(&chain)?;
        let tile_origin = AffineTransform::from_acebdf(1.0, 0.0, tile_x, 0.0, 1.0, tile_y);
        let tile_to_destination = owner_to_destination
            .compose(&pattern_transform)
            .compose(&tile_origin);
        if !tile_to_destination
            .matrix
            .iter()
            .flatten()
            .all(|value| value.is_finite())
            || tile_to_destination.inverse().is_none()
        {
            // A valid server whose tile cannot establish an invertible
            // sampling space is invalid for painting; Chromium selects the
            // authored URL fallback for the measured singular cases.
            return Ok(PatternResolution::Invalid);
        }

        let (content_to_tile, source_bases) = match view_box {
            PatternViewBox::Mapped(view_box) => (
                viewbox_to_viewport_transform((width, height), view_box, par),
                PercentBases {
                    width: view_box.2,
                    height: view_box.3,
                },
            ),
            PatternViewBox::None => match content_units {
                // No viewBox establishes a tile-local origin. Chromium keeps
                // user-space content in the referencing element's current
                // coordinate system; tile x/y changes phase independently.
                PatternUnits::UserSpaceOnUse => (AffineTransform::identity(), bases),
                // Object-box content maps the normalized coordinates by the
                // box extents only. Its origin likewise remains independent
                // from the pattern tile's x/y phase.
                PatternUnits::ObjectBoundingBox => (
                    AffineTransform::from_acebdf(
                        reference_box.width,
                        0.0,
                        0.0,
                        0.0,
                        reference_box.height,
                        0.0,
                    ),
                    PercentBases {
                        width: 1.0,
                        height: 1.0,
                    },
                ),
            },
            PatternViewBox::Degenerate => unreachable!("handled above"),
        };
        if !content_to_tile
            .matrix
            .iter()
            .flatten()
            .all(|value| value.is_finite())
        {
            return Err(format!(
                "pattern #{fragment} content mapping resolves outside the finite frame range"
            ));
        }

        let items = self.compile_source(
            fragment,
            content_owner,
            content_to_tile,
            source_bases,
            active_patterns,
            first.node_id(),
        )?;
        let is_integer = |value: f32| value.is_finite() && value == value.round();
        if !items.is_empty() && (!is_integer(tile_x) || !is_integer(tile_y)) {
            return Err(format!(
                "pattern #{fragment} tile phase resolves to a fractional coordinate at the pinned-backend picture-shader phase precision boundary"
            ));
        }
        let pattern = PatternPaint::new(
            width,
            height,
            tile_to_destination,
            Arc::new(items),
            paint_opacity,
        )
        .map_err(|error| format!("pattern #{fragment} cannot enter the resolved frame: {error}"))?;
        Ok(PatternResolution::Paint(pattern))
    }

    fn template_chain(
        &self,
        first: HtmlElement<'a>,
    ) -> Result<(Vec<HtmlElement<'a>>, bool), String> {
        let mut chain = vec![first];
        let mut visited = std::collections::HashSet::from([first.node_id()]);
        let mut current = first;
        loop {
            let Some(reference) = crate::svg_paint_server::paint_server_href(current) else {
                return Ok((chain, false));
            };
            let Some(fragment) = reference.strip_prefix('#') else {
                return Ok((chain, true));
            };
            let Some(next) = crate::svg_paint_server::pattern_template(self.servers, fragment)?
            else {
                return Ok((chain, false));
            };
            if !visited.insert(next.node_id()) {
                return Ok((chain, false));
            }
            chain.push(next);
            current = next;
        }
    }

    fn pattern_transform(&self, chain: &[HtmlElement<'a>]) -> Result<AffineTransform, String> {
        for (index, element) in chain.iter().copied().enumerate() {
            let data = element
                .borrow_data()
                .ok_or_else(|| "a pattern element has no computed style".to_string())?;
            let transform = data.styles.primary().clone_transform();
            drop(data);
            let has_attribute = get_attr(element, "patternTransform").is_some();
            let inline_declares = get_attr(element, "style")
                .is_some_and(|style| css_declares_property(&style, "transform"));
            if transform.0.is_empty() && !has_attribute && !inline_declares {
                // A stylesheet `transform:none` on a derived pattern is not
                // attributable from the computed empty list. If a later
                // template contributes a transform, proceeding would silently
                // resurrect it, so quarantine that narrow provenance loss.
                if self.has_author_css
                    && index + 1 < chain.len()
                    && chain[index + 1..]
                        .iter()
                        .any(|later| get_attr(*later, "patternTransform").is_some())
                {
                    return Err(
                        "an author stylesheet may set transform:none on a derived pattern; the empty computed value loses the provenance needed to decide template inheritance"
                            .to_string(),
                    );
                }
                continue;
            }
            if transform.0.is_empty() {
                return Ok(AffineTransform::identity());
            }
            let affine = computed_transform_to_affine(&transform, None).map_err(|refusal| match refusal {
                TransformRefusal::Function(name) => format!(
                    "pattern transform uses {name}(), outside the admitted 2D affine function set"
                ),
                TransformRefusal::Calc => {
                    "pattern transform uses calc(), which is not yet consumed".to_string()
                }
                TransformRefusal::Percentage => {
                    "pattern transform percentage has no proved reference-box basis".to_string()
                }
            })?;
            if !affine
                .matrix
                .iter()
                .flatten()
                .all(|value| value.is_finite())
            {
                return Err("pattern transform is not finite".to_string());
            }
            return Ok(affine);
        }
        Ok(AffineTransform::identity())
    }

    #[allow(clippy::too_many_arguments)]
    fn compile_source(
        &self,
        fragment: &str,
        content_owner: HtmlElement<'a>,
        content_to_tile: AffineTransform,
        source_bases: PercentBases,
        active_patterns: &[NodeId],
        pattern_id: NodeId,
    ) -> Result<FrameItems, String> {
        if subtree_contains_nested_svg(content_owner) {
            return Err(format!(
                "pattern #{fragment} source contains a nested <svg> viewport outside the admitted pattern-source program"
            ));
        }
        let GeometryMeasurements {
            use_boxes,
            effect_boxes,
        } = measure_geometry(
            content_owner,
            self.values,
            source_bases,
            self.fonts,
            self.override_skips,
        )
        .map_err(|error| format!("pattern #{fragment} source geometry: {error}"))?;
        let mut degradations = Vec::new();
        let mut source_active_patterns = active_patterns.to_vec();
        source_active_patterns.push(pattern_id);
        let mut walk = ChildWalk {
            values: self.values,
            mode: CompileMode::Strict,
            degradations: &mut degradations,
            override_skips: self.override_skips,
            has_author_css: self.has_author_css,
            servers: self.servers,
            clips: self.clips,
            masks: self.masks,
            filters: self.filters,
            markers: self.markers,
            patterns: self,
            use_boxes,
            effect_boxes,
            paint_contexts: Vec::new(),
            context_paint_transform: content_to_tile,
            fonts: self.fonts,
            items: Vec::new(),
            elided_blends: Vec::new(),
            top_level_shapes: Vec::new(),
            active_masks: Vec::new(),
            active_patterns: source_active_patterns,
            active_markers: Vec::new(),
            next_id: 0,
        };
        walk.compile_children(
            content_owner,
            content_to_tile,
            source_bases,
            &format!("pattern-source(#{fragment})"),
            0,
            1.0,
        )
        .map_err(|error| {
            format!("pattern #{fragment} source cannot compile completely: {error}")
        })?;
        walk.compact_elided_blends();
        let items = std::mem::take(&mut walk.items);
        drop(walk);
        if let Some(degradation) = degradations.first() {
            return Err(format!(
                "pattern #{fragment} source cannot compile completely: {}",
                degradation.reason()
            ));
        }
        let items = FrameItems::try_new(items).map_err(|error| {
            format!("pattern #{fragment} source item stream is invalid: {error}")
        })?;
        patrol_pattern_source_program(&items)
            .map_err(|reason| format!("pattern #{fragment} {reason}"))?;
        Ok(items)
    }
}

/// Keep the admitted picture-shader source on the exact side of the measured
/// Chromium/pinned-Skia boundary.
///
/// Rectangular content whose mapped edges land on tile pixels is exact across
/// solids, gradients, strokes, masks, filters, and `<use>`. Curved or
/// subpixel source geometry changes antialias coverage; an isolated source
/// opacity or geometric clip changes the recorded layer's byte-domain route;
/// and composing another draw over a nested pattern changes picture sampling.
/// Those are backend-generation facts, not SVG grammar defaults, so each
/// refuses the complete affected paint instead of letting a plausible tile
/// escape.
fn patrol_pattern_source_program(items: &FrameItems) -> Result<(), &'static str> {
    let draw_count = items
        .nodes()
        .map(|node| {
            usize::from(!node.paints.is_empty())
                + usize::from(
                    node.stroke
                        .as_ref()
                        .is_some_and(|stroke| !stroke.paints().is_empty()),
                )
        })
        .sum::<usize>();
    let has_nested_pattern = items.nodes().any(|node| {
        node.paints.pattern().is_some()
            || node
                .stroke
                .as_ref()
                .is_some_and(|stroke| stroke.paints().pattern().is_some())
    });
    let has_compositing_commands = items.iter().any(|item| !matches!(item, FrameItem::Node(_)));
    let one_filtered_nested_draw = items.len() == 3
        && matches!(
            items.iter().next(),
            Some(FrameItem::ScopeBegin(scope)) if matches!(scope.effect, ScopeEffect::Filter(_))
        )
        && matches!(items.iter().nth(1), Some(FrameItem::Node(_)))
        && matches!(items.iter().nth(2), Some(FrameItem::ScopeEnd));
    // Filters over several solid/gradient draws are intentionally admitted:
    // P2's group and adjacent-draw cells discriminate that exact picture
    // program. The sole-draw rule belongs only to a nested pattern, where a
    // second repeating picture shader crosses the measured composition edge.
    if has_nested_pattern
        && (draw_count != 1 || (has_compositing_commands && !one_filtered_nested_draw))
    {
        return Err(
            "source mixes a nested pattern with another draw at the pinned-backend picture-shader composition precision boundary",
        );
    }

    for item in items {
        match item {
            FrameItem::Node(node) => {
                if !matches!(node.geometry, Geometry::Rect(_)) {
                    return Err(
                        "source carries curved/vector geometry at the pinned-backend picture-shader source-coverage precision boundary",
                    );
                }
                let [[a, c, _], [b, d, _]] = node.transform.matrix;
                let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
                if !axis_or_quarter_turn {
                    return Err(
                        "source carries a general rotation or shear at the pinned-backend picture-shader source-coverage precision boundary",
                    );
                }
                let bounds = node.bounds;
                if ![bounds.x, bounds.y, bounds.width, bounds.height]
                    .into_iter()
                    .all(|value| value.is_finite() && value.fract() == 0.0)
                {
                    return Err(
                        "source carries subpixel geometry or a subpixel transform at the pinned-backend picture-shader source-coverage precision boundary",
                    );
                }
            }
            FrameItem::ScopeBegin(scope)
                if matches!(scope.effect, ScopeEffect::Opacity(_) | ScopeEffect::Clip(_)) =>
            {
                return Err(
                    "source carries an isolated opacity or geometric clip at the pinned-backend picture-shader source-effect precision boundary",
                );
            }
            FrameItem::ScopeBegin(_)
            | FrameItem::ScopeEnd
            | FrameItem::MaskBegin(_)
            | FrameItem::MaskSource
            | FrameItem::MaskEnd => {}
        }
    }
    Ok(())
}

/// Picture repetition is exact for translations, reflections, independent
/// axis scales, and exact quarter turns while the final tile extents land on
/// whole pixels. General rotations can agree for one source subdivision and
/// differ for another by one to three code values; shears and fractional tile
/// extents expose wider instances of the same backend-generation boundary.
fn patrol_pattern_target_mapping(
    pattern: &PatternPaint,
    node_to_frame: AffineTransform,
) -> Result<(), &'static str> {
    let tile_to_frame = node_to_frame.compose(&pattern.transform());
    let [[a, c, _], [b, d, _]] = tile_to_frame.matrix;
    if ![a, b, c, d].into_iter().all(f32::is_finite) {
        return Err("tile mapping is not finite");
    }

    let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
    if !axis_or_quarter_turn {
        return Err(
            "target mapping carries a general rotation or shear at the pinned-backend picture-shader affine precision boundary",
        );
    }

    let x_length = a.hypot(b);
    let y_length = c.hypot(d);
    let near_integer = |value: f32| {
        value.is_finite()
            && (value - value.round()).abs() <= value.abs().max(1.0) * f32::EPSILON * 8.0
    };
    if !near_integer(pattern.width() * x_length) || !near_integer(pattern.height() * y_length) {
        return Err(
            "tile has a fractional final device extent at the pinned-backend picture-shader sampling precision boundary",
        );
    }
    Ok(())
}

fn pattern_chain_attr(chain: &[HtmlElement<'_>], name: &str) -> Option<String> {
    chain
        .iter()
        .find_map(|element| get_attr(*element, name))
        .map(|value| trim_svg_whitespace(&value).to_string())
}

fn resolve_pattern_units(
    chain: &[HtmlElement<'_>],
    name: &str,
    initial: PatternUnits,
) -> PatternUnits {
    match pattern_chain_attr(chain, name).as_deref() {
        Some("userSpaceOnUse") => PatternUnits::UserSpaceOnUse,
        Some("objectBoundingBox") => PatternUnits::ObjectBoundingBox,
        // Missing, empty, malformed, and wrong-case values all select the
        // initial member in current Chromium.
        _ => initial,
    }
}

fn pattern_length(
    chain: &[HtmlElement<'_>],
    name: &str,
    units: PatternUnits,
    reference_box: Rectangle,
    viewport_bases: PercentBases,
) -> Result<f32, String> {
    let Some(text) = pattern_chain_attr(chain, name) else {
        return Ok(0.0);
    };
    let text = trim_svg_whitespace(&text);
    if text.is_empty() {
        return Ok(0.0);
    }
    let lower = text.to_ascii_lowercase();
    if text.contains("/*") {
        return Err(format!(
            "pattern {name} contains a CSS comment; the direct length decoder does not tokenize comments"
        ));
    }
    if text.contains('\\') {
        return Err(format!(
            "pattern {name} carries a CSS escape whose length meaning this direct decoder cannot prove"
        ));
    }
    if lower.contains("var(") {
        return Err(format!(
            "pattern {name} resolves through var(), which this direct decoder cannot follow"
        ));
    }
    if ["inherit", "initial", "unset", "revert", "revert-layer"].contains(&lower.as_str()) {
        return Err(format!(
            "pattern {name} uses the CSS-wide value {text:?}, whose cascaded length route is not represented"
        ));
    }
    if lower.contains('(') {
        return Err(format!(
            "pattern {name} uses a CSS function in {text:?}, which this direct decoder does not consume"
        ));
    }

    let (number, percentage) = match text.strip_suffix('%') {
        Some(number) => (trim_svg_whitespace(number), true),
        None => {
            let number = if lower.ends_with("px") {
                &text[..text.len() - 2]
            } else {
                text
            };
            (trim_svg_whitespace(number), false)
        }
    };
    if !dots_carry_digits(number) {
        return Ok(0.0);
    }
    let parsed = match number.parse::<f32>() {
        Ok(value) if value.is_finite() => value,
        _ => {
            if number.parse::<f64>().is_ok_and(f64::is_finite) {
                return Err(format!(
                    "pattern {name} exceeds the admitted Web used-value range"
                ));
            }
            let numeric_prefix = number
                .bytes()
                .next()
                .is_some_and(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.'));
            if numeric_prefix
                && number
                    .bytes()
                    .any(|byte| byte.is_ascii_alphabetic() && !matches!(byte, b'e' | b'E'))
            {
                return Err(format!(
                    "pattern {name}={text:?} uses a length unit whose basis this slice does not consume"
                ));
            }
            return Ok(0.0);
        }
    };
    let axis = match name {
        "x" | "width" => reference_box.width,
        _ => reference_box.height,
    };
    let resolved = match (units, percentage) {
        (PatternUnits::ObjectBoundingBox, false) => parsed * axis,
        (PatternUnits::ObjectBoundingBox, true) => resolve_geometry_percentage(parsed, axis),
        (PatternUnits::UserSpaceOnUse, false) => parsed,
        (PatternUnits::UserSpaceOnUse, true) => {
            resolve_geometry_percentage(parsed, viewport_bases.axis(name))
        }
    };
    if !resolved.is_finite() {
        return Err(format!(
            "pattern {name} resolves outside the finite frame range"
        ));
    }
    let outside_used_range = match name {
        "x" | "y" => !(WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX).contains(&resolved),
        "width" | "height" => resolved > WEB_USED_LENGTH_MAX,
        _ => false,
    };
    if outside_used_range {
        return Err(format!(
            "pattern {name} exceeds the admitted Web used-value range"
        ));
    }
    if (matches!(name, "x" | "y") || resolved > 0.0)
        && geometry_number_source_loses_provenance(number, percentage)
    {
        return Err(format!(
            "pattern {name} numeric precision alias loses Chromium used-value provenance"
        ));
    }
    Ok(resolved)
}

fn pattern_view_box(chain: &[HtmlElement<'_>]) -> PatternViewBox {
    let Some(text) = pattern_chain_attr(chain, "viewBox") else {
        return PatternViewBox::None;
    };
    let Some(values) = crate::svg_number_list::parse(&text) else {
        return PatternViewBox::None;
    };
    let [x, y, width, height] = values.as_slice() else {
        return PatternViewBox::None;
    };
    if ![*x, *y, *width, *height].into_iter().all(f32::is_finite) {
        return PatternViewBox::None;
    }
    if *width == 0.0 || *height == 0.0 {
        PatternViewBox::Degenerate
    } else if *width < 0.0 || *height < 0.0 {
        PatternViewBox::None
    } else {
        PatternViewBox::Mapped((*x, *y, *width, *height))
    }
}

/// Same-document SVG marker resources and their direct attribute grammar.
///
/// The pinned Servo cascade has no marker longhands. Client references are
/// therefore decoded from inherited presentation attributes only, while the
/// document-wide authored-CSS patrol continues to quarantine every CSS
/// spelling. Resource values use cssparser's f64-accumulating token route —
/// the same normalization order the Chromium precision probes selected — and
/// are fully resolved before ordinary frame items are emitted.
mod marker_resource {
    use std::collections::HashMap;

    use cssparser::{Parser, ParserInput, Token};

    use super::*;

    pub(super) const MAX_POSITIONS_PER_CLIENT: usize = 4096;
    pub(super) const MAX_SOURCE_ITEMS: usize = 64;
    pub(super) const MAX_ITEMS_PER_CLIENT: usize = 16_384;

    enum Resource<'d> {
        Marker {
            element: HtmlElement<'d>,
            inside_compiled_svg: bool,
        },
        Other,
    }

    pub(super) struct Resources<'d> {
        by_fragment: HashMap<String, Resource<'d>>,
    }

    #[derive(Clone, Copy)]
    pub(super) enum Lookup<'d> {
        Invalid,
        Outside,
        Marker(HtmlElement<'d>),
    }

    impl<'d> Resources<'d> {
        pub(super) fn collect(
            document_root: HtmlElement<'d>,
            compiled_svg: HtmlElement<'d>,
        ) -> Self {
            let mut by_fragment = HashMap::new();
            let mut stack = vec![document_root];
            while let Some(element) = stack.pop() {
                let mut children = Vec::new();
                let mut child = element.first_element_child();
                while let Some(next) = child {
                    children.push(next);
                    child = next.next_element_sibling();
                }
                stack.extend(children.into_iter().rev());

                if has_use_ancestor(element) {
                    continue;
                }
                let Some(id) = element_id(element) else {
                    continue;
                };
                by_fragment.entry(id).or_insert_with(|| {
                    if element.local_name_string() == "marker" {
                        Resource::Marker {
                            element,
                            inside_compiled_svg: is_inside(element, compiled_svg),
                        }
                    } else {
                        Resource::Other
                    }
                });
            }
            Self { by_fragment }
        }

        pub(super) fn lookup(&self, fragment: &str) -> Lookup<'d> {
            match self.by_fragment.get(fragment) {
                None | Some(Resource::Other) => Lookup::Invalid,
                Some(Resource::Marker {
                    inside_compiled_svg: false,
                    ..
                }) => Lookup::Outside,
                Some(Resource::Marker { element, .. }) => Lookup::Marker(*element),
            }
        }

        /// Whether any marker property selected by an authored vertex resolves
        /// to an actual marker resource.
        ///
        /// Missing ids, wrong-type targets, and an unselected marker kind are
        /// Chromium-equivalent to `none`: they must not force the client's
        /// combined marker/effect compositing route. A selected marker remains
        /// active even when its viewport or source later paints nothing.
        pub(super) fn has_selected_resource(
            &self,
            references: &References,
            positions: &[crate::svg_path::MarkerPosition],
        ) -> Result<bool, CompileError> {
            let mut selected = false;
            for position in positions {
                let Some(fragment) = references.selected(position.kind) else {
                    continue;
                };
                match self.lookup(fragment) {
                    Lookup::Invalid => {}
                    Lookup::Outside => {
                        return Err(CompileError::UnsupportedMarker(format!(
                            "url(#{fragment}) resolves outside the compiled SVG subtree"
                        )));
                    }
                    Lookup::Marker(_) => selected = true,
                }
            }
            Ok(selected)
        }
    }

    fn has_use_ancestor(element: HtmlElement<'_>) -> bool {
        let mut current = element.traversal_parent();
        while let Some(parent) = current {
            if parent.local_name_string() == "use" {
                return true;
            }
            current = parent.traversal_parent();
        }
        false
    }

    fn is_inside(element: HtmlElement<'_>, ancestor: HtmlElement<'_>) -> bool {
        let mut current = Some(element);
        while let Some(node) = current {
            if node.node_id() == ancestor.node_id() {
                return true;
            }
            current = node.traversal_parent();
        }
        false
    }

    fn element_id(element: HtmlElement<'_>) -> Option<String> {
        if let DemoNodeData::Element(data) = &element.dom_node().data {
            data.id_attr.as_ref().map(ToString::to_string)
        } else {
            None
        }
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub(super) struct References {
        pub(super) start: Option<String>,
        pub(super) mid: Option<String>,
        pub(super) end: Option<String>,
    }

    impl References {
        pub(super) fn is_empty(&self) -> bool {
            self.start.is_none() && self.mid.is_none() && self.end.is_none()
        }

        pub(super) fn selected(&self, kind: crate::svg_path::MarkerType) -> Option<&str> {
            match kind {
                crate::svg_path::MarkerType::Start => self.start.as_deref(),
                crate::svg_path::MarkerType::Mid => self.mid.as_deref(),
                crate::svg_path::MarkerType::End => self.end.as_deref(),
            }
        }
    }

    pub(super) fn inherited_references(
        element: HtmlElement<'_>,
    ) -> Result<References, CompileError> {
        Ok(References {
            start: inherited_reference(element, "marker-start")?,
            mid: inherited_reference(element, "marker-mid")?,
            end: inherited_reference(element, "marker-end")?,
        })
    }

    fn inherited_reference(
        element: HtmlElement<'_>,
        property: &str,
    ) -> Result<Option<String>, CompileError> {
        let mut current = Some(element);
        while let Some(candidate) = current {
            if let Some(raw) = get_attr(candidate, property) {
                let mut input = ParserInput::new(&raw);
                let mut parser = Parser::new(&mut input);
                let parsed_url: Result<_, cssparser::ParseError<'_, ()>> =
                    parser.parse_entirely(|input| input.expect_url().map_err(Into::into));
                if let Ok(url) = parsed_url {
                    let url = url.to_string();
                    if url.contains("/*") {
                        // A comment inside url() makes a bad URL token in
                        // Chromium; the invalid hint disappears and inherited
                        // marker state remains visible.
                    } else {
                        let base = ::url::Url::parse("about:blank").expect("fixed URL base");
                        let resolved = base.join(&url).map_err(|_| {
                            CompileError::UnsupportedMarker(format!(
                                "{property} url({url}) is a relative external reference; this compiler owns no resource base or I/O"
                            ))
                        })?;
                        let Some(fragment) =
                            crate::svg_paint_server::same_document_fragment(&resolved)
                        else {
                            return Err(CompileError::UnsupportedMarker(format!(
                                "{property} url({resolved}) is external; this compiler owns no resource I/O"
                            )));
                        };
                        return Ok(Some(fragment.to_string()));
                    }
                } else if let Some(ident) = entire_ident(&raw) {
                    match ident.to_ascii_lowercase().as_str() {
                        "none" | "initial" => return Ok(None),
                        // The property is inherited. These CSS-wide values
                        // expose the parent value at this direct hint seat.
                        "inherit" | "unset" | "revert" | "revert-layer" => {}
                        _ => {}
                    }
                } else if first_function(&raw, "var") {
                    return Err(CompileError::UnsupportedMarker(format!(
                        "{property} presentation attribute uses var(), whose substitution is not represented at this Stylo pin"
                    )));
                }
                // Every other malformed presentation hint is absent; keep
                // walking because marker properties inherit.
            }
            current = candidate.traversal_parent();
        }
        Ok(None)
    }

    fn entire_ident(raw: &str) -> Option<String> {
        let mut input = ParserInput::new(raw);
        let mut parser = Parser::new(&mut input);
        let parsed: Result<_, cssparser::ParseError<'_, ()>> =
            parser.parse_entirely(|input| input.expect_ident_cloned().map_err(Into::into));
        parsed.ok().map(|ident| ident.to_string())
    }

    fn first_function(raw: &str, expected: &str) -> bool {
        let mut input = ParserInput::new(raw);
        let mut parser = Parser::new(&mut input);
        matches!(
            parser.next().ok(),
            Some(Token::Function(name)) if name.eq_ignore_ascii_case(expected)
        )
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Units {
        StrokeWidth,
        UserSpaceOnUse,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub(super) enum Orient {
        Angle(f32),
        Auto,
        AutoStartReverse,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub(super) enum ViewBox {
        None,
        Degenerate,
        Mapped((f32, f32, f32, f32)),
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub(super) struct Viewport {
        pub(super) width: f32,
        pub(super) height: f32,
        pub(super) ref_x: f32,
        pub(super) ref_y: f32,
        pub(super) units: Units,
        pub(super) orient: Orient,
        pub(super) view_box: ViewBox,
        pub(super) preserve_aspect_ratio: PreserveAspectRatio,
    }

    pub(super) fn viewport(
        marker: HtmlElement<'_>,
        viewport_bases: PercentBases,
        has_author_css: bool,
    ) -> Result<Viewport, CompileError> {
        patrol_marker_root(marker, has_author_css)?;
        let units = match get_attr(marker, "markerUnits").as_deref() {
            Some("userSpaceOnUse") => Units::UserSpaceOnUse,
            Some("strokeWidth") | None => Units::StrokeWidth,
            // Case-sensitive enum; an invalid value selects the initial.
            _ => Units::StrokeWidth,
        };
        let width = length(marker, "markerWidth", viewport_bases.width, 3.0)?;
        let height = length(marker, "markerHeight", viewport_bases.height, 3.0)?;
        let ref_x = length(marker, "refX", viewport_bases.width, 0.0)?;
        let ref_y = length(marker, "refY", viewport_bases.height, 0.0)?;
        let orient = orient(marker)?;
        let view_box = view_box(marker);
        let preserve_aspect_ratio = match get_attr(marker, "preserveAspectRatio") {
            Some(raw) => parse_preserve_aspect_ratio(&raw).map_err(|error| {
                CompileError::UnsupportedMarker(format!(
                    "marker preserveAspectRatio is not admitted: {error}"
                ))
            })?,
            None => PreserveAspectRatio::default(),
        };
        Ok(Viewport {
            width,
            height,
            ref_x,
            ref_y,
            units,
            orient,
            view_box,
            preserve_aspect_ratio,
        })
    }

    fn patrol_marker_root(
        marker: HtmlElement<'_>,
        has_author_css: bool,
    ) -> Result<(), CompileError> {
        if has_author_css {
            return Err(CompileError::UnsupportedMarker(
                "a used marker in a document with author CSS needs resource-side selector attribution at the pinned marker cascade boundary"
                    .to_string(),
            ));
        }
        if get_attr(marker, "overflow").is_some()
            || get_attr(marker, "style")
                .is_some_and(|style| css_declares_property(&style, "overflow"))
        {
            return Err(CompileError::UnsupportedMarker(
                "authored overflow on <marker> is outside the default hidden viewport-clip profile"
                    .to_string(),
            ));
        }
        if ["filter", "mask", "clip-path"].iter().any(|name| {
            get_attr(marker, name).is_some()
                || get_attr(marker, "style")
                    .is_some_and(|style| css_declares_property(&style, name))
        }) {
            return Err(CompileError::UnsupportedMarker(
                "an effect on the <marker> resource root needs marker-source effect composition"
                    .to_string(),
            ));
        }
        if element_has_computed_transform(marker)? {
            return Err(CompileError::UnsupportedMarker(
                "transform on the <marker> resource root is outside the admitted viewport mapping"
                    .to_string(),
            ));
        }
        let patrol = patrol_computed_style(marker, false)?;
        if patrol.opacity != 1.0 {
            return Err(CompileError::UnsupportedMarker(
                "opacity on the <marker> resource root needs one source compositing scope"
                    .to_string(),
            ));
        }
        if let DemoNodeData::Element(data) = &marker.dom_node().data
            && let Some(attribute) = data.attrs.iter().find_map(|attribute| {
                let local = attribute.name.local.as_ref();
                RENDERING_ATTRIBUTES_NOT_CONSUMED
                    .contains(&local)
                    .then(|| local.to_string())
            })
        {
            return Err(CompileError::UnsupportedMarker(format!(
                "resource-root rendering declaration {attribute} on <marker> can inherit into its source subtree, outside the M1 source profile"
            )));
        }
        if let Some(style) = get_attr(marker, "style")
            && let Some(property) = unrepresented_property(&style)
        {
            return Err(CompileError::UnsupportedMarker(format!(
                "resource-root rendering declaration {property} on <marker> can inherit into its source subtree, outside the M1 source profile"
            )));
        }
        Ok(())
    }

    fn length(
        element: HtmlElement<'_>,
        name: &str,
        percentage_basis: f32,
        initial: f32,
    ) -> Result<f32, CompileError> {
        let Some(raw) = get_attr(element, name) else {
            return Ok(initial);
        };
        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        let first = parser.next().ok().cloned();
        if matches!(
            first,
            Some(Token::Function(ref function))
                if function.eq_ignore_ascii_case("var") || function.eq_ignore_ascii_case("calc")
        ) {
            let function = match first {
                Some(Token::Function(function)) => function,
                _ => unreachable!(),
            };
            return Err(CompileError::UnsupportedMarker(format!(
                "marker {name} uses {function}(), whose computed length is not represented by the direct resource decoder"
            )));
        }
        let value = if parser.is_exhausted() {
            match first {
                Some(Token::Number { value, .. }) => Some(value),
                Some(Token::Percentage { unit_value, .. }) => Some(percentage_basis * unit_value),
                Some(Token::Dimension { value, unit, .. }) if unit.eq_ignore_ascii_case("px") => {
                    Some(value)
                }
                Some(Token::Dimension { unit, .. }) => {
                    return Err(CompileError::UnsupportedMarker(format!(
                        "marker {name} uses {unit} units, whose basis is not admitted"
                    )));
                }
                Some(Token::Ident(ident))
                    if matches!(
                        ident.to_ascii_lowercase().as_str(),
                        "initial" | "inherit" | "unset" | "revert" | "revert-layer"
                    ) =>
                {
                    return Err(CompileError::UnsupportedMarker(format!(
                        "marker {name} uses the CSS-wide value {ident}, whose resource-side cascade is not represented at this Stylo pin"
                    )));
                }
                // SVG 2 ref keywords are valid standard-track values, but
                // Chromium 149 drops all of them to initial zero. Keep that
                // measured browser behavior explicit rather than inventing
                // marker-viewBox alignment.
                Some(Token::Ident(ident))
                    if matches!(
                        (name, ident.to_ascii_lowercase().as_str()),
                        ("refX", "left" | "center" | "right")
                            | ("refY", "top" | "center" | "bottom")
                    ) =>
                {
                    Some(initial)
                }
                _ => None,
            }
        } else {
            None
        };
        let Some(value) = value.filter(|value| value.is_finite()) else {
            // Invalid marker resource hints select their initial values.
            return Ok(initial);
        };
        if !(WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX).contains(&value) {
            return Err(CompileError::UnsupportedMarker(format!(
                "marker {name} exceeds the admitted Web used-value range"
            )));
        }
        Ok(value)
    }

    fn orient(element: HtmlElement<'_>) -> Result<Orient, CompileError> {
        let Some(raw) = get_attr(element, "orient") else {
            return Ok(Orient::Angle(0.0));
        };
        // Blink's SVG-angle keyword route is case-sensitive and does not trim
        // the authored token. Numeric angles take the CSS token route below,
        // where surrounding whitespace is accepted.
        if raw == "auto" {
            return Ok(Orient::Auto);
        }
        if raw == "auto-start-reverse" {
            return Ok(Orient::AutoStartReverse);
        }
        if let Some(ident) = entire_ident(&raw) {
            return Ok(match ident.to_ascii_lowercase().as_str() {
                "initial" | "inherit" | "unset" | "revert" | "revert-layer" => {
                    return Err(CompileError::UnsupportedMarker(format!(
                        "marker orient uses the CSS-wide value {ident}, whose resource-side cascade is not represented at this Stylo pin"
                    )));
                }
                _ => Orient::Angle(0.0),
            });
        }
        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        let first = parser.next().ok().cloned();
        if matches!(
            first,
            Some(Token::Function(ref function))
                if function.eq_ignore_ascii_case("var") || function.eq_ignore_ascii_case("calc")
        ) {
            return Err(CompileError::UnsupportedMarker(
                "marker orient uses CSS math or var(), whose resource-side computed angle is not represented"
                    .to_string(),
            ));
        }
        let degrees = if parser.is_exhausted() {
            match first {
                Some(Token::Number { value, .. }) => Some(value),
                Some(Token::Dimension { value, unit, .. }) if unit.eq_ignore_ascii_case("deg") => {
                    Some(value)
                }
                Some(Token::Dimension { value, unit, .. }) if unit.eq_ignore_ascii_case("rad") => {
                    Some(value.to_degrees())
                }
                Some(Token::Dimension { value, unit, .. }) if unit.eq_ignore_ascii_case("grad") => {
                    Some(value * 0.9)
                }
                Some(Token::Dimension { value, unit, .. }) if unit.eq_ignore_ascii_case("turn") => {
                    Some(value * 360.0)
                }
                _ => None,
            }
        } else {
            None
        };
        Ok(Orient::Angle(
            degrees.filter(|value| value.is_finite()).unwrap_or(0.0),
        ))
    }

    fn view_box(element: HtmlElement<'_>) -> ViewBox {
        let Some(raw) = get_attr(element, "viewBox") else {
            return ViewBox::None;
        };
        let Some(values) = crate::svg_number_list::parse(&raw) else {
            return ViewBox::None;
        };
        let [x, y, width, height] = values.as_slice() else {
            return ViewBox::None;
        };
        if ![*x, *y, *width, *height].into_iter().all(f32::is_finite) {
            return ViewBox::None;
        }
        if *width == 0.0 || *height == 0.0 {
            ViewBox::Degenerate
        } else if *width < 0.0 || *height < 0.0 {
            ViewBox::None
        } else {
            ViewBox::Mapped((*x, *y, *width, *height))
        }
    }

    pub(super) fn instance_angle(orient: Orient, position: crate::svg_path::MarkerPosition) -> f32 {
        match orient {
            Orient::Angle(angle) => angle,
            Orient::Auto => position.angle,
            Orient::AutoStartReverse if position.kind == crate::svg_path::MarkerType::Start => {
                position.angle + 180.0
            }
            Orient::AutoStartReverse => position.angle,
        }
    }

    /// Blink's marker transform rotates through its double affine helper even
    /// though the stored marker angle is float. The matrix that reaches Skia
    /// is therefore double-trig rounded to f32, not f32 radians/trig as on the
    /// ordinary computed-transform route.
    fn rotation_components(degrees: f32) -> (f32, f32) {
        const EXACT_QUARTER_TURN_LIMIT: f32 = 360.0 * 1024.0;
        if degrees.abs() <= EXACT_QUARTER_TURN_LIMIT && degrees % 90.0 == 0.0 {
            return match (degrees / 90.0).rem_euclid(4.0) as i32 {
                0 => (0.0, 1.0),
                1 => (1.0, 0.0),
                2 => (0.0, -1.0),
                _ => (-1.0, 0.0),
            };
        }
        let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
        (sin as f32, cos as f32)
    }

    /// Build Blink's translate/rotate/scale/reference sequence in its one
    /// double affine before rounding the six matrix components for Skia.
    pub(super) fn placement(
        position: (f32, f32),
        degrees: f32,
        scale: f32,
        mapped_reference: (f32, f32),
    ) -> AffineTransform {
        let (sin_f32, cos_f32) = rotation_components(degrees);
        let sin = f64::from(sin_f32);
        let cos = f64::from(cos_f32);
        let scale = f64::from(scale);
        let a = cos * scale;
        let c = -sin * scale;
        let b = sin * scale;
        let d = cos * scale;
        let ref_x = f64::from(mapped_reference.0);
        let ref_y = f64::from(mapped_reference.1);
        let e = f64::from(position.0) - a * ref_x - c * ref_y;
        let f = f64::from(position.1) - b * ref_x - d * ref_y;
        AffineTransform::from_acebdf(a as f32, c as f32, e as f32, b as f32, d as f32, f as f32)
    }

    pub(super) fn patrol_source_tree(marker: HtmlElement<'_>) -> Result<(), CompileError> {
        let mut stack = Vec::new();
        let mut child = marker.first_element_child();
        while let Some(next) = child {
            stack.push(next);
            child = next.next_element_sibling();
        }
        while let Some(element) = stack.pop() {
            let tag = element.local_name_string();
            if is_animation_element(&tag) {
                return Err(CompileError::UnsupportedMarker(
                    "animation inside a used marker source needs the marker sampling inventory"
                        .to_string(),
                ));
            }
            if tag == "svg" {
                return Err(CompileError::UnsupportedMarker(
                    "a nested <svg> viewport inside a used marker source is outside the admitted marker-source program"
                        .to_string(),
                ));
            }
            if matches!(
                tag.as_str(),
                "use"
                    | "text"
                    | "image"
                    | "foreignObject"
                    | "filter"
                    | "mask"
                    | "clipPath"
                    | "linearGradient"
                    | "radialGradient"
                    | "pattern"
            ) {
                return Err(CompileError::UnsupportedMarker(format!(
                    "a <{tag}> inside a used marker source is outside the admitted static solid subtree"
                )));
            }
            let mut child = element.first_element_child();
            while let Some(next) = child {
                stack.push(next);
                child = next.next_element_sibling();
            }
        }
        Ok(())
    }

    pub(super) fn patrol_source_items(items: &[FrameItem]) -> Result<(), CompileError> {
        if items.len() > MAX_SOURCE_ITEMS {
            return Err(CompileError::UnsupportedMarker(format!(
                "one marker source emits {} frame items; the admitted limit is {MAX_SOURCE_ITEMS}",
                items.len()
            )));
        }
        for item in items {
            let FrameItem::Node(node) = item else {
                return Err(CompileError::UnsupportedMarker(
                    "a marker source needs an opacity, clip, mask, or filter scope outside the admitted simple subtree"
                        .to_string(),
                ));
            };
            if node.paints.pattern().is_some()
                || node
                    .paints
                    .iter()
                    .any(|paint| !matches!(paint, cg::Paint::Solid(_)))
                || node.stroke.as_ref().is_some_and(|stroke| {
                    stroke.paints().pattern().is_some()
                        || stroke
                            .paints()
                            .iter()
                            .any(|paint| !matches!(paint, cg::Paint::Solid(_)))
                })
            {
                return Err(CompileError::UnsupportedMarker(
                    "a marker source resolves a paint server outside the admitted solid/context-solid profile"
                        .to_string(),
                ));
            }
        }
        Ok(())
    }
}

/// The recursive descent that materializes shapes in painter order.
///
/// Containers are **flattened** wherever flattening is exact: a `<g>`
/// contributes its transform and its place in paint order, both of which
/// compose into the per-node affine and the ordered item stream. The
/// group-scope rung added the one construct that breaks flattening —
/// element `opacity` — consumed by the measured one-pass rule: a single
/// un-transformed draw either folds into a direct solid's alpha product or
/// keeps a separate post-paint factor for a valid paint server. Every other
/// opacity emits a real [`rframe::Scope`] (an isolated layer). Chromium's
/// routes differ by code values, so the split is measured meaning, not an
/// optimization.
/// Geometric `clip-path` wraps a completed span in resolved path coverage;
/// same-document image masks wrap it in a checked target/source composite,
/// and resolved filter programs wrap it in an isolated image operation.
/// Computed blending adds only the source boundaries its descendants need.
struct ChildWalk<'a> {
    values: &'a EffectiveValues,
    mode: CompileMode,
    degradations: &'a mut Vec<Degradation>,
    /// Targets of load-active authored-state overrides, best-effort only —
    /// non-empty exactly when the construction pass found attributable
    /// overrides. The walk leaves each out and declares it here, where the
    /// stable path and document order are known.
    override_skips: &'a HashMap<NodeId, String>,
    /// Whether the document carries any author stylesheet — the `<use>`
    /// patrol's document fact (see [`document_has_author_css`]).
    has_author_css: bool,
    /// The document's paint-resource id table: built once before the walk,
    /// first-id-wins, shadow-content excluded.
    servers: &'a PaintServers<'a>,
    /// The corresponding geometric-clip resource table. Resources resolve to
    /// source-neutral geometry before they cross into `rframe`.
    clips: &'a clip_path::Resources<'a>,
    /// Same-document SVG mask resources. Their source children compile lazily
    /// only when a visible target references them.
    masks: &'a mask_resource::Resources<'a>,
    /// Same-document filter graphs. Authored lookup and named results resolve
    /// here; only checked numeric operation nodes cross into `rframe`.
    filters: &'a filter_resource::Resources<'a>,
    /// Same-document SVG marker resources. Marker instances flatten to
    /// ordinary items; this table and every authored vertex stay producer-side.
    markers: &'a marker_resource::Resources<'a>,
    /// Per-client SVG pattern resolver. It compiles each selected source
    /// subtree into a nested source-neutral frame program.
    patterns: &'a PatternCompiler<'a>,
    /// Complete geometry boxes of expanded `<use>` instances, in each use
    /// element's own user space. They are measured before paint resolution so
    /// a context URL never learns its reference box from whichever leaf
    /// happened to compile first.
    use_boxes: HashMap<NodeId, Option<Rectangle>>,
    /// Fill-geometry boxes in each target's own user space, shared with the
    /// context-paint prepass. Containers need these for objectBoundingBox
    /// clips; leaf nodes carry the same box on their resolved geometry.
    effect_boxes: HashMap<NodeId, Option<Rectangle>>,
    /// Nearest use last. A context keyword selects from this stack and a
    /// selected context keyword continues at the next outer entry.
    paint_contexts: Vec<PaintContext<'a>>,
    /// Cumulative frame mapping for context-paint coordinates. It includes
    /// the viewport and every computed `transform`, but deliberately omits
    /// every `<use x/y>` translation: Chromium applies those translations to
    /// the resolved paint along with the consuming clone instead of cancelling
    /// them during owner-to-leaf rebasing. The capability probe discriminates
    /// nested and immediate-owner cases from doubled and cancelled controls.
    context_paint_transform: AffineTransform,
    /// The declared font environment (the text rung). Empty unless the host
    /// declared fonts, so a `<text>` in an undeclared document refuses by
    /// name instead of reaching for an ambient face.
    fonts: &'a textlayout::Environment,
    items: Vec<FrameItem>,
    /// Lazily allocated, identity-indexed tombstones for redundant normal
    /// isolation. Keeping balanced placeholders during the walk avoids moving
    /// an entire descendant span for each enclosing isolation. Program exit
    /// compacts once; identity rewind also truncates this ledger.
    elided_blends: Vec<bool>,
    /// The materialized nodes that are direct children of the root `<svg>`
    /// — the animation inventory's candidate targets, which it narrows
    /// further to `<rect>`.
    top_level_shapes: Vec<NodeId>,
    /// Mask resources currently compiling as source images. The stack makes
    /// descendant cycles and pathological nesting explicit refusals.
    active_masks: Vec<NodeId>,
    /// Pattern resources whose source programs are currently compiling.
    /// Nested pattern paints may recurse, but a source cycle never can.
    active_patterns: Vec<NodeId>,
    /// Used marker resources currently compiling. M1 admits no nested marker
    /// source; the stack names that boundary and prevents cycles.
    active_markers: Vec<NodeId>,
    next_id: u64,
}

#[derive(Clone, Copy)]
struct PaintContext<'d> {
    element: HtmlElement<'d>,
    /// `None` means an unsupported descendant made the box unknowable. A
    /// context solid remains usable, but a context paint server refuses by
    /// name instead of silently using a partial box.
    reference_box: Option<Rectangle>,
    /// Mapping from the context element's paint-coordinate space into frame
    /// space. Computed transforms participate; `<use x/y>` translations do
    /// not, so every translation in a nested consumption chain accumulates.
    to_frame: AffineTransform,
}

impl<'a> ChildWalk<'a> {
    fn opacity_scope(
        &mut self,
        start: usize,
        opacity: f32,
        source_to_stream: AffineTransform,
        facts: &mut SpanFacts,
    ) -> Result<FrameItem, CompileError> {
        if facts.has_opacity_source_paint
            && (!self.active_patterns.is_empty()
                || !self.active_masks.is_empty()
                || !self.active_markers.is_empty())
        {
            return Err(opacity_source_refusal(
                "needs its mask, pattern, or marker source-program profile",
            ));
        }
        let scope = opacity_source_scope_item(
            &mut self.next_id,
            opacity,
            &self.items[start..],
            source_to_stream,
            *facts,
            &self.elided_blends,
        )?;
        if let FrameItem::ScopeBegin(scope) = &scope
            && matches!(scope.effect, ScopeEffect::Opacity(group) if group.source_domain().is_some())
        {
            facts.has_opacity_source_domain = true;
        }
        facts.has_opacity_source_paint = false;
        Ok(scope)
    }

    fn reset_next_id(&mut self, next_id: u64) {
        self.next_id = next_id;
        self.elided_blends.truncate(next_id as usize);
    }

    fn elide_blend(&mut self, identity: u64) {
        if self.elided_blends.len() < identity as usize {
            self.elided_blends.resize(identity as usize, false);
        }
        self.elided_blends[identity as usize - 1] = true;
    }

    fn compact_elided_blends(&mut self) {
        if self.elided_blends.is_empty() {
            return;
        }
        let mut scopes = Vec::new();
        self.items.retain(|item| match item {
            FrameItem::ScopeBegin(scope) => {
                let elided = self
                    .elided_blends
                    .get(scope.owner.identity().get() as usize - 1)
                    .copied()
                    .unwrap_or(false);
                debug_assert!(
                    !elided
                        || matches!(scope.effect, ScopeEffect::Blend(blend)
                    if blend.mode() == ScopeBlendMode::Normal && blend.opacity().is_none())
                );
                scopes.push(elided);
                !elided
            }
            FrameItem::ScopeEnd => !scopes.pop().expect("balanced staged scope"),
            _ => true,
        });
        debug_assert!(scopes.is_empty());
        self.elided_blends.clear();
    }

    fn resolve_clip(
        &self,
        element: HtmlElement<'a>,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        bases: PercentBases,
    ) -> Result<Option<ClipPath>, CompileError> {
        clip_path::resolve(
            self.clips,
            element,
            target_to_frame,
            target_box,
            self.values,
            bases,
            self.has_author_css,
            self.override_skips,
        )
    }

    fn resolve_mask(
        &self,
        element: HtmlElement<'a>,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        bases: PercentBases,
    ) -> Result<Option<mask_resource::Invocation<'a>>, CompileError> {
        mask_resource::resolve(
            self.masks,
            element,
            target_to_frame,
            target_box,
            bases,
            self.override_skips,
            &self.active_masks,
        )
    }

    fn resolve_filter(
        &self,
        element: HtmlElement<'a>,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        bases: PercentBases,
    ) -> Result<filter_resource::Resolution, CompileError> {
        filter_resource::resolve(
            self.filters,
            element,
            target_to_frame,
            target_box,
            bases,
            self.override_skips,
            self.servers,
            &self.paint_contexts,
        )
    }

    /// Wrap a completed target span in one source-neutral resolved filter
    /// program. Lookup, named results, units, and source grammar have already
    /// disappeared; the scope carries only the checked graph facts.
    fn wrap_span_with_filter(
        &mut self,
        checkpoint: usize,
        mut facts: SpanFacts,
        mut filter: Filter,
    ) -> Result<SpanFacts, CompileError> {
        if facts.has_opacity_source_domain {
            return Err(opacity_source_refusal(
                "needs its enclosing filter or mask profile",
            ));
        }
        patrol_image_source_extent(facts)?;
        // Effect participation survives command elision: an invisible input
        // can still change the enclosure used by an enclosing gradient blend.
        if facts.has_geometry {
            facts.linear_source_boundary = facts
                .linear_source_boundary
                .or(Some("with a filtered source contributor"));
        }
        if facts.draws == 0 && !facts.has_scope {
            if !filter.program().may_paint_transparent_input() {
                return Ok(facts);
            }
            filter = filter.with_transparent_source();
        }
        self.items
            .insert(checkpoint, filter_scope_item(&mut self.next_id, filter));
        self.items.push(FrameItem::ScopeEnd);
        facts = SpanFacts {
            draws: 0,
            opacity_passes: 0,
            has_scope: true,
            has_image_effect: true,
            has_opacity_source_paint: false,
            escaping_blend: false,
            ..facts
        };
        Ok(facts)
    }

    /// Wrap a completed target span in a resolved image mask, then compile the
    /// mask source under strict transactional semantics. A source-side gap
    /// removes the whole affected target in best effort; partial mask paint
    /// can therefore never escape as a wrong pixel.
    fn wrap_span_with_mask(
        &mut self,
        checkpoint: usize,
        mut facts: SpanFacts,
        invocation: Option<mask_resource::Invocation<'a>>,
        target_path: &str,
        depth: usize,
    ) -> Result<SpanFacts, CompileError> {
        let Some(invocation) = invocation else {
            return Ok(facts);
        };
        if facts.has_opacity_source_domain {
            return Err(opacity_source_refusal(
                "needs its enclosing filter or mask profile",
            ));
        }
        patrol_image_source_extent(facts)?;
        if facts.has_geometry {
            facts.linear_source_boundary = facts
                .linear_source_boundary
                .or(Some("with a masked source contributor"));
        }
        if facts.draws == 0 && !facts.has_scope {
            return Ok(facts);
        }
        if subtree_contains_nested_svg(invocation.element) {
            return Err(CompileError::UnsupportedMask(
                "a nested <svg> viewport inside a mask source is outside the admitted mask-source program"
                    .to_string(),
            ));
        }

        let source_next_id = self.next_id;
        let degradation_checkpoint = self.degradations.len();
        let mask_id = self.next_id + 1;
        self.next_id += 1;
        let owner = VisualRef::new(Identity::new(mask_id), Provenance::new(mask_id));
        self.items.insert(
            checkpoint,
            FrameItem::MaskBegin(Mask::new(owner, invocation.mode, invocation.region)),
        );
        self.items.push(FrameItem::MaskSource);

        let previous_mode = self.mode;
        let previous_context_transform = self.context_paint_transform;
        let previous_paint_contexts = std::mem::take(&mut self.paint_contexts);
        self.mode = CompileMode::Strict;
        self.context_paint_transform = invocation.content_to_frame;
        self.active_masks.push(invocation.element.node_id());
        let source_path = format!("{target_path}/mask-source(#{})", invocation.fragment);
        let source_result = self.compile_children(
            invocation.element,
            invocation.content_to_frame,
            invocation.source_bases,
            &source_path,
            depth + 1,
            1.0,
        );
        self.active_masks.pop();
        self.mode = previous_mode;
        self.context_paint_transform = previous_context_transform;
        self.paint_contexts = previous_paint_contexts;

        let source_result = match source_result {
            Ok(result) if self.degradations.len() == degradation_checkpoint => Ok(result),
            Ok(_) => {
                let reason = self
                    .degradations
                    .get(degradation_checkpoint)
                    .map(|degradation| degradation.reason().to_string())
                    .unwrap_or_else(|| "mask source was partially degraded".to_string());
                Err(CompileError::UnsupportedMask(format!(
                    "mask source cannot be compiled completely: {reason}"
                )))
            }
            Err(error) => Err(CompileError::UnsupportedMask(format!(
                "mask source cannot be compiled completely: {error}"
            ))),
        };
        self.degradations.truncate(degradation_checkpoint);
        if let Err(error) = source_result {
            self.items.truncate(checkpoint);
            self.reset_next_id(source_next_id);
            return Err(error);
        }

        self.items.push(FrameItem::MaskEnd);
        facts = SpanFacts {
            draws: 0,
            opacity_passes: 0,
            has_scope: true,
            has_image_effect: true,
            has_opacity_source_paint: false,
            escaping_blend: false,
            ..facts
        };
        Ok(facts)
    }

    /// Apply an already-resolved element opacity outside a completed effect or
    /// marker span. Those spans contain multiple draws/scopes, so Chromium
    /// never takes the ordinary one-pass alpha fold for this branch.
    fn wrap_masked_span_with_opacity(
        &mut self,
        checkpoint: usize,
        mut facts: SpanFacts,
        opacity: f32,
    ) -> Result<SpanFacts, CompileError> {
        let has_subject =
            facts.has_geometry || facts.opacity_passes > 0 || facts.has_scope || facts.has_opacity;
        // Filters and masks consume the bare-source fact when they finish
        // their image. A marker client still has separate fill/stroke/marker
        // operations here; treating those as a completed image loses its
        // paint-server source enclosure.
        if opacity > 0.0 && opacity < 1.0 && has_subject && facts.has_opacity_source_paint {
            return Err(opacity_source_refusal(
                "needs its marker-client source profile",
            ));
        }
        if opacity == 0.0 && has_subject {
            self.items.truncate(checkpoint);
            facts = SpanFacts {
                has_opacity: true,
                has_geometry: facts.has_geometry,
                transformed: facts.transformed,
                ..SpanFacts::default()
            };
        } else if opacity < 1.0 && has_subject {
            let materialized = facts.draws > 0 || facts.has_scope;
            if materialized {
                self.items
                    .insert(checkpoint, scope_item(&mut self.next_id, opacity));
                self.items.push(FrameItem::ScopeEnd);
            }
            facts = SpanFacts {
                draws: 0,
                opacity_passes: 0,
                has_scope: materialized,
                has_opacity: true,
                escaping_blend: false,
                ..facts
            };
        }
        Ok(facts)
    }

    /// Wrap a completed target span in its geometric clip. The insertion point
    /// precedes the target's own opacity work, making clip outer and opacity
    /// inner — the exact same-element order Chromium's byte probe selects.
    fn wrap_span_with_clip(
        &mut self,
        checkpoint: usize,
        facts: SpanFacts,
        clip: Option<ClipPath>,
    ) -> SpanFacts {
        self.wrap_span_with_clip_boundary(checkpoint, facts, clip, false)
    }

    fn wrap_span_with_clip_boundary(
        &mut self,
        checkpoint: usize,
        mut facts: SpanFacts,
        clip: Option<ClipPath>,
        isolate_blending: bool,
    ) -> SpanFacts {
        if clip.is_some() && facts.has_geometry {
            facts.linear_source_boundary = facts
                .linear_source_boundary
                .or(Some("with a clipped source contributor"));
        }
        if let Some(clip) = clip
            && (facts.draws > 0 || facts.has_scope)
        {
            if blend_clip_precision_boundary(&clip) {
                facts.blend_precision_boundary = facts
                    .blend_precision_boundary
                    .or(Some("with curved, subpixel, or rotated clip coverage"));
            }
            if isolate_blending && facts.escaping_blend {
                let blend = blend_scope_item(
                    &mut self.next_id,
                    ScopeBlend::new(ScopeBlendMode::Normal, None),
                );
                let clip = clip_scope_item(&mut self.next_id, clip);
                // One exact-size gap shifts the existing clip's suffix once,
                // not a second time for the added isolation boundary. The
                // legacy clip walk is still depth-dependent; this is not a
                // claim that the whole compiler has become linear.
                self.items.splice(checkpoint..checkpoint, [clip, blend]);
                self.items.push(FrameItem::ScopeEnd);
                facts.has_blend = true;
                facts.escaping_blend = false;
            } else {
                self.items
                    .insert(checkpoint, clip_scope_item(&mut self.next_id, clip));
            }
            self.items.push(FrameItem::ScopeEnd);
            facts = SpanFacts {
                draws: 0,
                opacity_passes: 0,
                has_scope: true,
                ..facts
            };
        }
        facts
    }

    /// Authored SVG clip-path groups blend descendants, unlike the plain
    /// viewport clip above. Carry the existing escaping-backdrop fact upward
    /// rather than rescanning descendants or isolating every neutral group.
    fn wrap_span_with_svg_clip(
        &mut self,
        checkpoint: usize,
        facts: SpanFacts,
        clip: Option<ClipPath>,
        already_isolated: bool,
    ) -> SpanFacts {
        self.wrap_span_with_clip_boundary(checkpoint, facts, clip, !already_isolated)
    }

    /// Compile a parent's children in painter order, accumulating the span
    /// facts the parent's own opacity decision reads. `replay_opacity` is an
    /// enclosing container's one-pass factor mid-replay (see
    /// [`ChildWalk::compile_container`]); it is `1.0` on the first pass.
    fn compile_children(
        &mut self,
        parent: HtmlElement<'a>,
        transform: AffineTransform,
        bases: PercentBases,
        parent_path: &str,
        depth: usize,
        replay_opacity: f32,
    ) -> Result<SpanFacts, CompileError> {
        let mut facts = SpanFacts::default();
        let mut ordinals = HashMap::<String, usize>::new();
        let mut child = parent.first_element_child();
        while let Some(c) = child {
            let tag = c.local_name_string();
            let ordinal = {
                let ordinal = ordinals.entry(tag.clone()).or_default();
                *ordinal += 1;
                *ordinal
            };
            let path = format!("{parent_path}/{tag}[{ordinal}]");
            // The target of a load-active authored-state override: left out
            // of the frame and declared here, where the walk knows its
            // stable path — so override skips keep document order with
            // every other skip. Strict never reaches this (it refuses the
            // override at construction), and the reason names the animation
            // element the inventory found.
            if let Some(reason) = self.override_skips.get(&c.node_id()) {
                self.degradations.push(Degradation {
                    path,
                    action: DegradationAction::Skipped,
                    reason: reason.clone(),
                });
                child = c.next_element_sibling();
                continue;
            }
            // Non-rendering elements contribute no geometry and no hole:
            // `<style>`'s CSS enters the one cascade (csscascade collects
            // it), and `<title>`/`<desc>`/`<metadata>` are descriptive text
            // Chromium never paints. An animation element paints nothing
            // *itself* either — but it is never silently inert: the
            // animation inventory owns it, admitting the one sampled
            // `<animate>` and turning every other one into a construction
            // refusal (strict) or a declared skip of its target
            // (best-effort, the override map above).
            if is_non_rendering_element(&tag) || is_animation_element(&tag) {
                child = c.next_element_sibling();
                continue;
            }
            // `<defs>` is reference-only since the use/defs rung: its
            // contents never paint in place (SVG2's UA sheet makes it
            // `display: none !important`) and the effect it exists for —
            // changing what referencing elements paint — is consumed by
            // the use expansion, which indexed it before this walk. Its
            // own computed display is deliberately not consulted: the
            // pinned cascade's UA sheet carries no defs rule.
            if tag == "defs" {
                child = c.next_element_sibling();
                continue;
            }
            // `<clipPath>` is a never-rendered resource. Its referenced
            // geometric effect is resolved lazily through the document id
            // table; in-place traversal would both paint it wrongly and emit
            // its children as ordinary visuals.
            if tag == "clipPath" {
                child = c.next_element_sibling();
                continue;
            }
            // `<mask>` is likewise a never-rendered resource. Its children
            // paint only in the source phase of an actual target reference.
            if tag == "mask" {
                child = c.next_element_sibling();
                continue;
            }
            // `<filter>` is a never-rendered graph resource. Its primitive
            // children execute only when a visible target references it.
            if tag == "filter" {
                child = c.next_element_sibling();
                continue;
            }
            // A gradient element is reference-only wherever it appears —
            // in `<defs>` or in the open (measured: it paints nothing in
            // place either way). Its effect — what a referencing `url(#…)`
            // paints — is consumed through the paint-server table, which
            // indexed the whole document before this walk, so the walk
            // skips the subtree (its `<stop>` children are the table's
            // material, never paintable content).
            if tag == "linearGradient" || tag == "radialGradient" {
                child = c.next_element_sibling();
                continue;
            }
            // `<pattern>` is likewise a never-rendered paint resource. Its
            // selected content subtree is compiled only for an actual paint
            // client, in that client's coordinate system.
            if tag == "pattern" {
                child = c.next_element_sibling();
                continue;
            }
            // `<marker>` paints only through an applicable client's resolved
            // marker reference. Its subtree is compiled transactionally for
            // each selected vertex, never in authored resource position.
            if tag == "marker" {
                child = c.next_element_sibling();
                continue;
            }
            // `<a>` renders as a container exactly like `<g>` (SVG2 §16.2:
            // its `href` is interaction, not paint), so the two share the
            // one container compiler and its patrols. `<use>` is a
            // container whose children are its expanded shadow content.
            let result =
                self.compile_child(c, transform, bases, &path, depth, &tag, replay_opacity);
            match result {
                Ok(child_facts) => facts.absorb(child_facts),
                Err(error) => match self.mode {
                    CompileMode::Strict => return Err(error),
                    CompileMode::BestEffort => self.degradations.push(Degradation {
                        path,
                        action: DegradationAction::Skipped,
                        reason: error.to_string(),
                    }),
                },
            }
            child = c.next_element_sibling();
        }
        Ok(facts)
    }

    /// Append explicit blend boundaries before descending. Default containers
    /// add no command or subtree rescan. Non-normal blending combines own
    /// opacity in its final restore. Normal isolation instead preserves the
    /// established opacity fold/layer route and elides redundant unit scopes.
    #[allow(clippy::too_many_arguments)]
    fn compile_child(
        &mut self,
        el: HtmlElement<'a>,
        transform: AffineTransform,
        bases: PercentBases,
        path: &str,
        depth: usize,
        tag: &str,
        replay_opacity: f32,
    ) -> Result<SpanFacts, CompileError> {
        let composite = computed_blend_scope(el)?;
        if composite.is_some()
            && (!self.active_masks.is_empty()
                || !self.active_patterns.is_empty()
                || !self.active_markers.is_empty())
        {
            return Err(CompileError::UnsupportedStyle(
                "mix-blend-mode/isolation in a mask, pattern, or marker source needs its own source composition profile".to_string()
            ));
        }
        if composite.is_some() && patrol_computed_style(el, false)?.opacity == 0.0 {
            return Ok(SpanFacts {
                has_opacity: true,
                ..SpanFacts::default()
            });
        }
        let checkpoint = (
            self.items.len(),
            self.next_id,
            self.top_level_shapes.len(),
            self.degradations.len(),
        );
        // Own partial opacity already provides isolation through the existing
        // measured fold/layer route. Normal isolation must not replace that
        // route with a blend restore (different alpha rounding).
        let emitted_composite = composite
            .filter(|scope| scope.mode() != ScopeBlendMode::Normal || scope.opacity().is_none());
        if let Some(composite) = emitted_composite {
            self.items
                .push(blend_scope_item(&mut self.next_id, composite));
        }
        let content_start = self.items.len();
        let blend_id = self.next_id;
        let defer = emitted_composite.is_some();
        let result = if tag == "g" || tag == "a" {
            self.compile_container(
                el,
                transform,
                bases,
                path,
                depth,
                tag,
                replay_opacity,
                defer,
            )
        } else if tag == "svg" {
            self.compile_nested_viewport(el, transform, bases, path, depth, replay_opacity, defer)
        } else if tag == "use" {
            self.compile_use(el, transform, bases, path, depth, replay_opacity, defer)
        } else {
            self.compile_leaf(
                el,
                transform,
                bases,
                path,
                depth,
                depth == 0,
                replay_opacity,
                defer,
            )
        };
        let result = result.and_then(|mut facts| {
            // Authored participation remains a patrol fact even when normal
            // isolation needs no materialized boundary. Otherwise an enclosing
            // image effect could bypass its conservative composition profile.
            // This does not set has_scope or block the one-pass opacity fold.
            facts.has_blend |= composite.is_some() && self.items.len() != content_start;
            if facts.has_blend && facts.has_image_effect {
                return Err(CompileError::UnsupportedStyle(
                    "mix-blend-mode/isolation with a filter or mask needs its own image-effect composition profile".to_string()
                ));
            }
            if (composite.is_some() || facts.has_blend) && let Some(reason) = facts.blend_precision_boundary {
                return Err(blend_precision_refusal(reason));
            }
            if (composite.is_some() || facts.has_blend) && let Some(reason) = blend_linear_source_boundary(facts) {
                return Err(blend_linear_source_refusal(reason));
            }
            if let Some(composite) = composite {
                if facts.has_image_effect {
                    return Err(CompileError::UnsupportedStyle(
                        "mix-blend-mode/isolation with a filter or mask needs its own image-effect composition profile".to_string()
                    ));
                }
                if emitted_composite.is_none() {
                    // The established opacity route already consumed it.
                } else if self.items.len() == content_start {
                    self.items.truncate(checkpoint.0);
                    self.reset_next_id(checkpoint.1);
                } else {
                    self.items.push(FrameItem::ScopeEnd);
                    if composite.mode() == ScopeBlendMode::Normal && !facts.escaping_blend {
                        self.elide_blend(blend_id);
                        return Ok(facts);
                    }
                    if facts.needs_source_domain && facts.has_linear_source {
                        let bounds = facts.source_domain_bounds.ok_or_else(|| {
                            blend_linear_source_refusal("without a complete rectangular source domain")
                        })?;
                        let domain = rframe::BlendSourceDomain::new(bounds, AffineTransform::identity())
                            .map_err(|_| blend_linear_source_refusal("with an unrepresentable rectangular source domain"))?;
                        let FrameItem::ScopeBegin(scope) = &mut self.items[checkpoint.0] else {
                            unreachable!("the blend boundary precedes its content")
                        };
                        scope.effect = ScopeEffect::Blend(composite.with_source_domain(domain));
                    }
                    facts.draws = 0;
                    facts.opacity_passes = 0;
                    facts.has_scope = true;
                    facts.has_blend = true;
                    facts.has_opacity |= composite.opacity().is_some();
                    facts.escaping_blend = composite.mode() != ScopeBlendMode::Normal;
                    // The parent composites a completed image. Do not confuse
                    // it with a ramp rasterized directly into the parent.
                    facts.has_linear_source = false;
                    facts.has_opacity_source_paint = false;
                    facts.linear_source_boundary = None;
                    facts.needs_source_domain = false;
                }
            }
            Ok(facts)
        });
        if result.is_err() {
            // A named skipped element cannot leave a partially built group or
            // any of its earlier source draws in the accepted sibling stream.
            self.items.truncate(checkpoint.0);
            self.reset_next_id(checkpoint.1);
            self.top_level_shapes.truncate(checkpoint.2);
            self.degradations.truncate(checkpoint.3);
        }
        result
    }

    /// A container element: patrolled like any admitted element, then
    /// descended with its own transform composed onto the inherited one.
    ///
    /// A failure *on the container itself* — an unconsumed attribute, a
    /// scope-bearing cascaded property, a malformed transform — fails the
    /// whole subtree, because nothing inside it can be placed or composited
    /// correctly without it. A failure on one *descendant* is that
    /// descendant's own hole: its siblings still paint, each skip named at
    /// its nested path. That keeps best-effort's "render what is admitted"
    /// promise inside groups instead of dropping a whole illustration for
    /// one unsupported child.
    fn compile_container(
        &mut self,
        el: HtmlElement<'a>,
        transform: AffineTransform,
        bases: PercentBases,
        path: &str,
        depth: usize,
        element: &str,
        replay_opacity: f32,
        defer_own_opacity: bool,
    ) -> Result<SpanFacts, CompileError> {
        if depth >= MAX_CONTAINER_DEPTH {
            return Err(CompileError::ContainerTooDeep(MAX_CONTAINER_DEPTH));
        }
        patrol_rendering_attributes(el, element, &[])?;
        patrol_style_attribute(el, element)?;
        let mut patrol = patrol_computed_style(el, false)?;
        if defer_own_opacity {
            patrol.opacity = 1.0;
        }
        match patrol.disposition {
            // `display: none` generates no box: the subtree is pruned —
            // Chromium's correct nothing, not a hole to declare. A *hidden*
            // container still descends: `visibility` inherits and a
            // descendant whose computed value is `visible` un-hides itself,
            // while the container itself never painted anything to omit.
            // Its opacity still composites what *does* paint below it.
            RenderDisposition::PrunedSubtree => return Ok(SpanFacts::default()),
            RenderDisposition::Renders | RenderDisposition::HiddenPaint => {}
        }
        let own_transformed = element_has_computed_transform(el)?;
        let transform = compose_element_transform(el, transform, element, bases)?;
        let target_box = self
            .effect_boxes
            .get(&el.node_id())
            .copied()
            .unwrap_or(None);
        let clip = self.resolve_clip(el, transform, target_box, bases)?;
        let filter = match self.resolve_filter(el, transform, target_box, bases)? {
            filter_resource::Resolution::None => None,
            filter_resource::Resolution::Hide => return Ok(SpanFacts::filter_hidden()),
            filter_resource::Resolution::Apply(filter) => Some(filter),
        };
        let mask = self.resolve_mask(el, transform, target_box, bases)?;
        let checkpoint = self.items.len();
        let previous_context_paint_transform = self.context_paint_transform;
        self.context_paint_transform =
            compose_element_transform(el, previous_context_paint_transform, element, bases)?;
        let facts = if filter.is_some() || mask.is_some() {
            let facts =
                self.compile_children(el, transform, bases, path, depth + 1, replay_opacity);
            facts.and_then(|mut facts| {
                if let Some(filter) = filter {
                    facts = self.wrap_span_with_filter(checkpoint, facts, filter)?;
                }
                facts = self.wrap_span_with_mask(checkpoint, facts, mask, path, depth)?;
                self.wrap_masked_span_with_opacity(checkpoint, facts, patrol.opacity)
            })
        } else {
            self.compile_span_with_opacity(
                el,
                transform,
                bases,
                path,
                depth,
                patrol.opacity,
                replay_opacity,
                None,
            )
        };
        self.context_paint_transform = previous_context_paint_transform;
        // Chromium's same-element effect order is byte-discriminating here:
        // filter is inside mask, mask is inside opacity, and all three are
        // inside the geometric clip.
        let facts = self.wrap_span_with_svg_clip(checkpoint, facts?, clip, defer_own_opacity);
        Ok(SpanFacts {
            transformed: facts.transformed || own_transformed,
            ..facts
        })
    }

    /// Compile a direct non-root `<svg>` as a bounded child viewport.
    ///
    /// The viewport remains entirely producer-side: descendants receive the
    /// mapped local-to-frame transform and nearest percentage bases, while
    /// `rframe` receives only ordinary nodes and (for clipping overflow) one
    /// antialiased rectangular clip. Chromium's measured filter split is
    /// load-bearing: descendant effects are inside the viewport clip, while
    /// the nested `<svg>` element's own filter is outside it. The established
    /// same-element filter/mask/opacity/clip order then stays outside that
    /// source clip.
    fn compile_nested_viewport(
        &mut self,
        el: HtmlElement<'a>,
        parent_transform: AffineTransform,
        parent_bases: PercentBases,
        path: &str,
        depth: usize,
        replay_opacity: f32,
        defer_own_opacity: bool,
    ) -> Result<SpanFacts, CompileError> {
        if depth >= MAX_CONTAINER_DEPTH {
            return Err(CompileError::ContainerTooDeep(MAX_CONTAINER_DEPTH));
        }
        patrol_rendering_attributes_except(el, "svg", &[], &["overflow"])?;
        patrol_style_attribute(el, "svg")?;
        // Inner width/height CSS declarations compute in this Stylo build but
        // current Blink intentionally excludes them from the viewport's used
        // geometry. Keep that source-provenance split named until the shared
        // sizing row owns it; direct attributes are resolved below.
        let mut patrol = patrol_computed_style(el, true)?;
        if defer_own_opacity {
            patrol.opacity = 1.0;
        }
        if patrol.disposition == RenderDisposition::PrunedSubtree {
            return Ok(SpanFacts::default());
        }

        let viewport = nested_viewport_geometry(el, self.values, parent_bases)?;
        if !viewport.renders {
            return Ok(SpanFacts::default());
        }
        let own_transformed = element_has_computed_transform(el)?;
        let element_to_frame =
            compose_element_transform(el, parent_transform, "svg", parent_bases)?;
        let placement = AffineTransform::from_acebdf(1.0, 0.0, viewport.x, 0.0, 1.0, viewport.y);
        let viewport_to_frame = element_to_frame.compose(&placement);
        let content_to_frame = viewport_to_frame.compose(&viewport.content_mapping);

        let target_box = self
            .effect_boxes
            .get(&el.node_id())
            .copied()
            .unwrap_or(None);
        let authored_clip =
            self.resolve_clip(el, content_to_frame, target_box, viewport.child_bases)?;
        let filter =
            match self.resolve_filter(el, content_to_frame, target_box, viewport.child_bases)? {
                filter_resource::Resolution::None => None,
                filter_resource::Resolution::Hide => return Ok(SpanFacts::filter_hidden()),
                filter_resource::Resolution::Apply(filter) => Some(filter),
            };
        let mask = self.resolve_mask(el, content_to_frame, target_box, viewport.child_bases)?;
        let viewport_clip = nested_viewport_overflow_clips(el)?
            .then(|| nested_viewport_clip(viewport_to_frame, viewport.width, viewport.height))
            .transpose()?;

        let checkpoint = self.items.len();
        let previous_context_paint_transform = self.context_paint_transform;
        let context_element_to_frame =
            compose_element_transform(el, previous_context_paint_transform, "svg", parent_bases)?;
        self.context_paint_transform = context_element_to_frame
            .compose(&placement)
            .compose(&viewport.content_mapping);

        let facts = if filter.is_some() || mask.is_some() {
            let facts = self.compile_children(
                el,
                content_to_frame,
                viewport.child_bases,
                path,
                depth + 1,
                replay_opacity,
            );
            facts.and_then(|mut facts| {
                facts = self.wrap_span_with_clip(checkpoint, facts, viewport_clip);
                if let Some(filter) = filter {
                    facts = self.wrap_span_with_filter(checkpoint, facts, filter)?;
                }
                facts = self.wrap_span_with_mask(checkpoint, facts, mask, path, depth)?;
                self.wrap_masked_span_with_opacity(checkpoint, facts, patrol.opacity)
            })
        } else {
            self.compile_span_with_opacity(
                el,
                content_to_frame,
                viewport.child_bases,
                path,
                depth,
                patrol.opacity,
                replay_opacity,
                viewport_clip,
            )
        };
        self.context_paint_transform = previous_context_paint_transform;

        let mut facts =
            self.wrap_span_with_svg_clip(checkpoint, facts?, authored_clip, defer_own_opacity);
        if facts.has_geometry && facts.draws == 0 {
            facts.linear_source_boundary = facts
                .linear_source_boundary
                .or(Some("with a non-painted nested viewport contributor"));
        }
        let viewport_mapping_is_identity = viewport.x == 0.0
            && viewport.y == 0.0
            && viewport.content_mapping == AffineTransform::identity();
        Ok(SpanFacts {
            transformed: facts.transformed || own_transformed || !viewport_mapping_is_identity,
            ..facts
        })
    }

    /// Compile a container's subtree and apply its element opacity by the
    /// measured one-pass rule: rewind the span and replay it with the factor
    /// threaded to its sole opacity pass. A solid paint folds the factor into its
    /// alpha product; a gradient retains the factor separately after its
    /// intrinsic alpha. This replay is eligible only when the span is exactly
    /// one pass, without prior opacity, un-scoped, and un-transformed
    /// below this element;
    /// otherwise the span gets a real scope (an isolated layer). Chromium's
    /// routes differ by code values, so each branch is oracle-pinned meaning.
    fn compile_span_with_opacity(
        &mut self,
        el: HtmlElement<'a>,
        transform: AffineTransform,
        bases: PercentBases,
        path: &str,
        depth: usize,
        own_opacity: f32,
        replay_opacity: f32,
        source_clip: Option<ClipPath>,
    ) -> Result<SpanFacts, CompileError> {
        let checkpoint = (self.items.len(), self.next_id, self.degradations.len());
        let mut facts =
            self.compile_children(el, transform, bases, path, depth + 1, replay_opacity)?;
        facts = self.wrap_span_with_clip(checkpoint.0, facts, source_clip);
        let has_subject =
            facts.has_geometry || facts.opacity_passes > 0 || facts.has_scope || facts.has_opacity;
        if own_opacity < 1.0 && has_subject {
            if own_opacity == 0.0 {
                // Zero still creates an opacity stage around non-pruned
                // geometry in Chromium, and therefore blocks an enclosing
                // fold, but its completed visual contribution is nothing.
                self.items.truncate(checkpoint.0);
                self.reset_next_id(checkpoint.1);
                self.degradations.truncate(checkpoint.2);
                facts = SpanFacts {
                    has_opacity: true,
                    has_geometry: facts.has_geometry,
                    transformed: facts.transformed,
                    ..SpanFacts::default()
                };
            } else if facts.opacity_passes == 1
                && !facts.has_scope
                && !facts.has_opacity
                && !facts.transformed
            {
                // Replay the span with the accumulated factor so the sole
                // draw can choose its solid-fold or post-paint-alpha route.
                self.items.truncate(checkpoint.0);
                self.reset_next_id(checkpoint.1);
                self.degradations.truncate(checkpoint.2);
                facts = self.compile_children(
                    el,
                    transform,
                    bases,
                    path,
                    depth + 1,
                    replay_opacity * own_opacity,
                )?;
                facts.has_opacity = true;
            } else {
                let materialized = facts.draws > 0 || facts.has_scope;
                if materialized {
                    let scope =
                        self.opacity_scope(checkpoint.0, own_opacity, transform, &mut facts)?;
                    self.items.insert(checkpoint.0, scope);
                    self.items.push(FrameItem::ScopeEnd);
                }
                facts = SpanFacts {
                    draws: 0,
                    opacity_passes: 0,
                    has_scope: materialized,
                    has_opacity: true,
                    escaping_blend: false,
                    ..facts
                };
            }
        }
        Ok(facts)
    }

    /// A `<use>` element: SVG2 renders it "as if the host element was a
    /// container and the shadow content was its descendents", and the
    /// expansion (csscascade) has already made that literal — the children
    /// are the cloned instance, styled by the one cascade with inheritance
    /// from this element. What remains here is the container walk plus the
    /// use-specific mapping and patrols, each Chromium-measured:
    ///
    /// - `x`/`y` append a translate *inside* the element's own transform
    ///   (SVG2 §5.6.2 — "appended to the right-side of the transformation
    ///   list"); `width`/`height` are inert for every admitted target
    ///   (they only size `<svg>`/`<symbol>` targets, whose instance-viewport
    ///   contract remains a separate named refusal).
    /// - An unresolved or cyclic reference expanded to nothing, and this
    ///   walk paints the same nothing Chromium paints — no declaration,
    ///   because nothing degrades.
    /// - The refusals by name: the expansion's own flags (external
    ///   reference, authored children, overflow) and the author-CSS
    ///   boundary — the measured shadow scope admits only selectors
    ///   satisfiable inside the cloned subtree, which the one flattened
    ///   tree cannot express, so a document with any author stylesheet
    ///   refuses every `<use>` until the shadow-matching rung.
    fn compile_use(
        &mut self,
        el: HtmlElement<'a>,
        transform: AffineTransform,
        bases: PercentBases,
        path: &str,
        depth: usize,
        replay_opacity: f32,
        defer_own_opacity: bool,
    ) -> Result<SpanFacts, CompileError> {
        if depth >= MAX_CONTAINER_DEPTH {
            return Err(CompileError::ContainerTooDeep(MAX_CONTAINER_DEPTH));
        }
        patrol_rendering_attributes(el, "use", &[])?;
        patrol_style_attribute(el, "use")?;
        if let DemoNodeData::Element(element) = &el.dom_node().data
            && let Some(refusal) = element.svg_use_refusal
        {
            use csscascade::svg_use::SvgUseRefusal;
            return Err(CompileError::UnsupportedUse(match refusal {
                SvgUseRefusal::ExternalReference => {
                    "its reference is not a same-document fragment, and external \
                     resources are not resolved"
                        .to_string()
                }
                SvgUseRefusal::AuthoredChildren => {
                    "it has authored element children, which Chromium replaces with \
                     the shadow content"
                        .to_string()
                }
                SvgUseRefusal::ExpansionOverflow => {
                    "its expansion overflows the reference-chain budget — an \
                     indirect cycle or pathological fan-out"
                        .to_string()
                }
            }));
        }
        if self.has_author_css {
            return Err(CompileError::UnsupportedUse(
                "the document carries author CSS, and shadow-scoped selector \
                 matching is not yet consumed (selectors must match inside the \
                 cloned subtree alone — measured)"
                    .to_string(),
            ));
        }
        if el
            .first_element_child()
            .is_some_and(|target| target.local_name_string() == "svg")
        {
            return Err(CompileError::UnsupportedUse(
                "its referenced <svg> root needs the instance-sized viewport contract".to_string(),
            ));
        }
        let mut patrol = patrol_computed_style(el, false)?;
        if defer_own_opacity {
            patrol.opacity = 1.0;
        }
        match patrol.disposition {
            RenderDisposition::PrunedSubtree => return Ok(SpanFacts::default()),
            RenderDisposition::Renders | RenderDisposition::HiddenPaint => {}
        }
        let own_transformed = element_has_computed_transform(el)?;
        let context_transform = compose_element_transform(el, transform, "use", bases)?;
        let previous_context_paint_transform = self.context_paint_transform;
        let context_paint_transform =
            compose_element_transform(el, previous_context_paint_transform, "use", bases)?;
        let x = geometry_attr_f32(el, "x", self.values, bases)?.unwrap_or(0.0);
        let y = geometry_attr_f32(el, "y", self.values, bases)?.unwrap_or(0.0);
        let transform =
            context_transform.compose(&AffineTransform::from_acebdf(1.0, 0.0, x, 0.0, 1.0, y));
        let reference_box = self
            .use_boxes
            .get(&el.node_id())
            .copied()
            // A genuinely empty use was indexed as `Some(empty)`. Absence
            // means an earlier measurement error prevented this nested use
            // from being indexed; treating that as empty would silently turn
            // its context gradient into no paint.
            .unwrap_or(None);
        let clip = self.resolve_clip(el, transform, reference_box, bases)?;
        let filter = match self.resolve_filter(el, transform, reference_box, bases)? {
            filter_resource::Resolution::None => None,
            filter_resource::Resolution::Hide => return Ok(SpanFacts::filter_hidden()),
            filter_resource::Resolution::Apply(filter) => Some(filter),
        };
        let mask = self.resolve_mask(el, transform, reference_box, bases)?;
        let checkpoint = self.items.len();
        self.paint_contexts.push(PaintContext {
            element: el,
            reference_box,
            to_frame: context_paint_transform,
        });
        self.context_paint_transform = context_paint_transform;
        let facts = if filter.is_some() || mask.is_some() {
            let facts =
                self.compile_children(el, transform, bases, path, depth + 1, replay_opacity);
            facts.and_then(|mut facts| {
                if let Some(filter) = filter {
                    facts = self.wrap_span_with_filter(checkpoint, facts, filter)?;
                }
                facts = self.wrap_span_with_mask(checkpoint, facts, mask, path, depth)?;
                self.wrap_masked_span_with_opacity(checkpoint, facts, patrol.opacity)
            })
        } else {
            self.compile_span_with_opacity(
                el,
                transform,
                bases,
                path,
                depth,
                patrol.opacity,
                replay_opacity,
                None,
            )
        };
        self.context_paint_transform = previous_context_paint_transform;
        self.paint_contexts.pop();
        let facts = self.wrap_span_with_svg_clip(checkpoint, facts?, clip, defer_own_opacity);
        // The `x`/`y` translate is part of the use's own transform (SVG2
        // §5.6.2), so like the transform property it stays *on* this
        // element — an enclosing one-pass route is broken only by a transform
        // strictly below it, and this one is not below.
        Ok(SpanFacts {
            transformed: facts.transformed || own_transformed || x != 0.0 || y != 0.0,
            ..facts
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn compile_marker_instances(
        &mut self,
        client: HtmlElement<'a>,
        client_to_frame: AffineTransform,
        client_context_to_frame: AffineTransform,
        client_box: Option<Rectangle>,
        bases: PercentBases,
        references: &marker_resource::References,
        positions: &[crate::svg_path::MarkerPosition],
        path: &str,
        depth: usize,
    ) -> Result<SpanFacts, CompileError> {
        let checkpoint = self.items.len();
        let next_id = self.next_id;
        let result = self.compile_marker_instances_inner(
            client,
            client_to_frame,
            client_context_to_frame,
            client_box,
            bases,
            references,
            positions,
            path,
            depth,
        );
        if result.is_err() {
            self.items.truncate(checkpoint);
            self.reset_next_id(next_id);
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn compile_marker_instances_inner(
        &mut self,
        client: HtmlElement<'a>,
        client_to_frame: AffineTransform,
        client_context_to_frame: AffineTransform,
        client_box: Option<Rectangle>,
        bases: PercentBases,
        references: &marker_resource::References,
        positions: &[crate::svg_path::MarkerPosition],
        path: &str,
        depth: usize,
    ) -> Result<SpanFacts, CompileError> {
        if positions.len() > marker_resource::MAX_POSITIONS_PER_CLIENT {
            return Err(CompileError::UnsupportedMarker(format!(
                "one marker client has {} authored positions; the admitted limit is {}",
                positions.len(),
                marker_resource::MAX_POSITIONS_PER_CLIENT
            )));
        }
        let mut facts = SpanFacts::default();
        let mut emitted_items = 0usize;
        for (index, position) in positions.iter().copied().enumerate() {
            let Some(fragment) = references.selected(position.kind) else {
                continue;
            };
            let marker = match self.markers.lookup(fragment) {
                marker_resource::Lookup::Invalid => continue,
                marker_resource::Lookup::Outside => {
                    return Err(CompileError::UnsupportedMarker(format!(
                        "url(#{fragment}) resolves outside the compiled SVG subtree"
                    )));
                }
                marker_resource::Lookup::Marker(marker) => marker,
            };
            if !self.active_markers.is_empty() {
                return Err(CompileError::UnsupportedMarker(format!(
                    "nested marker source reaches url(#{fragment}); bounded nested marker composition is a later rung"
                )));
            }
            let viewport = marker_resource::viewport(marker, bases, self.has_author_css)?;
            if !(viewport.width > 0.0 && viewport.height > 0.0)
                || viewport.view_box == marker_resource::ViewBox::Degenerate
            {
                continue;
            }
            let marker_scale = match viewport.units {
                marker_resource::Units::UserSpaceOnUse => 1.0,
                marker_resource::Units::StrokeWidth => {
                    let width = resolve_stroke_width(client, &client.local_name_string(), bases)?;
                    if resolve_vector_effect_space(client)? == StrokeSpace::Frame {
                        // Blink keeps the ordinary marker placement transform,
                        // including its anisotropy and orientation, but divides
                        // the `strokeWidth` marker scale by the RMS scale of the
                        // non-scaling-stroke transform. This is deliberately
                        // not the frame-space stroke painter's circular-pen
                        // rule; Chromium exposes the distinct marker formula
                        // even when the client stroke itself is transparent.
                        non_scaling_stroke_marker_width(width, client_to_frame)
                    } else {
                        width
                    }
                }
            };
            if marker_scale == 0.0 {
                continue;
            }
            let (content_mapping, source_bases) = match viewport.view_box {
                marker_resource::ViewBox::Mapped(view_box) => (
                    viewbox_to_viewport_transform(
                        (viewport.width, viewport.height),
                        view_box,
                        viewport.preserve_aspect_ratio,
                    ),
                    PercentBases {
                        width: view_box.2,
                        height: view_box.3,
                    },
                ),
                marker_resource::ViewBox::None => (
                    AffineTransform::identity(),
                    PercentBases {
                        width: viewport.width,
                        height: viewport.height,
                    },
                ),
                marker_resource::ViewBox::Degenerate => unreachable!("suppressed above"),
            };
            let mapped_reference = map_point(content_mapping, (viewport.ref_x, viewport.ref_y));
            let placement = marker_resource::placement(
                position.origin,
                marker_resource::instance_angle(viewport.orient, position),
                marker_scale,
                mapped_reference,
            );
            let marker_to_frame = client_to_frame.compose(&placement);
            let content_to_frame = marker_to_frame.compose(&content_mapping);
            if !content_to_frame
                .matrix
                .iter()
                .flatten()
                .all(|value| value.is_finite())
            {
                return Err(CompileError::UnsupportedMarker(format!(
                    "marker instance {} for url(#{fragment}) has a non-finite placement transform",
                    index + 1
                )));
            }
            let mut source_items = self.compile_marker_source(
                client,
                client_context_to_frame,
                client_box,
                marker,
                fragment,
                content_to_frame,
                source_bases,
                path,
                depth,
            )?;
            if source_items.is_empty() {
                continue;
            }
            let clip_geometry = ClipGeometry::new(
                marker_to_frame,
                Geometry::Rect(Rectangle::from_xywh(
                    0.0,
                    0.0,
                    viewport.width,
                    viewport.height,
                )),
            )
            .map_err(|error| {
                CompileError::UnsupportedMarker(format!(
                    "marker viewport clip cannot enter the resolved frame: {error}"
                ))
            })?;
            let clip_layer = ClipLayer::new(Arc::<[ClipGeometry]>::from([clip_geometry]))
                .map_err(|error| CompileError::UnsupportedMarker(error.to_string()))?;
            let clip = ClipPath::new_with_edge_mode(
                Arc::<[ClipLayer]>::from([clip_layer]),
                rframe::ClipEdgeMode::Hard,
            )
            .map_err(|error| CompileError::UnsupportedMarker(error.to_string()))?;
            source_items.insert(0, clip_scope_item(&mut self.next_id, clip));
            source_items.push(FrameItem::ScopeEnd);
            emitted_items += source_items.len();
            if emitted_items > marker_resource::MAX_ITEMS_PER_CLIENT {
                return Err(CompileError::UnsupportedMarker(format!(
                    "one marker client emits more than {} resolved items",
                    marker_resource::MAX_ITEMS_PER_CLIENT
                )));
            }
            self.items.extend(source_items);
            facts.has_scope = true;
            facts.transformed = true;
        }
        Ok(facts)
    }

    #[allow(clippy::too_many_arguments)]
    fn compile_marker_source(
        &mut self,
        client: HtmlElement<'a>,
        client_context_to_frame: AffineTransform,
        client_box: Option<Rectangle>,
        marker: HtmlElement<'a>,
        fragment: &str,
        content_to_frame: AffineTransform,
        source_bases: PercentBases,
        target_path: &str,
        depth: usize,
    ) -> Result<Vec<FrameItem>, CompileError> {
        marker_resource::patrol_source_tree(marker)?;
        let GeometryMeasurements {
            use_boxes,
            effect_boxes,
        } = measure_geometry(
            marker,
            self.values,
            source_bases,
            self.fonts,
            self.override_skips,
        )
        .map_err(|error| {
            CompileError::UnsupportedMarker(format!(
                "marker #{fragment} source geometry cannot be measured: {error}"
            ))
        })?;
        let mut degradations = Vec::new();
        let mut active_markers = self.active_markers.clone();
        active_markers.push(marker.node_id());
        let mut walk = ChildWalk {
            values: self.values,
            mode: CompileMode::Strict,
            degradations: &mut degradations,
            override_skips: self.override_skips,
            has_author_css: self.has_author_css,
            servers: self.servers,
            clips: self.clips,
            masks: self.masks,
            filters: self.filters,
            markers: self.markers,
            patterns: self.patterns,
            use_boxes,
            effect_boxes,
            paint_contexts: vec![PaintContext {
                element: client,
                reference_box: client_box,
                to_frame: client_context_to_frame,
            }],
            context_paint_transform: content_to_frame,
            fonts: self.fonts,
            items: Vec::new(),
            elided_blends: Vec::new(),
            top_level_shapes: Vec::new(),
            active_masks: self.active_masks.clone(),
            active_patterns: self.active_patterns.clone(),
            active_markers,
            next_id: self.next_id,
        };
        walk.compile_children(
            marker,
            content_to_frame,
            source_bases,
            &format!("{target_path}/marker-source(#{fragment})"),
            depth + 1,
            1.0,
        )
        .map_err(|error| {
            CompileError::UnsupportedMarker(format!(
                "marker #{fragment} source cannot compile completely: {error}"
            ))
        })?;
        walk.compact_elided_blends();
        let items = std::mem::take(&mut walk.items);
        let next_id = walk.next_id;
        drop(walk);
        if let Some(degradation) = degradations.first() {
            return Err(CompileError::UnsupportedMarker(format!(
                "marker #{fragment} source cannot compile completely: {}",
                degradation.reason()
            )));
        }
        marker_resource::patrol_source_items(&items)?;
        FrameItems::try_new(items.clone()).map_err(|error| {
            CompileError::UnsupportedMarker(format!(
                "marker #{fragment} source item stream is invalid: {error}"
            ))
        })?;
        self.reset_next_id(next_id);
        Ok(items)
    }

    fn compile_leaf(
        &mut self,
        el: HtmlElement<'a>,
        transform: AffineTransform,
        bases: PercentBases,
        path: &str,
        depth: usize,
        top_level: bool,
        replay_opacity: f32,
        defer_own_opacity: bool,
    ) -> Result<SpanFacts, CompileError> {
        // An admitted shape may resolve to no visual fact at all — a `<path>`
        // whose `d` draws nothing. That is not a hole: the element is
        // admitted, it is simply not a node.
        let checkpoint = self.items.len();
        let next_id_checkpoint = self.next_id;
        let mut facts = SpanFacts::default();
        let tag = el.local_name_string();
        let marker_references = if matches!(tag.as_str(), "line" | "path" | "polyline" | "polygon")
        {
            marker_resource::inherited_references(el)?
        } else {
            marker_resource::References::default()
        };
        let marker_syntax_present = !marker_references.is_empty();
        let target_to_frame = compose_element_transform(el, transform, &tag, bases)?;
        let client_context_to_frame =
            compose_element_transform(el, self.context_paint_transform, &tag, bases)?;
        let target_box = self
            .effect_boxes
            .get(&el.node_id())
            .copied()
            .unwrap_or(None);
        let filter = match self.resolve_filter(el, target_to_frame, target_box, bases)? {
            filter_resource::Resolution::None => None,
            filter_resource::Resolution::Hide => {
                if top_level {
                    self.top_level_shapes.push(el.node_id());
                }
                return Ok(SpanFacts::filter_hidden());
            }
            filter_resource::Resolution::Apply(filter) => Some(filter),
        };
        let mask = self.resolve_mask(el, target_to_frame, target_box, bases)?;
        let marker_projection =
            prepare_marker_projection(el, &tag, self.values, bases, marker_syntax_present)?;
        let marker_selected = self
            .markers
            .has_selected_resource(&marker_references, &marker_projection.positions)?;
        let marker_client_clip = if marker_selected {
            self.resolve_clip(el, target_to_frame, target_box, bases)?
        } else {
            None
        };
        let deferred_opacity =
            if !defer_own_opacity && (mask.is_some() || filter.is_some() || marker_selected) {
                patrol_computed_style(el, tag == "rect")?.opacity
            } else {
                1.0
            };
        let compilation = compile_shape(
            el,
            transform,
            self.context_paint_transform,
            &mut self.next_id,
            self.values,
            self.servers,
            self.patterns,
            &self.active_patterns,
            &self.paint_contexts,
            bases,
            defer_own_opacity || mask.is_some() || filter.is_some() || marker_selected,
            replay_opacity,
            self.fonts,
            marker_projection,
        )?;
        let clip = if marker_selected {
            marker_client_clip
        } else if let Some(outcome) = compilation
            .outcome
            .as_ref()
            .filter(|outcome| !outcome.nodes.is_empty())
        {
            let first = &outcome.nodes[0];
            debug_assert!(
                outcome
                    .nodes
                    .iter()
                    .all(|node| node.transform == first.transform),
                "one leaf's resolved nodes share one local-to-frame mapping"
            );
            let target_box = if outcome.nodes.len() == 1 {
                first.geometry.local_box()
            } else {
                let boxes: Vec<_> = outcome
                    .nodes
                    .iter()
                    .map(|node| node.geometry.local_box())
                    .collect();
                math2::union(&boxes)
            };
            self.resolve_clip(el, first.transform, Some(target_box), bases)?
        } else {
            None
        };
        let ShapeCompilation {
            outcome,
            marker_positions,
        } = compilation;
        if let Some(outcome) = outcome.as_ref() {
            facts.has_opacity_source_paint = outcome.nodes.iter().any(opacity_source_paint);
            facts.opacity_source_incomplete = outcome.unresolved_fill_source_extent
                || outcome.omitted_stroke_extent
                || (outcome.has_geometry && outcome.draws == 0 && outcome.opacity_passes > 0);
            facts.draws = outcome.draws;
            facts.opacity_passes = outcome.opacity_passes;
            facts.has_opacity = outcome.has_opacity;
            facts.has_geometry = outcome.has_geometry;
            facts.transformed = outcome.transformed;
            facts.blend_precision_boundary =
                outcome.nodes.iter().find_map(blend_node_precision_boundary);
            facts.has_linear_source = outcome.nodes.iter().any(|node| {
                node.paints
                    .iter()
                    .chain(node.stroke.iter().flat_map(|stroke| stroke.paints().iter()))
                    .any(|paint| matches!(paint, cg::Paint::LinearGradient(_)))
            });
            // A selected paint can record a drawable enclosure without visible
            // pixels. Structural passes alone are insufficient: a disabled
            // gradient also remains an opacity pass but has different source
            // membership. Preserve that private resolution boundary below.
            // Keep the geometry node and its
            // opacity facts unchanged; only the complete source domain gains
            // this contribution. Zero element opacity and unresolved stroke
            // extents still need their independently guarded source profile.
            let paintless_rectangle = outcome.nodes.len() == 1
                && matches!(outcome.nodes[0].geometry, Geometry::Rect(_))
                && outcome.nodes[0].transform == AffineTransform::identity()
                && outcome.nodes[0].paints.is_empty()
                && outcome.nodes[0].stroke.is_none();
            let source_selected = outcome.has_geometry && outcome.opacity_passes > 0;
            let retained_omission = outcome.omitted_local_stroke_width.is_some()
                && !outcome.has_opacity
                && outcome.nodes.len() == 1
                && blend_rect_source_domain(&outcome.nodes[0], outcome.omitted_local_stroke_width)
                    .is_some();
            let retained_paintless = paintless_rectangle
                && !outcome.has_opacity
                && (!outcome.omitted_stroke_extent || retained_omission)
                && (!source_selected
                    || blend_rect_source_domain(
                        &outcome.nodes[0],
                        outcome.omitted_local_stroke_width,
                    )
                    .is_some());
            facts.needs_source_domain =
                retained_omission || (retained_paintless && source_selected);
            for node in &outcome.nodes {
                if outcome.draws > 0 || (retained_paintless && source_selected) {
                    match blend_rect_source_domain(node, outcome.omitted_local_stroke_width) {
                        Some(bounds) => {
                            facts.source_domain_bounds = Some(match facts.source_domain_bounds {
                                Some(prior) => math2::union(&[prior, bounds]),
                                None => bounds,
                            })
                        }
                        None => facts.source_domain_incomplete = true,
                    }
                } else if !paintless_rectangle {
                    // The declared-domain consumer independently validates
                    // every retained node, even one with disabled geometry.
                    facts.source_domain_incomplete = true;
                }
            }
            facts.linear_source_boundary = if outcome.unresolved_fill_source_extent {
                Some("with an unresolved disabled paint-server source extent")
            } else if outcome.omitted_stroke_extent && !retained_omission {
                Some("with a non-painted stroke extent")
            } else if outcome.has_geometry && outcome.draws == 0 && !retained_paintless {
                Some("with a non-painted source contributor")
            } else {
                outcome.nodes.iter().find_map(|node| {
                    if node.transform != AffineTransform::identity() {
                        Some("with a mapped source contributor")
                    } else if node
                        .stroke
                        .as_ref()
                        .is_some_and(|stroke| stroke.paints().pattern().is_some())
                    {
                        Some("with a patterned source stroke")
                    } else {
                        None
                    }
                })
            };
        }
        let marker_facts = match self.compile_marker_instances(
            el,
            target_to_frame,
            client_context_to_frame,
            target_box,
            bases,
            &marker_references,
            &marker_positions,
            path,
            depth,
        ) {
            Ok(facts) => facts,
            Err(error) => {
                // Marker source compilation is one client transaction. In
                // best effort the parent will declare and skip this element;
                // no already-emitted fill or stroke may survive that skip.
                self.items.truncate(checkpoint);
                self.reset_next_id(next_id_checkpoint);
                return Err(error);
            }
        };
        // Marker instances compile transactionally into the same item stream,
        // then become one movable operation span. This is still resolved
        // material: no marker reference or source program crosses the frame.
        let mut marker_items = self.items.split_off(checkpoint);
        let has_fill = outcome.as_ref().is_some_and(|outcome| {
            outcome.has_geometry
                && tag != "line"
                && outcome.nodes.iter().any(|node| !node.paints.is_empty())
        });
        let has_stroke = outcome.as_ref().is_some_and(|outcome| {
            outcome.has_geometry && outcome.nodes.iter().any(|node| node.stroke.is_some())
        });
        let has_markers = item_span_has_paint(&marker_items);
        let live_operations =
            usize::from(has_fill) + usize::from(has_stroke) + usize::from(has_markers);
        let paint_order = if live_operations > 1 {
            match resolve_paint_order(el) {
                Ok(order) => order,
                Err(error) => {
                    self.items.truncate(checkpoint);
                    self.reset_next_id(next_id_checkpoint);
                    return Err(error);
                }
            }
        } else {
            SvgPaintOrder::NORMAL
        };

        if paint_order == SvgPaintOrder::NORMAL {
            if let Some(outcome) = outcome {
                match outcome.scope_opacity {
                    Some(opacity) => {
                        // The shape's fill and stroke composite together
                        // through one isolated layer. The default-order route
                        // deliberately retains the established one-node fact.
                        let source_start = self.items.len();
                        debug_assert!(!outcome.nodes.is_empty());
                        self.items
                            .extend(outcome.nodes.into_iter().map(FrameItem::Node));
                        let own_has_opacity = facts.has_opacity;
                        facts.has_opacity = false;
                        let scope =
                            self.opacity_scope(source_start, opacity, target_to_frame, &mut facts)?;
                        facts.has_opacity = own_has_opacity;
                        self.items.insert(source_start, scope);
                        self.items.push(FrameItem::ScopeEnd);
                        facts.draws = 0;
                        facts.opacity_passes = 0;
                        facts.has_scope = true;
                    }
                    None => self
                        .items
                        .extend(outcome.nodes.into_iter().map(FrameItem::Node)),
                }
            }
            self.items.append(&mut marker_items);
        } else if let Some(outcome) = outcome {
            let scope_opacity = outcome.scope_opacity;
            let source_start = self.items.len();
            let (mut fill_items, mut stroke_items, mut paintless_items) =
                split_shape_paint_channels(outcome.nodes, &mut self.next_id);
            // Paintless geometry remains in the frame for the same downstream
            // box/context consumers as before, but it has no painter-order
            // relation of its own.
            self.items.append(&mut paintless_items);
            for operation in paint_order.0 {
                match operation {
                    SvgPaintOperation::Fill => self.items.append(&mut fill_items),
                    SvgPaintOperation::Stroke => self.items.append(&mut stroke_items),
                    SvgPaintOperation::Markers => self.items.append(&mut marker_items),
                }
            }
            if let Some(opacity) = scope_opacity {
                let own_has_opacity = facts.has_opacity;
                facts.has_opacity = false;
                let scope =
                    self.opacity_scope(source_start, opacity, target_to_frame, &mut facts)?;
                facts.has_opacity = own_has_opacity;
                self.items.insert(source_start, scope);
                self.items.push(FrameItem::ScopeEnd);
                facts.draws = 0;
                facts.opacity_passes = 0;
                facts.has_scope = true;
            }
        } else {
            // No shape node can coexist with two live channels, so this is a
            // defensive marker-only path. It is order-invariant.
            self.items.append(&mut marker_items);
        }
        facts.absorb(marker_facts);
        if let Some(filter) = filter {
            facts = self.wrap_span_with_filter(checkpoint, facts, filter)?;
        }
        facts = self.wrap_span_with_mask(checkpoint, facts, mask, path, depth)?;
        facts = self.wrap_masked_span_with_opacity(checkpoint, facts, deferred_opacity)?;
        facts = self.wrap_span_with_clip(checkpoint, facts, clip);
        if top_level {
            self.top_level_shapes.push(el.node_id());
        }
        Ok(facts)
    }
}

/// Mint one scope-begin item with a fresh owner. A scope owns identity and
/// provenance exactly as a node does — damage and diagnostics name it.
fn scope_item(next_id: &mut u64, opacity: f32) -> FrameItem {
    let scope_id = *next_id + 1;
    *next_id += 1;
    FrameItem::ScopeBegin(Scope {
        owner: VisualRef::new(Identity::new(scope_id), Provenance::new(scope_id)),
        effect: ScopeEffect::Opacity(rframe::ScopeOpacityGroup::new(
            ScopeOpacity::new(opacity).expect("a computed opacity strictly inside (0, 1)"),
        )),
    })
}

fn opacity_source_refusal(reason: &str) -> CompileError {
    CompileError::UnsupportedStyle(format!("opacity source-extent {reason}"))
}

/// Multiple bare passes (or a bare server beside a completed child image)
/// expose the same missing source enclosure without any element opacity.
/// Their filter/mask source materialization remains a separate guarded profile.
fn patrol_image_source_extent(facts: SpanFacts) -> Result<(), CompileError> {
    if facts.has_opacity_source_paint && (facts.opacity_passes > 1 || facts.has_scope) {
        return Err(CompileError::UnsupportedStyle(
            "paint-server source-extent needs its multi-operation filter or mask profile"
                .to_string(),
        ));
    }
    Ok(())
}

fn opacity_source_paint(node: &FrameNode) -> bool {
    std::iter::once(&node.paints)
        .chain(node.stroke.iter().map(Stroke::paints))
        .any(|paints| {
            paints.pattern().is_some()
                || paints.iter().any(|paint| {
                    matches!(
                        paint,
                        cg::Paint::LinearGradient(_) | cg::Paint::RadialGradient(_)
                    )
                })
        })
}

/// Resolve the complete source of a bare paint-server opacity group in the
/// group's own coordinate space. Local drawable enclosure precedes the group's
/// map. This is not the geometry inventory, clipped ink, or a damage envelope.
/// Completed child images are not reclassified as bare ramp/pattern draws.
fn opacity_source_scope_item(
    next_id: &mut u64,
    opacity: f32,
    items: &[FrameItem],
    source_to_stream: AffineTransform,
    facts: SpanFacts,
    elided_blends: &[bool],
) -> Result<FrameItem, CompileError> {
    if !facts.has_opacity_source_paint {
        return Ok(scope_item(next_id, opacity));
    }
    if facts.has_scope || facts.has_opacity || facts.opacity_source_incomplete {
        return Err(opacity_source_refusal(
            "needs the non-nested, completely represented source profile",
        ));
    }
    // Rotation/reflection plus uniform scale preserves this source profile.
    // Shear has an opacity-only precision departure; unequal scales also have
    // an independent no-opacity departure. Do not silently extend the profile.
    let [[a, c, _], [b, d, _]] = source_to_stream.matrix.map(|row| row.map(f64::from));
    if a * c + b * d != 0.0 || a * a + b * b != c * c + d * d {
        return Err(opacity_source_refusal(
            "needs its shear or unequal-scale source mapping profile",
        ));
    }
    let mut bounds: Option<Rectangle> = None;
    let mut elided_depth = 0;
    for item in items {
        match item {
            FrameItem::ScopeBegin(scope)
                if elided_blends
                    .get(scope.owner.identity().get() as usize - 1)
                    .copied()
                    .unwrap_or(false) =>
            {
                elided_depth += 1;
                continue;
            }
            FrameItem::ScopeEnd if elided_depth > 0 => {
                elided_depth -= 1;
                continue;
            }
            _ => {}
        }
        let FrameItem::Node(node) = item else {
            return Err(opacity_source_refusal(
                "cannot include an unresolved source operation",
            ));
        };
        let rect = match node.geometry {
            Geometry::Rect(rect) | Geometry::Ellipse(rect) => rect,
            Geometry::Path(_) => {
                return Err(opacity_source_refusal(
                    "needs its path-source enclosure profile",
                ));
            }
        };
        if node.transform != source_to_stream {
            return Err(opacity_source_refusal(
                "needs its independently transformed contributor profile",
            ));
        }
        // A retained disabled box has no fill or stroke coverage. Enclosing
        // its fractional zero extent would fabricate a nonempty source cell.
        // Keep its geometry/identity, but do not make it source membership.
        if (rect.width == 0.0 || rect.height == 0.0) && node.stroke.is_none() {
            continue;
        }
        if node.paints.is_empty() && node.stroke.is_none() {
            continue;
        }
        let width = if let Some(stroke) = &node.stroke {
            if stroke.space() != StrokeSpace::Local
                || stroke.cap() != StrokeCap::Butt
                || stroke.join() != StrokeJoin::Miter
                || stroke.dash().is_some()
                || stroke.dash_intervals().is_some()
            {
                return Err(opacity_source_refusal(
                    "needs its complex-stroke enclosure profile",
                ));
            }
            stroke.width()
        } else {
            0.0
        };
        let half = width / 2.0;
        let x = rect.x - half;
        let y = rect.y - half;
        let right = x + (rect.width + width);
        let bottom = y + (rect.height + width);
        if [x, y, right, bottom]
            .into_iter()
            .any(|v| !v.is_finite() || v.abs() > 8_388_608.0)
        {
            return Err(opacity_source_refusal(
                "has an unrepresentable source enclosure",
            ));
        }
        let (x, y, right, bottom) = (x.floor(), y.floor(), right.ceil(), bottom.ceil());
        let exact_half = f64::from(width) / 2.0;
        if f64::from(rect.x) - exact_half < f64::from(x)
            || f64::from(rect.y) - exact_half < f64::from(y)
            || f64::from(rect.x) + f64::from(rect.width) + exact_half > f64::from(right)
            || f64::from(rect.y) + f64::from(rect.height) + exact_half > f64::from(bottom)
        {
            return Err(opacity_source_refusal(
                "has an inward-rounded source enclosure",
            ));
        }
        let next = Rectangle::from_xywh(x, y, right - x, bottom - y);
        bounds = Some(bounds.map_or(next, |old| math2::union(&[old, next])));
    }
    let domain = rframe::IsolatedSourceDomain::new(
        bounds.ok_or_else(|| opacity_source_refusal("has no complete source enclosure"))?,
        source_to_stream,
    )
    .map_err(|_| opacity_source_refusal("has an unrepresentable source mapping"))?;
    let mapped = math2::rect_transform(domain.rect(), &source_to_stream);
    if mapped
        .corners()
        .into_iter()
        .flatten()
        .any(|v| v.abs() > 8_388_608.0)
    {
        return Err(opacity_source_refusal(
            "has an out-of-range mapped source enclosure",
        ));
    }
    let mut item = scope_item(next_id, opacity);
    let FrameItem::ScopeBegin(scope) = &mut item else {
        unreachable!()
    };
    let ScopeEffect::Opacity(group) = scope.effect else {
        unreachable!()
    };
    scope.effect = ScopeEffect::Opacity(group.with_source_domain(domain));
    Ok(item)
}

fn blend_scope_item(next_id: &mut u64, composite: ScopeBlend) -> FrameItem {
    *next_id += 1;
    FrameItem::ScopeBegin(Scope {
        owner: VisualRef::new(Identity::new(*next_id), Provenance::new(*next_id)),
        effect: ScopeEffect::Blend(composite),
    })
}

fn clip_scope_item(next_id: &mut u64, clip: ClipPath) -> FrameItem {
    let scope_id = *next_id + 1;
    *next_id += 1;
    FrameItem::ScopeBegin(Scope {
        owner: VisualRef::new(Identity::new(scope_id), Provenance::new(scope_id)),
        effect: ScopeEffect::Clip(clip),
    })
}

fn map_point(transform: AffineTransform, point: (f32, f32)) -> (f32, f32) {
    (
        transform.matrix[0][0] * point.0
            + transform.matrix[0][1] * point.1
            + transform.matrix[0][2],
        transform.matrix[1][0] * point.0
            + transform.matrix[1][1] * point.1
            + transform.matrix[1][2],
    )
}

fn filter_scope_item(next_id: &mut u64, filter: Filter) -> FrameItem {
    let scope_id = *next_id + 1;
    *next_id += 1;
    FrameItem::ScopeBegin(Scope {
        owner: VisualRef::new(Identity::new(scope_id), Provenance::new(scope_id)),
        effect: ScopeEffect::Filter(filter),
    })
}

/// Whether the element's computed `transform` is anything but `none` — the
/// fact that breaks an enclosing one-pass route (Blink's paint-property
/// boundary, measured one code value apart from that route).
fn element_has_computed_transform(el: HtmlElement<'_>) -> Result<bool, CompileError> {
    let data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    Ok(!data.styles.primary().clone_transform().0.is_empty())
}

fn element_has_computed_clip_path(el: HtmlElement<'_>) -> Result<bool, CompileError> {
    let data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    Ok(!matches!(
        data.styles.primary().clone_clip_path(),
        style::values::generics::basic_shape::ClipPath::None
    ))
}

/// Root and HTML-ancestor clips live outside the SVG-local frame coordinate
/// system. Chromium installs the root clip at the CSS paint-layer boundary
/// (measured: neither SVG-user-space control matched), while an HTML ancestor
/// necessarily needs its own CSS box. This path-strategy rung refuses both
/// instead of applying a descendant clip in the wrong space.
fn reject_host_or_root_clip_path(svg: HtmlElement<'_>) -> Result<(), CompileError> {
    if element_has_computed_clip_path(svg)? {
        return Err(CompileError::UnsupportedClipPath(
            "clip-path on the root <svg> uses the host CSS-layer coordinate route".to_string(),
        ));
    }
    let mut ancestor = svg.traversal_parent();
    while let Some(element) = ancestor {
        if element_has_computed_clip_path(element)? {
            return Err(CompileError::UnsupportedClipPath(
                "clip-path on an HTML ancestor of the compiled <svg> needs that ancestor's CSS box"
                    .to_string(),
            ));
        }
        ancestor = element.traversal_parent();
    }
    Ok(())
}

/// Resolution of the admitted `<clipPath>` path strategy.
///
/// This is nested in the compiler because it deliberately reuses the exact
/// geometry, transform, authored-attribute and patrol functions that ordinary
/// SVG shapes use. A second geometry parser here would be a second engine.
mod clip_path {
    use std::collections::{HashMap, HashSet};

    use super::*;

    enum Resource<'d> {
        ClipPath {
            element: HtmlElement<'d>,
            inside_compiled_svg: bool,
        },
        Other,
    }

    /// Whole-document, document-ordered, first-id-wins resource lookup.
    pub(super) struct Resources<'d> {
        by_fragment: HashMap<String, Resource<'d>>,
    }

    impl<'d> Resources<'d> {
        pub(super) fn collect(
            document_root: HtmlElement<'d>,
            compiled_svg: HtmlElement<'d>,
        ) -> Self {
            let mut by_fragment = HashMap::new();
            let mut stack = vec![document_root];
            while let Some(element) = stack.pop() {
                let mut children = Vec::new();
                let mut child = element.first_element_child();
                while let Some(next) = child {
                    children.push(next);
                    child = next.next_element_sibling();
                }
                stack.extend(children.into_iter().rev());

                // Expanded `<use>` descendants are shadow content. DOM id
                // lookup never lets an earlier clone shadow the authored id.
                if has_use_ancestor(element) {
                    continue;
                }
                let Some(id) = element_id(element) else {
                    continue;
                };
                let resource = if element.local_name_string() == "clipPath" {
                    Resource::ClipPath {
                        element,
                        inside_compiled_svg: is_inside(element, compiled_svg),
                    }
                } else {
                    Resource::Other
                };
                by_fragment.entry(id).or_insert(resource);
            }
            Self { by_fragment }
        }
    }

    fn has_use_ancestor(element: HtmlElement<'_>) -> bool {
        let mut current = element.traversal_parent();
        while let Some(parent) = current {
            if parent.local_name_string() == "use" {
                return true;
            }
            current = parent.traversal_parent();
        }
        false
    }

    fn is_inside(element: HtmlElement<'_>, ancestor: HtmlElement<'_>) -> bool {
        let mut current = Some(element);
        while let Some(node) = current {
            if node.node_id() == ancestor.node_id() {
                return true;
            }
            current = node.traversal_parent();
        }
        false
    }

    fn element_id(element: HtmlElement<'_>) -> Option<String> {
        if let DemoNodeData::Element(data) = &element.dom_node().data {
            data.id_attr.as_ref().map(ToString::to_string)
        } else {
            None
        }
    }

    /// Resolve one target's typed computed `clip-path`. `Ok(None)` means
    /// computed `none` or an invalid reference, both of which install no clip.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve(
        resources: &Resources<'_>,
        target: HtmlElement<'_>,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        values: &EffectiveValues,
        bases: PercentBases,
        has_author_css: bool,
        override_skips: &HashMap<NodeId, String>,
    ) -> Result<Option<ClipPath>, CompileError> {
        let computed = computed_clip_path(target)?;
        let mut active = HashSet::new();
        let Some(layers) = resolve_computed(
            resources,
            computed,
            target_to_frame,
            target_box,
            values,
            bases,
            has_author_css,
            override_skips,
            &mut active,
        )?
        else {
            return Ok(None);
        };
        ClipPath::new(Arc::<[ClipLayer]>::from(layers))
            .map(Some)
            .map_err(|error| CompileError::UnsupportedClipPath(error.to_string()))
    }

    fn computed_clip_path(
        element: HtmlElement<'_>,
    ) -> Result<style::values::computed::basic_shape::ClipPath, CompileError> {
        let data = element
            .borrow_data()
            .ok_or(CompileError::MissingComputedStyle)?;
        Ok(data.styles.primary().clone_clip_path())
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_computed(
        resources: &Resources<'_>,
        computed: style::values::computed::basic_shape::ClipPath,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        values: &EffectiveValues,
        bases: PercentBases,
        has_author_css: bool,
        override_skips: &HashMap<NodeId, String>,
        active: &mut HashSet<NodeId>,
    ) -> Result<Option<Vec<ClipLayer>>, CompileError> {
        use style::values::generics::basic_shape::GenericClipPath;

        let url = match computed {
            GenericClipPath::None => return Ok(None),
            GenericClipPath::Url(url) => url,
            GenericClipPath::Shape(_, _) => {
                return Err(CompileError::UnsupportedClipPath(
                    "a CSS basic-shape clip-path uses the independently listed basic-shape route"
                        .to_string(),
                ));
            }
            GenericClipPath::Box(_) => {
                return Err(CompileError::UnsupportedClipPath(
                    "a CSS geometry-box clip-path needs the target's CSS/SVG box-world route"
                        .to_string(),
                ));
            }
        };
        let Some(resolved_url) = url.url() else {
            // A syntactically invalid URL computes to an invalid reference,
            // which CSS Masking defines as no clipping.
            return Ok(None);
        };
        let Some(fragment) = crate::svg_paint_server::same_document_fragment(resolved_url) else {
            return Err(CompileError::UnsupportedClipPath(format!(
                "url({resolved_url}) is external; this compiler owns no resource I/O"
            )));
        };
        resolve_reference(
            resources,
            fragment,
            target_to_frame,
            target_box,
            values,
            bases,
            has_author_css,
            override_skips,
            active,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_reference(
        resources: &Resources<'_>,
        fragment: &str,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        values: &EffectiveValues,
        bases: PercentBases,
        has_author_css: bool,
        override_skips: &HashMap<NodeId, String>,
        active: &mut HashSet<NodeId>,
    ) -> Result<Option<Vec<ClipLayer>>, CompileError> {
        let Some(resource) = resources.by_fragment.get(fragment) else {
            return Ok(None);
        };
        let (element, inside_compiled_svg) = match resource {
            Resource::Other => return Ok(None),
            Resource::ClipPath {
                element,
                inside_compiled_svg,
            } => (*element, *inside_compiled_svg),
        };
        if !inside_compiled_svg {
            return Err(CompileError::UnsupportedClipPath(format!(
                "url(#{fragment}) resolves outside the compiled SVG subtree"
            )));
        }

        // Chromium treats a display-pruned resource as an invalid target:
        // no clip is installed. Other properties are inert once it is pruned,
        // so decide this before the resource patrols.
        let data = element
            .borrow_data()
            .ok_or(CompileError::MissingComputedStyle)?;
        let display_none = data.styles.primary().clone_display().is_none();
        drop(data);
        if display_none {
            return Ok(None);
        }

        if active.len() >= rframe::MAX_CLIP_LAYERS {
            return Err(CompileError::UnsupportedClipPath(format!(
                "a clip-path reference chain exceeds the resolved {}-layer limit",
                rframe::MAX_CLIP_LAYERS
            )));
        }
        if !active.insert(element.node_id()) {
            return Err(CompileError::UnsupportedClipPath(format!(
                "url(#{fragment}) forms a cyclic clip-path chain, whose raster/path strategy is not admitted"
            )));
        }
        let result = resolve_resource(
            resources,
            element,
            target_to_frame,
            target_box,
            values,
            bases,
            has_author_css,
            override_skips,
            active,
        )
        .map(Some);
        active.remove(&element.node_id());
        result
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Units {
        UserSpaceOnUse,
        ObjectBoundingBox,
    }

    fn clip_path_units(element: HtmlElement<'_>) -> Units {
        match get_attr(element, "clipPathUnits")
            .as_deref()
            .map(trim_svg_whitespace)
        {
            Some("objectBoundingBox") => Units::ObjectBoundingBox,
            // Missing and invalid values both use the initial value in Blink.
            _ => Units::UserSpaceOnUse,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_resource(
        resources: &Resources<'_>,
        element: HtmlElement<'_>,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        values: &EffectiveValues,
        bases: PercentBases,
        has_author_css: bool,
        override_skips: &HashMap<NodeId, String>,
        active: &mut HashSet<NodeId>,
    ) -> Result<Vec<ClipLayer>, CompileError> {
        if let Some(reason) = override_skips.get(&element.node_id()) {
            return Err(CompileError::UnsupportedClipPath(format!(
                "the <clipPath> authored state is overridden at document load: {reason}"
            )));
        }
        patrol_rendering_attributes(element, "clipPath", &[])?;
        patrol_style_attribute(element, "clipPath")?;
        let patrol = patrol_computed_style(element, false)?;
        debug_assert_ne!(patrol.disposition, RenderDisposition::PrunedSubtree);

        let units = clip_path_units(element);
        let object_map = match units {
            Units::UserSpaceOnUse => AffineTransform::identity(),
            Units::ObjectBoundingBox => {
                let Some(reference) = target_box else {
                    return Err(CompileError::UnsupportedClipPath(
                        "clipPathUnits=objectBoundingBox needs a complete target geometry box"
                            .to_string(),
                    ));
                };
                // A zero-area target has a valid but degenerate object map;
                // Chromium clips everything, not nothing.
                if reference.width == 0.0 || reference.height == 0.0 {
                    return ClipLayer::new(Arc::<[ClipGeometry]>::from([]))
                        .map(|layer| vec![layer])
                        .map_err(|error| CompileError::UnsupportedClipPath(error.to_string()));
                }
                AffineTransform::from_acebdf(
                    reference.width,
                    0.0,
                    reference.x,
                    0.0,
                    reference.height,
                    reference.y,
                )
            }
        };

        // Exact measured order: map the unit square into the target bbox,
        // then apply the clipPath's own transform in target user space.
        let resource_transform =
            compose_element_transform(element, AffineTransform::identity(), "clipPath", bases)?;
        let resource_to_target = resource_transform.compose(&object_map);
        let resource_to_frame = target_to_frame.compose(&resource_to_target);
        let layer = resolve_layer(
            element,
            resource_to_frame,
            values,
            bases,
            has_author_css,
            override_skips,
        )?;
        let mut layers = vec![layer];

        // A clip-path on the resource itself intersects another independently
        // resolved resource. Invalid references mean no additional clip.
        if let Some(mut chained) = resolve_computed(
            resources,
            computed_clip_path(element)?,
            target_to_frame,
            target_box,
            values,
            bases,
            has_author_css,
            override_skips,
            active,
        )? {
            layers.append(&mut chained);
        }
        Ok(layers)
    }

    enum Contribution {
        None,
        Path(ClipGeometry),
        Mask(String),
    }

    fn resolve_layer(
        clip_path: HtmlElement<'_>,
        resource_to_frame: AffineTransform,
        values: &EffectiveValues,
        bases: PercentBases,
        has_author_css: bool,
        override_skips: &HashMap<NodeId, String>,
    ) -> Result<ClipLayer, CompileError> {
        let mut geometries = Vec::new();
        let mut child = clip_path.first_element_child();
        while let Some(element) = child {
            let tag = element.local_name_string();
            let contribution = match tag.as_str() {
                "rect" | "circle" | "ellipse" | "path" | "line" | "polygon" | "polyline" => {
                    shape_contribution(element, resource_to_frame, values, bases, override_skips)?
                }
                "use" => use_contribution(
                    element,
                    resource_to_frame,
                    values,
                    bases,
                    has_author_css,
                    override_skips,
                )?,
                "text" => text_contribution(element)?,
                tag if is_animation_element(tag) => Contribution::Mask(
                    "animation inside <clipPath> needs a sampled resource-geometry route"
                        .to_string(),
                ),
                // Blink examines only direct graphics/text/use children. A
                // direct <g> and every other element contribute nothing.
                _ => Contribution::None,
            };
            match contribution {
                Contribution::None => {}
                Contribution::Mask(reason) => {
                    return Err(CompileError::UnsupportedClipPath(reason));
                }
                Contribution::Path(geometry) => {
                    geometries.push(geometry);
                    if geometries.len() > rframe::MAX_CLIP_GEOMETRIES_PER_LAYER {
                        return Err(CompileError::UnsupportedClipPath(format!(
                            "a <clipPath> has {} visible path contributors; Chromium switches to its raster-mask strategy above {}",
                            geometries.len(),
                            rframe::MAX_CLIP_GEOMETRIES_PER_LAYER
                        )));
                    }
                }
            }
            child = element.next_element_sibling();
        }
        ClipLayer::new(Arc::<[ClipGeometry]>::from(geometries))
            .map_err(|error| CompileError::UnsupportedClipPath(error.to_string()))
    }

    fn text_contribution(element: HtmlElement<'_>) -> Result<Contribution, CompileError> {
        patrol_rendering_attributes(element, "text", TEXT_RENDERING_ATTRIBUTES_NOT_CONSUMED)?;
        patrol_style_attribute(element, "text")?;
        let patrol = patrol_computed_style(element, false)?;
        if patrol.disposition != RenderDisposition::Renders {
            return Ok(Contribution::None);
        }
        Ok(Contribution::Mask(
            "visible <text> inside <clipPath> uses Chromium's raster-mask strategy".to_string(),
        ))
    }

    fn shape_contribution(
        element: HtmlElement<'_>,
        inherited: AffineTransform,
        values: &EffectiveValues,
        bases: PercentBases,
        override_skips: &HashMap<NodeId, String>,
    ) -> Result<Contribution, CompileError> {
        let tag = element.local_name_string();
        if let Some(reason) = override_skips.get(&element.node_id()) {
            return Err(CompileError::UnsupportedClipPath(format!(
                "a <{tag}> contributor's authored geometry is overridden at document load: {reason}"
            )));
        }
        patrol_rendering_attributes(element, &tag, &[])?;
        patrol_style_attribute(element, &tag)?;
        let patrol = patrol_computed_style(element, tag == "rect")?;
        if patrol.disposition != RenderDisposition::Renders {
            return Ok(Contribution::None);
        }
        if computed_blend_scope(element)?.is_some() {
            return Err(CompileError::UnsupportedClipPath("mix-blend-mode/isolation on a geometric clip contributor needs its own source profile".to_string()));
        }
        if element_has_computed_clip_path(element)? {
            return Ok(Contribution::Mask(format!(
                "a <{tag}> contributor with its own clip-path uses Chromium's raster-mask strategy"
            )));
        }
        let transform = compose_element_transform(element, inherited, &tag, bases)?;
        let fill_rule = inherited_clip_rule(element)?;
        let geometry = clip_geometry(element, values, bases, fill_rule)?;
        ClipGeometry::new(transform, geometry)
            .map(Contribution::Path)
            .map_err(|error| CompileError::UnsupportedClipPath(error.to_string()))
    }

    fn use_contribution(
        element: HtmlElement<'_>,
        inherited: AffineTransform,
        values: &EffectiveValues,
        bases: PercentBases,
        has_author_css: bool,
        override_skips: &HashMap<NodeId, String>,
    ) -> Result<Contribution, CompileError> {
        if let Some(reason) = override_skips.get(&element.node_id()) {
            return Err(CompileError::UnsupportedClipPath(format!(
                "a <use> contributor's authored state is overridden at document load: {reason}"
            )));
        }
        patrol_rendering_attributes(element, "use", &[])?;
        patrol_style_attribute(element, "use")?;
        let patrol = patrol_computed_style(element, false)?;
        if patrol.disposition != RenderDisposition::Renders {
            return Ok(Contribution::None);
        }
        if computed_blend_scope(element)?.is_some() {
            return Err(CompileError::UnsupportedClipPath("mix-blend-mode/isolation on a geometric clip contributor needs its own source profile".to_string()));
        }
        if element_has_computed_clip_path(element)? {
            return Ok(Contribution::Mask(
                "a <use> contributor with its own clip-path uses Chromium's raster-mask strategy"
                    .to_string(),
            ));
        }
        if let DemoNodeData::Element(data) = &element.dom_node().data
            && let Some(refusal) = data.svg_use_refusal
        {
            return Err(CompileError::UnsupportedClipPath(format!(
                "a <use> contributor cannot be expanded: {refusal:?}"
            )));
        }
        if has_author_css {
            return Err(CompileError::UnsupportedClipPath(
                "a <use> contributor in a document with author CSS needs shadow-scoped selector matching"
                    .to_string(),
            ));
        }

        let use_transform = compose_element_transform(element, inherited, "use", bases)?;
        let x = geometry_attr_f32(element, "x", values, bases)?.unwrap_or(0.0);
        let y = geometry_attr_f32(element, "y", values, bases)?.unwrap_or(0.0);
        let clone_space =
            use_transform.compose(&AffineTransform::from_acebdf(1.0, 0.0, x, 0.0, 1.0, y));

        // Expansion creates the referenced element as the use's element
        // child. Blink only accepts a visible target graphics element for
        // clipping; a referenced group is therefore inert, not descended.
        if let Some(target) = element.first_element_child() {
            let tag = target.local_name_string();
            return match tag.as_str() {
                "rect" | "circle" | "ellipse" | "path" | "line" | "polygon" | "polyline" => {
                    shape_contribution(target, clone_space, values, bases, override_skips)
                }
                "text" => text_contribution(target),
                _ => Ok(Contribution::None),
            };
        }
        Ok(Contribution::None)
    }

    fn clip_geometry(
        element: HtmlElement<'_>,
        values: &EffectiveValues,
        bases: PercentBases,
        fill_rule: FillRule,
    ) -> Result<Geometry, CompileError> {
        let tag = element.local_name_string();
        Ok(match tag.as_str() {
            "rect" => {
                let x = geometry_attr_f32(element, "x", values, bases)?.unwrap_or(0.0);
                let y = geometry_attr_f32(element, "y", values, bases)?.unwrap_or(0.0);
                let width =
                    box_extent(geometry_attr_f32(element, "width", values, bases)?.unwrap_or(0.0));
                let height =
                    box_extent(geometry_attr_f32(element, "height", values, bases)?.unwrap_or(0.0));
                let rect = Rectangle::from_xywh(x, y, width, height);
                match rect_corner_radii(element, values, bases, width, height)? {
                    Some((rx, ry)) => {
                        let rounded = rounded_rect_path(rect, rx, ry)?;
                        let path = PathData::new(rounded.commands().to_vec(), fill_rule).map_err(
                            |error| CompileError::UnsupportedClipPath(error.to_string()),
                        )?;
                        Geometry::Path(Arc::new(path))
                    }
                    None => Geometry::Rect(rect),
                }
            }
            "circle" => {
                let radius = geometry_attr_f32(element, "r", values, bases)?
                    .filter(|radius| *radius > 0.0)
                    .unwrap_or(0.0);
                let cx = geometry_attr_f32(element, "cx", values, bases)?.unwrap_or(0.0);
                let cy = geometry_attr_f32(element, "cy", values, bases)?.unwrap_or(0.0);
                Geometry::Ellipse(Rectangle::from_xywh(
                    cx - radius,
                    cy - radius,
                    radius * 2.0,
                    radius * 2.0,
                ))
            }
            "ellipse" => {
                let cx = geometry_attr_f32(element, "cx", values, bases)?.unwrap_or(0.0);
                let cy = geometry_attr_f32(element, "cy", values, bases)?.unwrap_or(0.0);
                let rx = ellipse_radius(element, "rx", values, bases)?;
                let ry = ellipse_radius(element, "ry", values, bases)?;
                let (rx, ry) = match (rx, ry) {
                    (Some(rx), Some(ry)) => (rx, ry),
                    (Some(rx), None) => (rx, rx),
                    (None, Some(ry)) => (ry, ry),
                    (None, None) => (0.0, 0.0),
                };
                Geometry::Ellipse(Rectangle::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0))
            }
            "path" => {
                let commands = get_attr(element, "d")
                    .map(|value| crate::svg_path::parse_path_data(&value))
                    .unwrap_or_default();
                if commands.is_empty() {
                    Geometry::Rect(Rectangle::empty())
                } else {
                    Geometry::Path(Arc::new(PathData::new(commands, fill_rule).map_err(
                        |error| CompileError::BadPathData {
                            element: "path".to_string(),
                            offset: 0,
                            excerpt: error.to_string(),
                        },
                    )?))
                }
            }
            "line" => {
                let x1 = geometry_attr_f32(element, "x1", values, bases)?.unwrap_or(0.0);
                let y1 = geometry_attr_f32(element, "y1", values, bases)?.unwrap_or(0.0);
                let x2 = geometry_attr_f32(element, "x2", values, bases)?.unwrap_or(0.0);
                let y2 = geometry_attr_f32(element, "y2", values, bases)?.unwrap_or(0.0);
                Geometry::Path(Arc::new(
                    PathData::new(
                        vec![
                            rframe::PathCommand::MoveTo { x: x1, y: y1 },
                            rframe::PathCommand::LineTo { x: x2, y: y2 },
                        ],
                        fill_rule,
                    )
                    .map_err(|error| CompileError::UnsupportedClipPath(error.to_string()))?,
                ))
            }
            "polygon" | "polyline" => {
                let points = get_attr(element, "points")
                    .map(|value| crate::svg_path::parse_points(&value))
                    .unwrap_or_default();
                let Some(((first_x, first_y), rest)) = points.split_first() else {
                    return Ok(Geometry::Rect(Rectangle::empty()));
                };
                let mut commands = Vec::with_capacity(points.len() + 1);
                commands.push(rframe::PathCommand::MoveTo {
                    x: *first_x,
                    y: *first_y,
                });
                for (x, y) in rest {
                    commands.push(rframe::PathCommand::LineTo { x: *x, y: *y });
                }
                if tag == "polygon" {
                    commands.push(rframe::PathCommand::Close);
                }
                Geometry::Path(Arc::new(PathData::new(commands, fill_rule).map_err(
                    |error| CompileError::BadPathData {
                        element: tag,
                        offset: 0,
                        excerpt: error.to_string(),
                    },
                )?))
            }
            _ => unreachable!("clip geometry dispatch is closed"),
        })
    }

    /// The pinned Servo build has no `clip-rule` longhand. Attribute values
    /// therefore take the same direct, inherited route as the admitted
    /// `text-anchor` attribute; any CSS declaration is quarantined by the
    /// authored-CSS patrol before this function can silently lose precedence.
    fn inherited_clip_rule(element: HtmlElement<'_>) -> Result<FillRule, CompileError> {
        let mut current = Some(element);
        while let Some(candidate) = current {
            if let Some(raw) = get_attr(candidate, "clip-rule") {
                if raw.contains("/*") {
                    return Err(CompileError::UnsupportedClipPath(
                        "clip-rule presentation attribute contains a CSS comment; the direct attribute decoder does not tokenize comments"
                            .to_string(),
                    ));
                }
                if raw.contains('\\') {
                    return Err(CompileError::UnsupportedClipPath(
                        "clip-rule presentation attribute contains a CSS escape; the direct attribute decoder does not tokenize escapes"
                            .to_string(),
                    ));
                }
                let value = trim_svg_whitespace(&raw).to_ascii_lowercase();
                match value.as_str() {
                    "nonzero" => return Ok(FillRule::NonZero),
                    "evenodd" => return Ok(FillRule::EvenOdd),
                    "initial" => return Ok(FillRule::NonZero),
                    // `clip-rule` is inherited. These keywords remove the
                    // candidate's own value and continue at its parent here.
                    "inherit" | "unset" | "revert" | "revert-layer" => {}
                    value if value.contains("var(") => {
                        return Err(CompileError::UnsupportedClipPath(
                            "clip-rule presentation attribute uses var(), whose substitution is not represented at this Stylo pin"
                                .to_string(),
                        ));
                    }
                    // Invalid presentation hints are absent from the cascade.
                    _ => {}
                }
            }
            current = candidate.traversal_parent();
        }
        Ok(FillRule::NonZero)
    }
}

/// Resolution of one same-document SVG `<filter>` into a source-neutral,
/// bounded image-operation program. URL lookup, units, authored result names,
/// fallback inputs, and presentation attributes stop here.
mod filter_resource {
    use std::collections::HashMap;

    use cssparser::{Parser, ParserInput, Token};

    use super::*;

    enum Resource<'d> {
        Filter {
            element: HtmlElement<'d>,
            inside_compiled_svg: bool,
        },
        Other,
    }

    /// Whole-document, document-ordered, first-id-wins filter lookup.
    pub(super) struct Resources<'d> {
        by_fragment: HashMap<String, Resource<'d>>,
    }

    impl<'d> Resources<'d> {
        pub(super) fn collect(
            document_root: HtmlElement<'d>,
            compiled_svg: HtmlElement<'d>,
        ) -> Self {
            let mut by_fragment = HashMap::new();
            let mut stack = vec![document_root];
            while let Some(element) = stack.pop() {
                let mut children = Vec::new();
                let mut child = element.first_element_child();
                while let Some(next) = child {
                    children.push(next);
                    child = next.next_element_sibling();
                }
                stack.extend(children.into_iter().rev());

                // Expanded `<use>` descendants are shadow content. Their ids
                // never participate in authored DOM fragment lookup.
                if has_use_ancestor(element) {
                    continue;
                }
                let Some(id) = element_id(element) else {
                    continue;
                };
                let resource = if element.local_name_string() == "filter" {
                    Resource::Filter {
                        element,
                        inside_compiled_svg: is_inside(element, compiled_svg),
                    }
                } else {
                    Resource::Other
                };
                by_fragment.entry(id).or_insert(resource);
            }
            Self { by_fragment }
        }
    }

    fn has_use_ancestor(element: HtmlElement<'_>) -> bool {
        let mut current = element.traversal_parent();
        while let Some(parent) = current {
            if parent.local_name_string() == "use" {
                return true;
            }
            current = parent.traversal_parent();
        }
        false
    }

    fn is_inside(element: HtmlElement<'_>, ancestor: HtmlElement<'_>) -> bool {
        let mut current = Some(element);
        while let Some(node) = current {
            if node.node_id() == ancestor.node_id() {
                return true;
            }
            current = node.traversal_parent();
        }
        false
    }

    fn element_id(element: HtmlElement<'_>) -> Option<String> {
        if let DemoNodeData::Element(data) = &element.dom_node().data {
            data.id_attr.as_ref().map(ToString::to_string)
        } else {
            None
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(super) enum AuthoredFilter {
        None,
        Fragment(String),
    }

    fn entire_url(raw: &str) -> Option<String> {
        let mut input = ParserInput::new(raw);
        let mut parser = Parser::new(&mut input);
        let parsed: Result<_, cssparser::ParseError<'_, ()>> =
            parser.parse_entirely(|input| input.expect_url().map_err(Into::into));
        parsed.ok().map(|url| url.to_string())
    }

    fn entire_ident(raw: &str) -> Option<String> {
        let mut input = ParserInput::new(raw);
        let mut parser = Parser::new(&mut input);
        let parsed: Result<_, cssparser::ParseError<'_, ()>> =
            parser.parse_entirely(|input| input.expect_ident_cloned().map_err(Into::into));
        parsed.ok().map(|ident| ident.to_string())
    }

    fn filter_function(name: &str) -> bool {
        matches!(
            name.to_ascii_lowercase().as_str(),
            "blur"
                | "brightness"
                | "contrast"
                | "drop-shadow"
                | "grayscale"
                | "hue-rotate"
                | "invert"
                | "opacity"
                | "saturate"
                | "sepia"
        )
    }

    /// Decode only the direct presentation-attribute spelling. The pinned
    /// Servo cascade cannot parse URL filters, so CSS declarations are
    /// quarantined by the separate authored-CSS patrol.
    pub(super) fn authored_filter(
        element: HtmlElement<'_>,
    ) -> Result<AuthoredFilter, CompileError> {
        let Some(raw) = get_attr(element, "filter") else {
            return Ok(AuthoredFilter::None);
        };
        if let Some(url) = entire_url(&raw) {
            // cssparser preserves comments that occurred *inside* url() in
            // the returned string. Chromium treats those spellings as a bad
            // URL token and drops the presentation hint; comments around the
            // complete token are skipped and therefore do not appear here.
            if url.contains("/*") {
                return Ok(AuthoredFilter::None);
            }
            let base = ::url::Url::parse("about:blank").expect("fixed URL base");
            let url = base.join(&url).map_err(|_| {
                CompileError::UnsupportedFilter(format!(
                    "url({url}) is a relative external reference; this compiler owns no resource base or I/O"
                ))
            })?;
            let Some(fragment) = crate::svg_paint_server::same_document_fragment(&url) else {
                return Err(CompileError::UnsupportedFilter(format!(
                    "url({url}) is external; this compiler owns no resource I/O"
                )));
            };
            return Ok(AuthoredFilter::Fragment(fragment.to_string()));
        }
        if let Some(ident) = entire_ident(&raw) {
            return Ok(match ident.to_ascii_lowercase().as_str() {
                "none" | "initial" | "unset" | "revert" | "revert-layer" => AuthoredFilter::None,
                "inherit" => {
                    return Err(CompileError::UnsupportedFilter(
                        "filter presentation attribute uses inherit, whose parent computed filter is not represented at this Stylo pin"
                            .to_string(),
                    ));
                }
                // An invalid presentation hint contributes no declaration.
                _ => AuthoredFilter::None,
            });
        }

        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        // `expect_url` owns both URL token spellings: url(#f) and
        // url("#f"). `entire_url` already accepted a lone URL above, so a
        // successful parse here means there is residual syntax to classify.
        // Parsing the first token with `next` would expose quoted url() as a
        // generic Function token and could silently turn a valid filter list
        // into `none`.
        if parser.try_parse(|input| input.expect_url()).is_ok() {
            let second = parser.next().ok().cloned();
            return match second {
                Some(Token::UnquotedUrl(_)) | Some(Token::Function(_)) | Some(Token::Comma) => {
                    Err(CompileError::UnsupportedFilter(
                        "filter presentation attribute uses multiple filter operations".to_string(),
                    ))
                }
                // An ident or bad token after the URL invalidates the whole
                // presentation hint. Chromium drops it rather than applying
                // the URL prefix.
                _ => Ok(AuthoredFilter::None),
            };
        }
        let first = parser.next().ok().cloned();
        match first {
            Some(Token::Function(name)) if name.eq_ignore_ascii_case("var") => {
                Err(CompileError::UnsupportedFilter(
                    "filter presentation attribute uses var(), whose substitution is not represented at this Stylo pin"
                        .to_string(),
                ))
            }
            Some(Token::Function(name)) if filter_function(&name) => {
                Err(CompileError::UnsupportedFilter(
                    "filter presentation attribute uses CSS filter functions, which are a separate unresolved operation grammar"
                        .to_string(),
                ))
            }
            // Bad URLs and every other malformed value contribute no hint.
            _ => Ok(AuthoredFilter::None),
        }
    }

    #[derive(Debug)]
    pub(super) enum Resolution {
        None,
        /// A valid empty graph or non-positive effect region produces no
        /// target pixels.
        Hide,
        Apply(Filter),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Units {
        UserSpaceOnUse,
        ObjectBoundingBox,
    }

    fn filter_units(element: HtmlElement<'_>) -> Units {
        match get_attr(element, "filterUnits")
            .as_deref()
            .map(trim_svg_whitespace)
        {
            Some("userSpaceOnUse") => Units::UserSpaceOnUse,
            _ => Units::ObjectBoundingBox,
        }
    }

    fn primitive_units(element: HtmlElement<'_>) -> Units {
        match get_attr(element, "primitiveUnits")
            .as_deref()
            .map(trim_svg_whitespace)
        {
            Some("objectBoundingBox") => Units::ObjectBoundingBox,
            _ => Units::UserSpaceOnUse,
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum RegionLength {
        Number(f32),
        /// Authored percentage number: `100` means 100%. Blink resolves
        /// `basis * percentage / 100`, and that operation order is pixel
        /// observable at large finite values.
        Percentage(f32),
    }

    fn region_length(
        element: HtmlElement<'_>,
        name: &str,
        owner: &str,
    ) -> Result<Option<RegionLength>, CompileError> {
        let Some(raw) = get_attr(element, name) else {
            return Ok(None);
        };
        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        let token = parser.next().ok().cloned();
        if parser.expect_exhausted().is_err() {
            return Err(CompileError::UnsupportedFilter(format!(
                "{owner} {name} uses a value list this direct length parser cannot carry"
            )));
        }
        match token {
            Some(Token::Number { value, .. }) if value.is_finite() => {
                Ok(Some(RegionLength::Number(value)))
            }
            Some(Token::Number { .. }) => Err(CompileError::UnsupportedFilter(format!(
                "{owner} {name} crosses the unimplemented Web used-length range"
            ))),
            Some(Token::Percentage { unit_value, .. }) if unit_value.is_finite() => {
                let authored = trim_svg_whitespace(&raw)
                    .strip_suffix('%')
                    .and_then(|number| number.parse::<f32>().ok())
                    .unwrap_or(unit_value * 100.0);
                if !authored.is_finite() {
                    return Err(CompileError::UnsupportedFilter(format!(
                        "{owner} {name} percentage resolves outside the finite frame range"
                    )));
                }
                Ok(Some(RegionLength::Percentage(authored)))
            }
            Some(Token::Percentage { .. }) => Err(CompileError::UnsupportedFilter(format!(
                "{owner} {name} crosses the unimplemented Web used-length range"
            ))),
            Some(Token::Dimension { value, unit, .. })
                if value.is_finite() && unit.eq_ignore_ascii_case("px") =>
            {
                Ok(Some(RegionLength::Number(value)))
            }
            Some(Token::Dimension { unit, .. }) if unit.eq_ignore_ascii_case("px") => {
                Err(CompileError::UnsupportedFilter(format!(
                    "{owner} {name} crosses the unimplemented Web used-length range"
                )))
            }
            Some(Token::Dimension { unit, .. }) => Err(CompileError::UnsupportedFilter(format!(
                "{owner} {name} uses the {unit} unit, whose basis is not admitted"
            ))),
            Some(Token::Function(function)) => Err(CompileError::UnsupportedFilter(format!(
                "{owner} {name} uses {function}(), whose computed length is not represented at this Stylo pin"
            ))),
            // Invalid values use the field's default.
            _ => Ok(None),
        }
    }

    fn resolve_region_length(value: RegionLength, units: Units, basis: f32) -> f32 {
        match (units, value) {
            (Units::UserSpaceOnUse, RegionLength::Number(value)) => value,
            (Units::ObjectBoundingBox, RegionLength::Number(value)) => value * basis,
            (_, RegionLength::Percentage(percentage)) => basis * percentage / 100.0,
        }
    }

    fn default_region_length(percentage: f32) -> RegionLength {
        RegionLength::Percentage(percentage)
    }

    fn patrol_used_range(owner: &str, name: &str, value: f32) -> Result<(), CompileError> {
        let outside = match name {
            "x" | "y" => !(WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX).contains(&value),
            "width" | "height" => value > WEB_USED_LENGTH_MAX,
            _ => false,
        };
        if outside {
            return Err(CompileError::UnsupportedFilter(format!(
                "{owner} {name} crosses the unimplemented Web used-length range"
            )));
        }
        Ok(())
    }

    fn filter_region(
        element: HtmlElement<'_>,
        units: Units,
        target_box: Rectangle,
        bases: PercentBases,
    ) -> Result<Rectangle, CompileError> {
        let x_basis = match units {
            Units::UserSpaceOnUse => bases.width,
            Units::ObjectBoundingBox => target_box.width,
        };
        let y_basis = match units {
            Units::UserSpaceOnUse => bases.height,
            Units::ObjectBoundingBox => target_box.height,
        };
        let mut x = resolve_region_length(
            region_length(element, "x", "filter region")?.unwrap_or(default_region_length(-10.0)),
            units,
            x_basis,
        );
        let mut y = resolve_region_length(
            region_length(element, "y", "filter region")?.unwrap_or(default_region_length(-10.0)),
            units,
            y_basis,
        );
        let width = resolve_region_length(
            region_length(element, "width", "filter region")?
                .unwrap_or(default_region_length(120.0)),
            units,
            x_basis,
        );
        let height = resolve_region_length(
            region_length(element, "height", "filter region")?
                .unwrap_or(default_region_length(120.0)),
            units,
            y_basis,
        );
        if units == Units::ObjectBoundingBox {
            x += target_box.x;
            y += target_box.y;
        }
        if ![x, y, width, height].into_iter().all(f32::is_finite) {
            return Err(CompileError::UnsupportedFilter(
                "filter region resolves outside the finite frame range".to_string(),
            ));
        }
        patrol_used_range("filter region", "x", x)?;
        patrol_used_range("filter region", "y", y)?;
        patrol_used_range("filter region", "width", width)?;
        patrol_used_range("filter region", "height", height)?;
        Ok(Rectangle::from_xywh(x, y, width, height))
    }

    fn intersect_rect(a: Rectangle, b: Rectangle) -> Option<Rectangle> {
        let x0 = a.x.max(b.x);
        let y0 = a.y.max(b.y);
        let x1 = (a.x + a.width).min(b.x + b.width);
        let y1 = (a.y + a.height).min(b.y + b.height);
        (x1 > x0 && y1 > y0).then(|| Rectangle::from_xywh(x0, y0, x1 - x0, y1 - y0))
    }

    fn primitive_region(
        primitive: HtmlElement<'_>,
        units: Units,
        target_box: Rectangle,
        bases: PercentBases,
        filter_region: Rectangle,
        default_region: Rectangle,
    ) -> Result<Rectangle, CompileError> {
        let x_basis = match units {
            Units::UserSpaceOnUse => bases.width,
            Units::ObjectBoundingBox => target_box.width,
        };
        let y_basis = match units {
            Units::UserSpaceOnUse => bases.height,
            Units::ObjectBoundingBox => target_box.height,
        };
        let parsed_x = region_length(primitive, "x", "filter primitive region")?;
        let parsed_y = region_length(primitive, "y", "filter primitive region")?;
        let parsed_width = region_length(primitive, "width", "filter primitive region")?;
        let parsed_height = region_length(primitive, "height", "filter primitive region")?;
        if parsed_x.is_none()
            && parsed_y.is_none()
            && parsed_width.is_none()
            && parsed_height.is_none()
        {
            return Ok(default_region);
        }
        let mut x = parsed_x
            .map(|value| resolve_region_length(value, units, x_basis))
            .unwrap_or(default_region.x);
        let mut y = parsed_y
            .map(|value| resolve_region_length(value, units, y_basis))
            .unwrap_or(default_region.y);
        let width = parsed_width
            .map(|value| resolve_region_length(value, units, x_basis))
            .unwrap_or(default_region.width);
        let height = parsed_height
            .map(|value| resolve_region_length(value, units, y_basis))
            .unwrap_or(default_region.height);
        if units == Units::ObjectBoundingBox {
            if parsed_x.is_some() {
                x += target_box.x;
            }
            if parsed_y.is_some() {
                y += target_box.y;
            }
        }
        if ![x, y, width, height].into_iter().all(f32::is_finite) {
            return Err(CompileError::UnsupportedFilter(
                "filter primitive region resolves outside the finite frame range".to_string(),
            ));
        }
        for (name, value) in [("x", x), ("y", y), ("width", width), ("height", height)] {
            patrol_used_range("filter primitive region", name, value)?;
        }
        if width <= 0.0 || height <= 0.0 {
            return Err(CompileError::UnsupportedFilter(
                "a non-positive filter primitive region is not yet represented as a transparent graph result"
                    .to_string(),
            ));
        }
        intersect_rect(
            Rectangle::from_xywh(x, y, width, height),
            filter_region,
        )
        .ok_or_else(|| {
            CompileError::UnsupportedFilter(
                "a filter primitive region outside the effect region is not yet represented as a transparent graph result"
                    .to_string(),
            )
        })
    }

    fn filter_has_href(element: HtmlElement<'_>) -> bool {
        if get_attr(element, "href").is_some() {
            return true;
        }
        if let DemoNodeData::Element(data) = &element.dom_node().data {
            data.attrs.iter().any(|attr| {
                attr.name.ns.as_ref() == "http://www.w3.org/1999/xlink"
                    && attr.name.local.as_ref() == "href"
            })
        } else {
            false
        }
    }

    fn patrol_color_style(element: HtmlElement<'_>) -> Result<(), CompileError> {
        if let Some(style) = get_attr(element, "style") {
            if style.contains('\\') {
                return Err(CompileError::UnsupportedFilter(
                    "inline style in a filter resource contains a CSS escape; property identity cannot be proven by the direct decoder"
                        .to_string(),
                ));
            }
            if css_declares_property(&style, "color-interpolation-filters") {
                return Err(CompileError::UnsupportedFilter(
                    "CSS color-interpolation-filters in a filter resource is not represented by the pinned cascade; use of it is quarantined from the direct attribute decoder"
                        .to_string(),
                ));
            }
        }
        Ok(())
    }

    /// Direct inherited presentation-attribute route. Chromium 149 measures
    /// missing/invalid/`initial` as linearRGB, while explicit `auto` is
    /// byte-identical to sRGB; those are distinct branches here.
    fn inherited_color_space(primitive: HtmlElement<'_>) -> Result<FilterColorSpace, CompileError> {
        let mut current = Some(primitive);
        while let Some(candidate) = current {
            patrol_color_style(candidate)?;
            if let Some(raw) = get_attr(candidate, "color-interpolation-filters") {
                if raw.contains("/*") {
                    return Err(CompileError::UnsupportedFilter(
                        "color-interpolation-filters presentation attribute contains a CSS comment; the direct attribute decoder does not tokenize comments"
                            .to_string(),
                    ));
                }
                if raw.contains('\\') {
                    return Err(CompileError::UnsupportedFilter(
                        "color-interpolation-filters presentation attribute contains a CSS escape; the direct attribute decoder does not tokenize escapes"
                            .to_string(),
                    ));
                }
                let value = trim_svg_whitespace(&raw).to_ascii_lowercase();
                match value.as_str() {
                    "linearrgb" | "initial" => return Ok(FilterColorSpace::LinearRgb),
                    "srgb" | "auto" => return Ok(FilterColorSpace::Srgb),
                    "inherit" | "unset" | "revert" | "revert-layer" => {}
                    value if value.contains("var(") => {
                        return Err(CompileError::UnsupportedFilter(
                            "color-interpolation-filters presentation attribute uses var(), whose substitution is not represented at this Stylo pin"
                                .to_string(),
                        ));
                    }
                    // Invalid presentation hints are absent.
                    _ => {}
                }
            }
            current = candidate.traversal_parent();
        }
        Ok(FilterColorSpace::LinearRgb)
    }

    fn parse_std_deviation(
        element: HtmlElement<'_>,
        owner: &str,
        initial: f32,
    ) -> Result<(f32, f32), CompileError> {
        let initial = (initial, initial);
        let Some(raw) = get_attr(element, "stdDeviation") else {
            return Ok(initial);
        };
        if raw.contains("/*") {
            return Err(CompileError::UnsupportedFilter(format!(
                "{owner} stdDeviation contains a CSS comment outside the SVG number grammar"
            )));
        }
        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        let Ok(first) = parser.expect_number() else {
            return Ok(initial);
        };
        let second = if parser.is_exhausted() {
            first
        } else {
            let had_comma = parser.try_parse(|input| input.expect_comma()).is_ok();
            // Blink's SVG number-optional-number reader preserves a parsed
            // first member followed by one trailing comma.
            if had_comma && parser.is_exhausted() {
                first
            } else {
                let Ok(second) = parser.expect_number() else {
                    return Ok(initial);
                };
                if parser.expect_exhausted().is_err() {
                    return Ok(initial);
                }
                second
            }
        };
        if !first.is_finite() || !second.is_finite() {
            return Err(CompileError::UnsupportedFilter(format!(
                "{owner} stdDeviation crosses the finite resolved-filter range"
            )));
        }
        Ok((first.max(0.0), second.max(0.0)))
    }

    /// One SVG `<number>` field as Blink 149 measures it for offset and
    /// arithmetic-coefficient attributes. A lone trailing comma preserves the
    /// parsed prefix; every other invalid form contributes the field's
    /// initial value.
    fn svg_number(element: HtmlElement<'_>, name: &str, initial: f32) -> f32 {
        let Some(raw) = get_attr(element, name) else {
            return initial;
        };
        if raw.contains("/*") {
            return initial;
        }
        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        let Ok(value) = parser.expect_number() else {
            return initial;
        };
        if !value.is_finite() {
            return initial;
        }
        if parser.is_exhausted()
            || (parser.try_parse(|input| input.expect_comma()).is_ok() && parser.is_exhausted())
        {
            value
        } else {
            initial
        }
    }

    fn patrol_flood_style(element: HtmlElement<'_>, owner: &str) -> Result<(), CompileError> {
        let Some(style) = get_attr(element, "style") else {
            return Ok(());
        };
        if style.contains('\\') {
            return Err(CompileError::UnsupportedFilter(format!(
                "inline style on <{owner}> contains a CSS escape; property identity cannot be proven by the direct decoder"
            )));
        }
        for property in ["flood-color", "flood-opacity"] {
            if css_declares_property(&style, property) {
                return Err(CompileError::UnsupportedFilter(format!(
                    "CSS {property} on <{owner}> is not represented by the pinned cascade; its direct presentation attribute is a separate ingress"
                )));
            }
        }
        Ok(())
    }

    fn flood_color(element: HtmlElement<'_>, owner: &str) -> Result<AbsoluteColor, CompileError> {
        let Some(raw) = get_attr(element, "flood-color") else {
            return Ok(AbsoluteColor::BLACK);
        };
        let lowered = raw.to_ascii_lowercase();
        let trimmed = trim_svg_whitespace(&lowered);
        if lowered.contains("var(") {
            return Err(CompileError::UnsupportedFilter(format!(
                "{owner} flood-color resolves through var(), whose substitution is not represented at this Stylo pin"
            )));
        }
        if trimmed == "inherit" {
            return Err(CompileError::UnsupportedFilter(format!(
                "{owner} flood-color uses inherit, which needs the unavailable cascaded flood-color longhand"
            )));
        }
        if matches!(trimmed, "initial" | "unset" | "revert" | "revert-layer") {
            return Ok(AbsoluteColor::BLACK);
        }
        match parse_color_attribute(&raw) {
            Some(ParsedColorAttribute::Absolute(color)) => Ok(color),
            Some(ParsedColorAttribute::CurrentColor) => {
                let Some(data) = element.borrow_data() else {
                    return Ok(AbsoluteColor::BLACK);
                };
                Ok(data.styles.primary().clone_color())
            }
            Some(ParsedColorAttribute::BeyondSlice(reason)) => {
                Err(CompileError::UnsupportedFilter(format!(
                    "{owner} flood-color is outside the admitted color slice: {reason}"
                )))
            }
            // An invalid presentation hint contributes the initial black.
            None => Ok(AbsoluteColor::BLACK),
        }
    }

    fn flood_opacity(element: HtmlElement<'_>, owner: &str) -> Result<f32, CompileError> {
        let Some(raw) = get_attr(element, "flood-opacity") else {
            return Ok(1.0);
        };
        let lowered = raw.to_ascii_lowercase();
        let trimmed = trim_svg_whitespace(&lowered);
        if lowered.contains("var(") {
            return Err(CompileError::UnsupportedFilter(format!(
                "{owner} flood-opacity resolves through var(), whose substitution is not represented at this Stylo pin"
            )));
        }
        if trimmed == "inherit" {
            return Err(CompileError::UnsupportedFilter(format!(
                "{owner} flood-opacity uses inherit, which needs the unavailable cascaded flood-opacity longhand"
            )));
        }
        if matches!(trimmed, "initial" | "unset" | "revert" | "revert-layer") {
            return Ok(1.0);
        }
        let mut input = ParserInput::new(trimmed);
        let mut parser = Parser::new(&mut input);
        let token = parser.next().ok().cloned();
        if parser.expect_exhausted().is_err() {
            return Ok(1.0);
        }
        let value = match token {
            Some(Token::Number { value, .. }) if value.is_finite() => value,
            // Keep the CSS token's f64-parse, divide, then f32 normalization.
            // Parsing the authored percentage into f32 before dividing can
            // choose the adjacent used alpha and is raster-observable after
            // arithmetic composition.
            Some(Token::Percentage { unit_value, .. }) if unit_value.is_finite() => unit_value,
            Some(Token::Function(_)) => {
                return Err(CompileError::UnsupportedFilter(format!(
                    "{owner} flood-opacity is a CSS function this build cannot evaluate without a computation context"
                )));
            }
            _ => return Ok(1.0),
        };
        Ok(value.clamp(0.0, 1.0))
    }

    fn flood_source(element: HtmlElement<'_>, owner: &str) -> Result<CGColor32F, CompileError> {
        let color = admitted_srgb(flood_color(element, owner)?, 1.0).map_err(|reason| {
            CompileError::UnsupportedFilter(format!(
                "{owner} flood-color is outside the admitted color slice: {reason}"
            ))
        })?;
        let alpha = (f32::from(color.a()) / 255.0) * flood_opacity(element, owner)?;
        CGColor32F::from_rgb8_alpha(color, alpha).map_err(|error| {
            CompileError::UnsupportedFilter(format!("{owner} resolved color is unusable: {error}"))
        })
    }

    /// One lighting-family SVGAnimatedNumber value as Chromium 149 exposes
    /// it. An exactly empty attribute is the animated-number zero; ASCII
    /// whitespace-only and every other malformed spelling use the field's
    /// initial value.
    fn lighting_number(element: HtmlElement<'_>, name: &str, initial: f32) -> f32 {
        if get_attr(element, name).as_deref() == Some("") {
            0.0
        } else {
            svg_number(element, name, initial)
        }
    }

    fn patrol_lighting_style(element: HtmlElement<'_>, owner: &str) -> Result<(), CompileError> {
        let Some(style) = get_attr(element, "style") else {
            return Ok(());
        };
        if style.contains('\\') {
            return Err(CompileError::UnsupportedFilter(format!(
                "inline style on <{owner}> contains a CSS escape; property identity cannot be proven by the direct decoder"
            )));
        }
        if css_declares_property(&style, "lighting-color") {
            return Err(CompileError::UnsupportedFilter(format!(
                "CSS lighting-color on <{owner}> is not represented by the pinned cascade; its direct presentation attribute is a separate ingress"
            )));
        }
        Ok(())
    }

    fn lighting_color(element: HtmlElement<'_>, owner: &str) -> Result<CGColor, CompileError> {
        let absolute = match get_attr(element, "lighting-color") {
            None => AbsoluteColor::WHITE,
            Some(raw) => {
                let lowered = raw.to_ascii_lowercase();
                let trimmed = trim_svg_whitespace(&lowered);
                if lowered.contains("var(") {
                    return Err(CompileError::UnsupportedFilter(format!(
                        "{owner} lighting-color resolves through var(), whose substitution is not represented at this Stylo pin"
                    )));
                }
                if trimmed == "inherit" {
                    return Err(CompileError::UnsupportedFilter(format!(
                        "{owner} lighting-color uses inherit, which needs the unavailable cascaded lighting-color longhand"
                    )));
                }
                if matches!(trimmed, "initial" | "unset" | "revert" | "revert-layer") {
                    AbsoluteColor::WHITE
                } else {
                    match parse_color_attribute(&raw) {
                        Some(ParsedColorAttribute::Absolute(color)) => color,
                        Some(ParsedColorAttribute::CurrentColor) => element
                            .borrow_data()
                            .map(|data| data.styles.primary().clone_color())
                            .unwrap_or(AbsoluteColor::WHITE),
                        Some(ParsedColorAttribute::BeyondSlice(reason)) => {
                            return Err(CompileError::UnsupportedFilter(format!(
                                "{owner} lighting-color is outside the admitted color slice: {reason}"
                            )));
                        }
                        // An invalid presentation hint contributes initial white.
                        None => AbsoluteColor::WHITE,
                    }
                }
            }
        };
        let color = admitted_srgb(absolute, 1.0).map_err(|reason| {
            CompileError::UnsupportedFilter(format!(
                "{owner} lighting-color is outside the admitted color slice: {reason}"
            ))
        })?;
        // Blink adapts only RGB into the operation space. Authored color
        // alpha has no effect on either lighting primitive.
        Ok(CGColor::from_rgb(color.r(), color.g(), color.b()))
    }

    fn lighting_point(
        element: HtmlElement<'_>,
        units: Units,
        target_box: Rectangle,
        x_name: &str,
        y_name: &str,
        z_name: &str,
    ) -> [f32; 3] {
        let x = lighting_number(element, x_name, 0.0);
        let y = lighting_number(element, y_name, 0.0);
        let z = lighting_number(element, z_name, 0.0);
        match units {
            Units::UserSpaceOnUse => [x, y, z],
            Units::ObjectBoundingBox => {
                // Blink's Resolve3dPoint uses the normalized diagonal for Z,
                // with this exact float operation order.
                let z_basis = ((target_box.width * target_box.width
                    + target_box.height * target_box.height)
                    / 2.0)
                    .sqrt();
                [
                    target_box.x + x * target_box.width,
                    target_box.y + y * target_box.height,
                    z * z_basis,
                ]
            }
        }
    }

    fn diffuse_light_source(
        primitive: HtmlElement<'_>,
        primitive_units: Units,
        target_box: Rectangle,
        override_skips: &HashMap<NodeId, String>,
    ) -> Result<Option<FilterLightSource>, CompileError> {
        let mut child = primitive.first_element_child();
        while let Some(candidate) = child {
            child = candidate.next_element_sibling();
            let tag = candidate.local_name_string();
            if !matches!(
                tag.as_str(),
                "feDistantLight" | "fePointLight" | "feSpotLight"
            ) {
                continue;
            }
            if let Some(reason) = override_skips.get(&candidate.node_id()) {
                return Err(CompileError::UnsupportedFilter(format!(
                    "the <{tag}> authored state is overridden at document load: {reason}"
                )));
            }
            let light = match tag.as_str() {
                "feDistantLight" => {
                    let radians = |degrees: f32| degrees * (std::f32::consts::PI / 180.0);
                    let azimuth = radians(lighting_number(candidate, "azimuth", 0.0));
                    let elevation = radians(lighting_number(candidate, "elevation", 0.0));
                    FilterLightSource::Distant {
                        direction: [
                            azimuth.cos() * elevation.cos(),
                            azimuth.sin() * elevation.cos(),
                            elevation.sin(),
                        ],
                    }
                }
                "fePointLight" => FilterLightSource::Point {
                    location: lighting_point(candidate, primitive_units, target_box, "x", "y", "z"),
                },
                "feSpotLight" => {
                    let limiting_cone_angle = lighting_number(candidate, "limitingConeAngle", 0.0);
                    FilterLightSource::Spot {
                        location: lighting_point(
                            candidate,
                            primitive_units,
                            target_box,
                            "x",
                            "y",
                            "z",
                        ),
                        target: lighting_point(
                            candidate,
                            primitive_units,
                            target_box,
                            "pointsAtX",
                            "pointsAtY",
                            "pointsAtZ",
                        ),
                        falloff_exponent: lighting_number(candidate, "specularExponent", 1.0)
                            .clamp(1.0, 128.0),
                        cutoff_angle: if limiting_cone_angle == 0.0
                            || !(-90.0..=90.0).contains(&limiting_cone_angle)
                        {
                            90.0
                        } else {
                            limiting_cone_angle
                        },
                    }
                }
                _ => unreachable!("recognized light tag"),
            };
            let finite = match light {
                FilterLightSource::Distant { direction } => {
                    direction.into_iter().all(f32::is_finite)
                }
                FilterLightSource::Point { location } => location.into_iter().all(f32::is_finite),
                FilterLightSource::Spot {
                    location,
                    target,
                    falloff_exponent,
                    cutoff_angle,
                } => {
                    location.into_iter().all(f32::is_finite)
                        && target.into_iter().all(f32::is_finite)
                        && falloff_exponent.is_finite()
                        && cutoff_angle.is_finite()
                }
            };
            if !finite {
                // Chromium's native lighting builder contributes transparent
                // black when a finite authored number overflows during
                // object-box point resolution. State that image explicitly;
                // never let a backend construction failure become an
                // unfiltered fallback.
                return Ok(None);
            }
            return Ok(Some(light));
        }
        Ok(None)
    }

    fn composite_operator(element: HtmlElement<'_>) -> FilterComposite {
        match get_attr(element, "operator")
            .as_deref()
            .map(trim_svg_whitespace)
        {
            Some("in") => FilterComposite::In,
            Some("out") => FilterComposite::Out,
            Some("atop") => FilterComposite::Atop,
            Some("xor") => FilterComposite::Xor,
            Some("lighter") => FilterComposite::Lighter,
            Some("arithmetic") => FilterComposite::Arithmetic {
                k1: svg_number(element, "k1", 0.0),
                k2: svg_number(element, "k2", 0.0),
                k3: svg_number(element, "k3", 0.0),
                k4: svg_number(element, "k4", 0.0),
            },
            // Missing, invalid, and wrong-case enumeration values use `over`.
            _ => FilterComposite::Over,
        }
    }

    fn blend_mode(element: HtmlElement<'_>) -> FilterBlend {
        match get_attr(element, "mode").as_deref() {
            Some("multiply") => FilterBlend::Multiply,
            Some("screen") => FilterBlend::Screen,
            Some("overlay") => FilterBlend::Overlay,
            Some("darken") => FilterBlend::Darken,
            Some("lighten") => FilterBlend::Lighten,
            Some("color-dodge") => FilterBlend::ColorDodge,
            Some("color-burn") => FilterBlend::ColorBurn,
            Some("hard-light") => FilterBlend::HardLight,
            Some("soft-light") => FilterBlend::SoftLight,
            Some("difference") => FilterBlend::Difference,
            Some("exclusion") => FilterBlend::Exclusion,
            Some("hue") => FilterBlend::Hue,
            Some("saturation") => FilterBlend::Saturation,
            Some("color") => FilterBlend::Color,
            Some("luminosity") => FilterBlend::Luminosity,
            // Chromium's SVG enumeration is case-sensitive and does not trim.
            // Missing, empty, invalid, CSS-wide, and draft-only spellings all
            // retain the initial normal member.
            _ => FilterBlend::Normal,
        }
    }

    fn morphology_operator(element: HtmlElement<'_>) -> FilterMorphology {
        match get_attr(element, "operator").as_deref() {
            Some("dilate") => FilterMorphology::Dilate,
            // Chromium's SVG enumeration is case-sensitive and does not trim.
            // Missing, empty, invalid, and CSS-wide spellings retain erode.
            _ => FilterMorphology::Erode,
        }
    }

    /// Blink's complete SVG number-optional-number grammar for morphology.
    /// One member duplicates across both axes; every other count or lexical
    /// failure selects the initial zero pair. Blink then clamps each member
    /// independently, so one non-positive axis still leaves the other active.
    fn morphology_radius(element: HtmlElement<'_>) -> (f32, f32) {
        let values = get_attr(element, "radius")
            .as_deref()
            .and_then(crate::svg_number_list::parse);
        match values.as_deref() {
            Some([radius]) => {
                let radius = radius.max(0.0);
                (radius, radius)
            }
            Some([radius_x, radius_y]) => (radius_x.max(0.0), radius_y.max(0.0)),
            _ => (0.0, 0.0),
        }
    }

    fn turbulence_kind(element: HtmlElement<'_>) -> FilterTurbulenceKind {
        match get_attr(element, "type").as_deref() {
            Some("fractalNoise") => FilterTurbulenceKind::FractalNoise,
            // SVG enumerations are case-sensitive and do not trim authored
            // text. Missing and every invalid spelling retain turbulence.
            _ => FilterTurbulenceKind::Turbulence,
        }
    }

    /// Complete SVG number-optional-number grammar for `baseFrequency`.
    /// Invalid lists select the initial pair; one member duplicates; one
    /// negative member makes the whole pair unsupported and therefore initial.
    fn turbulence_base_frequency(element: HtmlElement<'_>) -> (f32, f32) {
        let values = get_attr(element, "baseFrequency")
            .as_deref()
            .and_then(crate::svg_number_list::parse);
        let pair = match values.as_deref() {
            Some([value]) => (*value, *value),
            Some([x, y]) => (*x, *y),
            _ => (0.0, 0.0),
        };
        if pair.0 < 0.0 || pair.1 < 0.0 {
            (0.0, 0.0)
        } else {
            pair
        }
    }

    /// A resolved non-negative octave count capped to Blink's eight-bit-output
    /// ceiling. `None` is the measured negative-count transparent result;
    /// zero still reaches the formula (and fractal noise therefore yields its
    /// neutral half sample).
    fn turbulence_num_octaves(element: HtmlElement<'_>) -> Option<u8> {
        let parsed = get_attr(element, "numOctaves")
            .as_deref()
            .map(trim_svg_whitespace)
            .and_then(|raw| raw.parse::<i32>().ok())
            .unwrap_or(1);
        (parsed >= 0).then(|| parsed.min(9) as u8)
    }

    /// One SVG number through the shared ordered evaluator. A lone trailing
    /// comma is accepted by Blink; every other residual token selects initial.
    fn resolved_svg_number(element: HtmlElement<'_>, name: &str, initial: f32) -> f32 {
        let Some(raw) = get_attr(element, name) else {
            return initial;
        };
        match crate::svg_number_list::parse(&raw).as_deref() {
            Some([value]) => *value,
            _ => initial,
        }
    }

    fn turbulence_stitches(element: HtmlElement<'_>) -> bool {
        matches!(get_attr(element, "stitchTiles").as_deref(), Some("stitch"))
    }

    fn displacement_channel(element: HtmlElement<'_>, name: &str) -> FilterDisplacementChannel {
        match get_attr(element, name).as_deref() {
            Some("R") => FilterDisplacementChannel::Red,
            Some("G") => FilterDisplacementChannel::Green,
            Some("B") => FilterDisplacementChannel::Blue,
            // Missing and every invalid, padded, or wrong-case spelling
            // retain the initial alpha selector.
            _ => FilterDisplacementChannel::Alpha,
        }
    }

    /// Blink's `order` wrapper parses one or two SVG numbers and truncates
    /// each toward zero. Missing, empty, and lexical failures retain the
    /// initial 3-by-3 order; a parsed non-positive member is an invalid
    /// convolution and therefore resolves to transparent black.
    fn convolve_order(element: HtmlElement<'_>) -> Option<(u16, u16)> {
        let values = get_attr(element, "order")
            .filter(|raw| !trim_svg_whitespace(raw).is_empty())
            .as_deref()
            .and_then(crate::svg_number_list::parse);
        let (x, y) = match values.as_deref() {
            None => (3.0, 3.0),
            Some([value]) => (*value, *value),
            Some([x, y]) => (*x, *y),
            _ => (3.0, 3.0),
        };
        let x = x.trunc();
        let y = y.trunc();
        if x <= 0.0 || y <= 0.0 || x > u16::MAX as f32 || y > u16::MAX as f32 {
            return None;
        }
        Some((x as u16, y as u16))
    }

    /// One complete SVG integer field. Unlike `order`, target coordinates use
    /// the integer lexical grammar: fractions and exponents are invalid and
    /// reset an authored field to zero in Blink.
    fn convolve_target(element: HtmlElement<'_>, name: &str, default: u16) -> Option<u16> {
        let Some(raw) = get_attr(element, name) else {
            return Some(default);
        };
        let bytes = trim_svg_whitespace(&raw).as_bytes();
        let (negative, digits) = match bytes.first() {
            Some(b'+') => (false, &bytes[1..]),
            Some(b'-') => (true, &bytes[1..]),
            _ => (false, bytes),
        };
        let parsed = if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            0_i64
        } else {
            let magnitude = std::str::from_utf8(digits)
                .ok()
                .and_then(|digits| digits.parse::<i64>().ok());
            let signed = magnitude.and_then(|magnitude| {
                if negative {
                    magnitude.checked_neg()
                } else {
                    Some(magnitude)
                }
            });
            // Overflowing the SVG integer storage is a lexical failure and
            // retains the animated property's initial zero.
            signed
                .filter(|value| i32::try_from(*value).is_ok())
                .unwrap_or(0)
        };
        if parsed < 0 || parsed > i64::from(u16::MAX) {
            return None;
        }
        Some(parsed as u16)
    }

    /// Resolve one complete `<feConvolveMatrix>` operation. `None` is
    /// Chromium's transparent-black error image, not a compiler refusal.
    fn convolve_matrix(element: HtmlElement<'_>) -> Result<Option<FilterPrimitive>, CompileError> {
        let Some((order_x, order_y)) = convolve_order(element) else {
            return Ok(None);
        };
        let Some(area) = usize::from(order_x).checked_mul(usize::from(order_y)) else {
            return Ok(None);
        };
        // Chromium 149's Skia construction returns transparent black above
        // this bound. Resolve it before allocating or entering the painter.
        if area > MAX_FILTER_CONVOLVE_KERNEL_VALUES {
            return Ok(None);
        }

        let Some(mut kernel) = get_attr(element, "kernelMatrix")
            .as_deref()
            .and_then(crate::svg_number_list::parse)
            .filter(|kernel| kernel.len() == area)
        else {
            return Ok(None);
        };

        let divisor = match get_attr(element, "divisor") {
            None => 0.0,
            Some(raw) if raw.is_empty() => 0.0,
            Some(raw) => match crate::svg_number_list::parse(&raw).as_deref() {
                Some([value]) => *value,
                // A present, non-empty malformed divisor retains the SVG
                // animated-number initial value 1 rather than becoming
                // unspecified.
                _ => 1.0,
            },
        };
        let divisor = if divisor == 0.0 {
            let sum = kernel
                .iter()
                .copied()
                .fold(0.0_f32, |sum, value| sum + value);
            if sum == 0.0 { 1.0 } else { sum }
        } else {
            divisor
        };
        let gain = 1.0 / divisor;
        let bias = get_attr(element, "bias")
            .as_deref()
            .and_then(crate::svg_number_list::parse)
            .and_then(|values| match values.as_slice() {
                [value] => Some(*value),
                _ => None,
            })
            .unwrap_or(0.0);
        if !gain.is_finite() || !bias.is_finite() {
            return Err(CompileError::UnsupportedFilter(
                "feConvolveMatrix divisor or bias crosses the finite native-convolution arithmetic boundary"
                    .to_string(),
            ));
        }

        let Some(target_x) = convolve_target(element, "targetX", order_x / 2) else {
            return Ok(None);
        };
        let Some(target_y) = convolve_target(element, "targetY", order_y / 2) else {
            return Ok(None);
        };
        if target_x >= order_x || target_y >= order_y {
            return Ok(None);
        }

        // SVG defines a convolution rather than correlation. Blink rotates
        // the authored matrix once before handing the resolved operation to
        // its image-filter backend.
        kernel.reverse();
        Ok(Some(FilterPrimitive::ConvolveMatrix {
            order_x,
            order_y,
            kernel: kernel.into(),
            gain,
            bias,
            target_x,
            target_y,
            edge_mode: match get_attr(element, "edgeMode").as_deref() {
                Some("wrap") => FilterConvolveEdgeMode::Wrap,
                Some("none") => FilterConvolveEdgeMode::None,
                // Missing, invalid, wrong-case, whitespace-padded, and
                // CSS-wide spellings retain the initial duplicate member.
                _ => FilterConvolveEdgeMode::Duplicate,
            },
            preserve_alpha: get_attr(element, "preserveAlpha").as_deref() == Some("true"),
        }))
    }

    enum ComponentTransferFunction {
        Identity,
        Table(Vec<f32>),
        Discrete(Vec<f32>),
        Linear {
            slope: f32,
            intercept: f32,
        },
        Gamma {
            amplitude: f32,
            exponent: f32,
            offset: f32,
        },
    }

    /// One SVG `<number>` field through Blink's ordered number evaluation.
    /// The same complete-list parser also preserves the measured lone trailing
    /// comma while rejecting every form that leaves a second member.
    fn component_transfer_number(element: HtmlElement<'_>, name: &str, initial: f32) -> f32 {
        let Some(raw) = get_attr(element, name) else {
            return initial;
        };
        match crate::svg_number_list::parse(&raw).as_deref() {
            Some([value]) => *value,
            _ => initial,
        }
    }

    fn component_transfer_function(element: HtmlElement<'_>) -> ComponentTransferFunction {
        match get_attr(element, "type").as_deref() {
            Some("table") => ComponentTransferFunction::Table(
                get_attr(element, "tableValues")
                    .as_deref()
                    .and_then(crate::svg_number_list::parse)
                    .unwrap_or_default(),
            ),
            Some("discrete") => ComponentTransferFunction::Discrete(
                get_attr(element, "tableValues")
                    .as_deref()
                    .and_then(crate::svg_number_list::parse)
                    .unwrap_or_default(),
            ),
            Some("linear") => ComponentTransferFunction::Linear {
                slope: component_transfer_number(element, "slope", 1.0),
                intercept: component_transfer_number(element, "intercept", 0.0),
            },
            Some("gamma") => ComponentTransferFunction::Gamma {
                amplitude: component_transfer_number(element, "amplitude", 1.0),
                exponent: component_transfer_number(element, "exponent", 1.0),
                offset: component_transfer_number(element, "offset", 0.0),
            },
            // Missing, empty, invalid, wrong-case, and whitespace-padded enum
            // values all select the initial identity member in Blink.
            _ => ComponentTransferFunction::Identity,
        }
    }

    fn component_transfer_byte(value: f64) -> u8 {
        if value.is_nan() {
            return 0;
        }
        value.clamp(0.0, 255.0) as u8
    }

    fn component_transfer_table(function: ComponentTransferFunction) -> [u8; 256] {
        let mut table = std::array::from_fn(|index| index as u8);
        match function {
            ComponentTransferFunction::Identity => {}
            ComponentTransferFunction::Table(values) if values.is_empty() => {}
            ComponentTransferFunction::Table(values) => {
                let last = values.len() - 1;
                for (index, byte) in table.iter_mut().enumerate() {
                    let c = index as f64 / 255.0;
                    let position = c * last as f64;
                    let lower = position as usize;
                    let v1 = f64::from(values[lower]);
                    let v2 = f64::from(values[(lower + 1).min(last)]);
                    *byte = component_transfer_byte(
                        255.0 * (v1 + (position - lower as f64) * (v2 - v1)),
                    );
                }
            }
            ComponentTransferFunction::Discrete(values) if values.is_empty() => {}
            ComponentTransferFunction::Discrete(values) => {
                let last = values.len() - 1;
                for (index, byte) in table.iter_mut().enumerate() {
                    let member = ((index * values.len()) as f64 / 255.0) as usize;
                    *byte = component_transfer_byte(255.0 * f64::from(values[member.min(last)]));
                }
            }
            ComponentTransferFunction::Linear { slope, intercept } => {
                for (index, byte) in table.iter_mut().enumerate() {
                    // Both products and their sum are float expressions in
                    // pinned Blink before the result promotes to double for
                    // clamping. Retaining these three f32 roundings is
                    // observable for negative intercepts.
                    let scaled = slope * index as f32;
                    let translated = 255.0_f32 * intercept;
                    *byte = component_transfer_byte(f64::from(scaled + translated));
                }
            }
            ComponentTransferFunction::Gamma {
                amplitude,
                exponent,
                offset,
            } => {
                let exponent = f64::from(exponent);
                for (index, byte) in table.iter_mut().enumerate() {
                    let c = index as f64 / 255.0;
                    *byte = component_transfer_byte(
                        255.0 * (f64::from(amplitude) * c.powf(exponent) + f64::from(offset)),
                    );
                }
            }
        }
        table
    }

    fn component_transfer(
        primitive: HtmlElement<'_>,
        override_skips: &HashMap<NodeId, String>,
    ) -> Result<FilterChannelTables, CompileError> {
        let mut functions: [ComponentTransferFunction; 4] =
            std::array::from_fn(|_| ComponentTransferFunction::Identity);
        let mut child = primitive.first_element_child();
        while let Some(candidate) = child {
            child = candidate.next_element_sibling();
            let channel = match candidate.local_name_string().as_str() {
                "feFuncR" => 0,
                "feFuncG" => 1,
                "feFuncB" => 2,
                "feFuncA" => 3,
                _ => continue,
            };
            if let Some(reason) = override_skips.get(&candidate.node_id()) {
                return Err(CompileError::UnsupportedFilter(format!(
                    "the <{}> authored state is overridden at document load: {reason}",
                    candidate.local_name_string()
                )));
            }
            // Blink walks direct children in source order; a later function
            // for the same channel replaces the earlier one.
            functions[channel] = component_transfer_function(candidate);
        }
        let [red, green, blue, alpha] = functions.map(component_transfer_table);
        Ok(FilterChannelTables::new(red, green, blue, alpha))
    }

    const IDENTITY_COLOR_MATRIX: [f32; 20] = [
        1.0, 0.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 0.0,
    ];

    fn color_matrix(element: HtmlElement<'_>) -> Result<[f32; 20], CompileError> {
        let kind = get_attr(element, "type");
        let kind = kind.as_deref().unwrap_or("matrix");
        let values = || {
            get_attr(element, "values")
                .as_deref()
                .and_then(crate::svg_number_list::parse)
                .unwrap_or_default()
        };

        let matrix = match kind {
            "saturate" => match values().as_slice() {
                [s] => saturate_matrix(*s),
                _ => IDENTITY_COLOR_MATRIX,
            },
            "hueRotate" => match values().as_slice() {
                [hue] => hue_rotate_matrix(*hue),
                _ => IDENTITY_COLOR_MATRIX,
            },
            "luminanceToAlpha" => luminance_to_alpha_matrix(),
            // Missing, invalid, wrong-case, and whitespace-padded enum values
            // all resolve through the initial matrix member in Blink.
            _ => match values().as_slice() {
                values @ [_, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _] => {
                    values.try_into().expect("twenty values matched")
                }
                _ => IDENTITY_COLOR_MATRIX,
            },
        };
        if !matrix.into_iter().all(f32::is_finite) {
            return Err(CompileError::UnsupportedFilter(
                "feColorMatrix resolves a non-finite coefficient".to_string(),
            ));
        }
        Ok(matrix)
    }

    fn saturate_matrix(s: f32) -> [f32; 20] {
        [
            0.213 + 0.787 * s,
            0.715 - 0.715 * s,
            0.072 - 0.072 * s,
            0.0,
            0.0,
            0.213 - 0.213 * s,
            0.715 + 0.285 * s,
            0.072 - 0.072 * s,
            0.0,
            0.0,
            0.213 - 0.213 * s,
            0.715 - 0.715 * s,
            0.072 + 0.928 * s,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
        ]
    }

    fn hue_rotate_matrix(hue: f32) -> [f32; 20] {
        // Blink's float overload computes this multiplication before `cosf`
        // and `sinf`. Do not reduce the authored angle modulo a full turn:
        // the argument-reduction result is visibly different at large values.
        let radians = hue * (std::f32::consts::PI / 180.0);
        let cos = radians.cos();
        let sin = radians.sin();
        [
            0.213 + cos * 0.787 - sin * 0.213,
            0.715 - cos * 0.715 - sin * 0.715,
            0.072 - cos * 0.072 + sin * 0.928,
            0.0,
            0.0,
            0.213 - cos * 0.213 + sin * 0.143,
            0.715 + cos * 0.285 + sin * 0.140,
            0.072 - cos * 0.072 - sin * 0.283,
            0.0,
            0.0,
            0.213 - cos * 0.213 - sin * 0.787,
            0.715 - cos * 0.715 + sin * 0.715,
            0.072 + cos * 0.928 + sin * 0.072,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
        ]
    }

    fn luminance_to_alpha_matrix() -> [f32; 20] {
        [
            0.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 0.0, 0.0, 0.0, //
            0.2125, 0.7154, 0.0721, 0.0, 0.0,
        ]
    }

    fn builtin_input(name: &str) -> bool {
        matches!(
            name,
            "SourceGraphic"
                | "SourceAlpha"
                | "BackgroundImage"
                | "BackgroundAlpha"
                | "FillPaint"
                | "StrokePaint"
        )
    }

    fn resolve_input(
        element: HtmlElement<'_>,
        attribute: &str,
        previous: Option<usize>,
        names: &HashMap<String, usize>,
    ) -> FilterInput {
        let fallback = || {
            previous
                .map(FilterInput::Node)
                .unwrap_or(FilterInput::Source)
        };
        let Some(raw) = get_attr(element, attribute) else {
            return fallback();
        };
        let value = trim_svg_whitespace(&raw);
        match value {
            "SourceGraphic" => FilterInput::Source,
            "SourceAlpha" => FilterInput::SourceAlpha,
            // Chromium's SVG paint path does not supply these optional
            // builtins; unknown inputs fall back to the previous result (or
            // SourceGraphic for the first primitive).
            "BackgroundImage" | "BackgroundAlpha" | "FillPaint" | "StrokePaint" => fallback(),
            name => names
                .get(name)
                .copied()
                .map(FilterInput::Node)
                .unwrap_or_else(fallback),
        }
    }

    fn union_rect(a: Rectangle, b: Rectangle) -> Rectangle {
        let x0 = a.x.min(b.x);
        let y0 = a.y.min(b.y);
        let x1 = (a.x + a.width).max(b.x + b.width);
        let y1 = (a.y + a.height).max(b.y + b.height);
        Rectangle::from_xywh(x0, y0, x1 - x0, y1 - y0)
    }

    /// Filter Effects' default primitive subregion: source and source-alpha
    /// collapse it to the filter region; otherwise it is the union of the
    /// referenced earlier results. A zero-input source likewise starts at the
    /// filter region.
    fn default_primitive_region(
        inputs: &[FilterInput],
        nodes: &[FilterNode],
        filter_region: Rectangle,
    ) -> Rectangle {
        if inputs.is_empty()
            || inputs
                .iter()
                .any(|input| matches!(input, FilterInput::Source | FilterInput::SourceAlpha))
        {
            return filter_region;
        }
        inputs
            .iter()
            .filter_map(|input| match input {
                FilterInput::Node(index) => nodes.get(*index).map(FilterNode::region),
                FilterInput::Source | FilterInput::SourceAlpha => None,
            })
            .reduce(union_rect)
            .unwrap_or(filter_region)
    }

    fn record_result(element: HtmlElement<'_>, index: usize, names: &mut HashMap<String, usize>) {
        let Some(raw) = get_attr(element, "result") else {
            return;
        };
        let name = trim_svg_whitespace(&raw);
        // Builtin names are reserved and never enter Blink's named-result
        // table. Empty names likewise name no result.
        if !name.is_empty() && !builtin_input(name) {
            names.insert(name.to_string(), index);
        }
    }

    /// Chromium and this pinned backend agree at effective sigma 0.25 and 2,
    /// while sampled values from 0.5 through 1.875 diverge. Keep the open
    /// interval conservative until the backend generations converge.
    fn blur_crosses_small_kernel_boundary(sigma: f32, frame_scale: f32) -> bool {
        let effective = sigma * frame_scale;
        effective > 0.25 && effective < 2.0
    }

    /// Offset is stated in the filter's operation space, then carried through
    /// the target's linear map. Translation cancels for a displacement.
    fn mapped_offset(target_to_frame: AffineTransform, dx: f32, dy: f32) -> (f32, f32) {
        let [[a, c, _], [b, d, _]] = target_to_frame.matrix;
        (a * dx + c * dy, b * dx + d * dy)
    }

    /// The two sampled backend generations agree for translations, exact
    /// quarter turns, and integer axis scales. Fractional axis maps and
    /// non-quarter rotations cross native-shadow raster boundaries even when
    /// their mapped offsets and sigmas are integral.
    fn native_shadow_mapping_is_admitted(target_to_frame: AffineTransform) -> bool {
        let [[a, c, _], [b, d, _]] = target_to_frame.matrix;
        let integer = |value: f32| value.is_finite() && value.fract() == 0.0;
        let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        axis_or_quarter_turn && [a, b, c, d].into_iter().all(integer)
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum EffectiveSourcePaint {
        None,
        OpaqueSolid,
        TranslucentSolid,
        Pattern,
        OtherServer,
        Unresolved,
    }

    /// Classify the paint that actually reaches one source-image channel.
    /// Looking only at the target's authored `SVGPaintKind` is insufficient:
    /// `context-fill` / `context-stroke` may select a gradient or pattern from
    /// an enclosing `<use>`. The filter precision patrols must see that
    /// eventual server before any pixels are admitted.
    fn effective_source_paint<'d>(
        element: HtmlElement<'d>,
        property: PaintProperty,
        servers: &PaintServers<'d>,
        paint_contexts: &[PaintContext<'d>],
    ) -> Result<EffectiveSourcePaint, CompileError> {
        let selected = match select_paint(element, property, paint_contexts) {
            Ok(Some(selected)) => selected,
            Ok(None) => return Ok(EffectiveSourcePaint::None),
            // The ordinary paint compiler owns the stable diagnostic for an
            // invalid context relation. Do not replace it with a speculative
            // filter-profile diagnosis merely because filtering runs first.
            Err(_) => return Ok(EffectiveSourcePaint::Unresolved),
        };
        match &selected.value.kind {
            SVGPaintKind::None => Ok(EffectiveSourcePaint::None),
            SVGPaintKind::Color(color) => {
                let data = selected
                    .owner
                    .borrow_data()
                    .ok_or(CompileError::MissingComputedStyle)?;
                if data.styles.primary().resolve_color(color).alpha == 1.0 {
                    Ok(EffectiveSourcePaint::OpaqueSolid)
                } else {
                    Ok(EffectiveSourcePaint::TranslucentSolid)
                }
            }
            SVGPaintKind::PaintServer(url) => {
                let Some(resolved_url) = url.url() else {
                    return Ok(EffectiveSourcePaint::OtherServer);
                };
                let Some(fragment) = crate::svg_paint_server::same_document_fragment(resolved_url)
                else {
                    return Ok(EffectiveSourcePaint::OtherServer);
                };
                Ok(match crate::svg_paint_server::classify(servers, fragment) {
                    Ok(ClassifiedServer::Pattern(_)) => EffectiveSourcePaint::Pattern,
                    Ok(ClassifiedServer::Invalid | ClassifiedServer::Gradient) | Err(_) => {
                        EffectiveSourcePaint::OtherServer
                    }
                })
            }
            SVGPaintKind::ContextFill | SVGPaintKind::ContextStroke => {
                unreachable!("select_paint removes every context relation")
            }
        }
    }

    /// Whether one element contributes fill/stroke channels to a filter's
    /// source image. Containers are traversed but never classified as paint.
    fn source_paint_leaf(element: HtmlElement<'_>) -> bool {
        matches!(
            element.local_name_string().as_str(),
            "rect" | "circle" | "ellipse" | "path" | "line" | "polygon" | "polyline" | "text"
        )
    }

    /// A nested `<use>` establishes a new context owner for its cloned
    /// descendants. Filter source-profile walks do not need its geometry map,
    /// only the owner ordering used by `select_paint`.
    fn descendant_paint_contexts<'d>(
        element: HtmlElement<'d>,
        paint_contexts: &[PaintContext<'d>],
    ) -> Vec<PaintContext<'d>> {
        let mut contexts = paint_contexts.to_vec();
        if element.local_name_string() == "use" {
            contexts.push(PaintContext {
                element,
                reference_box: None,
                to_frame: AffineTransform::identity(),
            });
        }
        contexts
    }

    /// Add one source element's children to the iterative profile walk while
    /// carrying any context owner established by the parent.
    fn push_source_children<'d>(
        element: HtmlElement<'d>,
        paint_contexts: &[PaintContext<'d>],
        stack: &mut Vec<(HtmlElement<'d>, Vec<PaintContext<'d>>, bool)>,
    ) {
        let child_contexts = descendant_paint_contexts(element, paint_contexts);
        let mut child = element.first_element_child();
        while let Some(next) = child {
            stack.push((next, child_contexts.clone(), false));
            child = next.next_element_sibling();
        }
    }

    /// P2 proves filtered pattern source images only for one direct,
    /// sharp-cornered `<rect>` channel. Chromium/n0 probes found separate
    /// picture-shader coverage splits on cubic paths (color matrix, component
    /// transfer, offset, and merge) and rounded rectangles (blur, morphology,
    /// and drop shadow). Keep that operation-independent source profile here
    /// so a newly admitted primitive cannot silently bypass the same raster
    /// boundary.
    fn has_non_animation_element_child(element: HtmlElement<'_>) -> bool {
        let mut child = element.first_element_child();
        while let Some(candidate) = child {
            if !crate::svg_animation::is_animation_element(&candidate.local_name_string()) {
                return true;
            }
            child = candidate.next_element_sibling();
        }
        false
    }

    fn filter_source_crosses_pattern_profile_boundary<'d>(
        target: HtmlElement<'d>,
        servers: &PaintServers<'d>,
        paint_contexts: &[PaintContext<'d>],
    ) -> Result<bool, CompileError> {
        let mut stack = vec![(target, paint_contexts.to_vec(), true)];
        while let Some((element, contexts, is_target)) = stack.pop() {
            if source_paint_leaf(element) {
                let fill =
                    effective_source_paint(element, PaintProperty::Fill, servers, &contexts)?;
                let stroke =
                    effective_source_paint(element, PaintProperty::Stroke, servers, &contexts)?;
                let pattern_property = match (fill, stroke) {
                    (EffectiveSourcePaint::Pattern, EffectiveSourcePaint::None) => {
                        Some(PaintProperty::Fill)
                    }
                    (EffectiveSourcePaint::None, EffectiveSourcePaint::Pattern) => {
                        Some(PaintProperty::Stroke)
                    }
                    (EffectiveSourcePaint::Pattern, _) | (_, EffectiveSourcePaint::Pattern) => {
                        return Ok(true);
                    }
                    _ => None,
                };
                if let Some(pattern_property) = pattern_property {
                    if !is_target
                        || element.local_name_string() != "rect"
                        || has_non_animation_element_child(element)
                        || get_attr(element, "rx").is_some()
                        || get_attr(element, "ry").is_some()
                    {
                        return Ok(true);
                    }
                    if matches!(pattern_property, PaintProperty::Stroke) {
                        let data = element
                            .borrow_data()
                            .ok_or(CompileError::MissingComputedStyle)?;
                        let style = data.styles.primary();
                        if !matches!(
                            style.clone_stroke_dasharray(),
                            SVGStrokeDashArray::Values(values) if values.is_empty()
                        ) || style.clone_stroke_linecap() != StyloLinecap::Butt
                            || style.clone_stroke_linejoin() != StyloLinejoin::Miter
                            || style.clone_stroke_miterlimit().0 != 4.0
                        {
                            return Ok(true);
                        }
                    }
                }
            }
            push_source_children(element, &contexts, &mut stack);
        }
        Ok(false)
    }

    fn source_subtree_crosses_native_shadow_boundary<'d>(
        target: HtmlElement<'d>,
        servers: &PaintServers<'d>,
        paint_contexts: &[PaintContext<'d>],
    ) -> Result<bool, CompileError> {
        let mut stack = vec![(target, paint_contexts.to_vec(), true)];
        while let Some((element, contexts, is_target)) = stack.pop() {
            if source_paint_leaf(element) {
                for property in [PaintProperty::Fill, PaintProperty::Stroke] {
                    if matches!(
                        effective_source_paint(element, property, servers, &contexts)?,
                        EffectiveSourcePaint::OtherServer
                    ) {
                        return Ok(true);
                    }
                }
            }
            if !is_target {
                let data = element
                    .borrow_data()
                    .ok_or(CompileError::MissingComputedStyle)?;
                if data.styles.primary().clone_opacity().clamp(0.0, 1.0) != 1.0 {
                    return Ok(true);
                }
            }
            push_source_children(element, &contexts, &mut stack);
        }
        Ok(false)
    }

    /// The pinned Chromium/backend pair agrees for a source-derived color
    /// matrix when its isolated source is one opaque solid fill on one direct
    /// geometry target, or for the separately measured direct sharp-rect
    /// pattern profile. Curved strokes, non-pattern paint servers, authored
    /// solid translucency, descendant compositing, and multi-draw groups cross
    /// independently measured source-layer precision boundaries.
    fn color_matrix_source_is_admitted<'d>(
        target: HtmlElement<'d>,
        servers: &PaintServers<'d>,
        paint_contexts: &[PaintContext<'d>],
    ) -> Result<bool, CompileError> {
        if !matches!(
            target.local_name_string().as_str(),
            "rect" | "circle" | "ellipse" | "path" | "polygon" | "polyline"
        ) || has_non_animation_element_child(target)
        {
            return Ok(false);
        }

        let data = target
            .borrow_data()
            .ok_or(CompileError::MissingComputedStyle)?;
        let style: &ComputedValues = data.styles.primary();
        let fill_opacity = match style.clone_fill_opacity() {
            SVGOpacity::Opacity(value) => value,
            _ => return Ok(false),
        };
        let _stroke_opacity = match style.clone_stroke_opacity() {
            SVGOpacity::Opacity(value) => value,
            _ => return Ok(false),
        };
        drop(data);
        let fill = effective_source_paint(target, PaintProperty::Fill, servers, paint_contexts)?;
        let stroke =
            effective_source_paint(target, PaintProperty::Stroke, servers, paint_contexts)?;
        let opaque_solid = fill_opacity == 1.0
            && fill == EffectiveSourcePaint::OpaqueSolid
            && stroke == EffectiveSourcePaint::None;
        let measured_pattern_rect = target.local_name_string() == "rect"
            && get_attr(target, "rx").is_none()
            && get_attr(target, "ry").is_none()
            && matches!(
                (fill, stroke),
                (EffectiveSourcePaint::Pattern, EffectiveSourcePaint::None)
                    | (EffectiveSourcePaint::None, EffectiveSourcePaint::Pattern)
            );
        // The typed matches above retain the established refusal for an
        // unrepresentable opacity value. P2's matrix admits the complete
        // resolved numeric fill/stroke paint-opacity range on this route.
        Ok(opaque_solid || measured_pattern_rect)
    }

    /// Axis-aligned maps and exact quarter turns are exact across the sampled
    /// color-matrix grammar. General rotations and shears expose a separate
    /// anti-aliased source-raster precision split.
    fn color_matrix_mapping_is_admitted(target_to_frame: AffineTransform) -> bool {
        let [[a, c, _], [b, d, _]] = target_to_frame.matrix;
        let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        axis_or_quarter_turn && [a, b, c, d].into_iter().all(f32::is_finite)
    }

    fn filter_source_has_non_pattern_paint_server<'d>(
        target: HtmlElement<'d>,
        servers: &PaintServers<'d>,
        paint_contexts: &[PaintContext<'d>],
    ) -> Result<bool, CompileError> {
        let mut stack = vec![(target, paint_contexts.to_vec(), true)];
        while let Some((element, contexts, _)) = stack.pop() {
            if source_paint_leaf(element) {
                for property in [PaintProperty::Fill, PaintProperty::Stroke] {
                    if matches!(
                        effective_source_paint(element, property, servers, &contexts)?,
                        EffectiveSourcePaint::OtherServer
                    ) {
                        return Ok(true);
                    }
                }
            }
            push_source_children(element, &contexts, &mut stack);
        }
        Ok(false)
    }

    /// Active morphology amplifies the retained fill-only ellipse/circle
    /// box-world coverage boundary. Curved paths, rounded rectangles, and
    /// round strokes are independently exact; keep this patrol scoped to a
    /// contributing fill on native ellipse geometry and leave that older
    /// geometry issue to its own follow-up.
    fn morphology_source_has_filled_ellipse(target: HtmlElement<'_>) -> Result<bool, CompileError> {
        let mut stack = vec![target];
        while let Some(element) = stack.pop() {
            if matches!(element.local_name_string().as_str(), "circle" | "ellipse") {
                let data = element
                    .borrow_data()
                    .ok_or(CompileError::MissingComputedStyle)?;
                let style: &ComputedValues = data.styles.primary();
                let fill_contributes = !matches!(style.clone_fill().kind, SVGPaintKind::None)
                    && !matches!(style.clone_fill_opacity(), SVGOpacity::Opacity(value) if value == 0.0);
                if fill_contributes {
                    return Ok(true);
                }
            }
            let mut child = element.first_element_child();
            while let Some(next) = child {
                stack.push(next);
                child = next.next_element_sibling();
            }
        }
        Ok(false)
    }

    /// The pinned backend and Chromium take different byte-domain restore
    /// routes when one element owns both a geometric clip and partial opacity
    /// around any filtered descendant. Keeping those effects on separate
    /// elements establishes a distinct, exact compositing boundary.
    fn filter_crosses_same_scope_clip_opacity(
        target: HtmlElement<'_>,
    ) -> Result<bool, CompileError> {
        let mut current = Some(target);
        while let Some(element) = current {
            let data = element
                .borrow_data()
                .ok_or(CompileError::MissingComputedStyle)?;
            let opacity = data.styles.primary().clone_opacity().clamp(0.0, 1.0);
            if opacity > 0.0 && opacity < 1.0 && element_has_computed_clip_path(element)? {
                return Ok(true);
            }
            current = element.traversal_parent();
        }
        Ok(false)
    }

    /// Source-derived component transfer is exact for finite axis maps and
    /// exact quarter turns at integer translations. Fractional translation
    /// and sampled general rotations expose distinct table-source raster
    /// boundaries. Generated-only table inputs do not inherit this patrol.
    fn component_transfer_mapping_is_admitted(target_to_frame: AffineTransform) -> bool {
        let [[a, c, tx], [b, d, ty]] = target_to_frame.matrix;
        let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        axis_or_quarter_turn
            && [a, b, c, d, tx, ty].into_iter().all(f32::is_finite)
            && tx.fract() == 0.0
            && ty.fract() == 0.0
    }

    /// Axis maps and exact quarter turns reproduce Chromium for both
    /// source-derived and generated blend inputs. A general rotation changes
    /// the backend's filtered-layer sampling even when neither input reads the
    /// target, so this is a target mapping boundary rather than a source fact.
    fn blend_mapping_is_admitted(target_to_frame: AffineTransform) -> bool {
        let [[a, c, _], [b, d, _]] = target_to_frame.matrix;
        let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        axis_or_quarter_turn && [a, b, c, d].into_iter().all(f32::is_finite)
    }

    /// Morphology agrees across source-derived and generated inputs for axis
    /// maps and exact quarter turns. General rotations and shears cross the
    /// pinned backend's mapped-kernel/source-raster boundary.
    fn morphology_mapping_is_admitted(target_to_frame: AffineTransform) -> bool {
        let [[a, c, _], [b, d, _]] = target_to_frame.matrix;
        let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        axis_or_quarter_turn && [a, b, c, d].into_iter().all(f32::is_finite)
    }

    /// Procedural noise and displacement agree for axis maps and exact
    /// quarter turns. General rotations and shears cross the pinned backend's
    /// filtered-layer sampling boundary.
    fn turbulence_displacement_mapping_is_admitted(target_to_frame: AffineTransform) -> bool {
        let [[a, c, _], [b, d, _]] = target_to_frame.matrix;
        let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        axis_or_quarter_turn && [a, b, c, d].into_iter().all(f32::is_finite)
    }

    /// Native lighting agrees for translations, axis maps, reflections, and
    /// exact quarter turns. General rotations and shears change the pinned
    /// backend's mapped height-field sampling by observable channel values.
    fn diffuse_lighting_mapping_is_admitted(target_to_frame: AffineTransform) -> bool {
        let [[a, c, _], [b, d, _]] = target_to_frame.matrix;
        let axis_or_quarter_turn = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        axis_or_quarter_turn && [a, b, c, d].into_iter().all(f32::is_finite)
    }

    fn filter_crosses_clip_path(target: HtmlElement<'_>) -> Result<bool, CompileError> {
        let mut current = Some(target);
        while let Some(element) = current {
            if element_has_computed_clip_path(element)? {
                return Ok(true);
            }
            current = element.traversal_parent();
        }
        Ok(false)
    }

    /// Whether the isolated source contains authored partial alpha before the
    /// filter runs. The target's own `opacity` is deliberately excluded: SVG
    /// applies it after filtering. Descendant opacity, paint alpha, and
    /// fill/stroke opacity are source-image facts.
    fn filter_source_has_authored_translucency<'d>(
        target: HtmlElement<'d>,
        servers: &PaintServers<'d>,
        paint_contexts: &[PaintContext<'d>],
    ) -> Result<bool, CompileError> {
        let mut stack = vec![(target, paint_contexts.to_vec(), true)];
        while let Some((element, contexts, is_target)) = stack.pop() {
            let data = element
                .borrow_data()
                .ok_or(CompileError::MissingComputedStyle)?;
            let style: &ComputedValues = data.styles.primary();
            if !is_target && style.clone_opacity().clamp(0.0, 1.0) != 1.0 {
                return Ok(true);
            }

            if matches!(
                element.local_name_string().as_str(),
                "rect" | "circle" | "ellipse" | "path" | "line" | "polygon" | "polyline" | "text"
            ) {
                for (property, opacity) in [
                    (PaintProperty::Fill, style.clone_fill_opacity()),
                    (PaintProperty::Stroke, style.clone_stroke_opacity()),
                ] {
                    let SVGOpacity::Opacity(opacity) = opacity else {
                        return Ok(true);
                    };
                    match effective_source_paint(element, property, servers, &contexts)? {
                        EffectiveSourcePaint::None => {}
                        EffectiveSourcePaint::OpaqueSolid => {
                            if opacity != 1.0 {
                                return Ok(true);
                            }
                        }
                        // P2's profile matrix covers transparent tile space,
                        // source alpha inside the tile, and destination paint
                        // opacity for both fill and stroke pattern ingresses.
                        EffectiveSourcePaint::Pattern => {}
                        EffectiveSourcePaint::TranslucentSolid
                        | EffectiveSourcePaint::OtherServer
                        | EffectiveSourcePaint::Unresolved => return Ok(true),
                    }
                }
            }
            drop(data);
            push_source_children(element, &contexts, &mut stack);
        }
        Ok(false)
    }

    fn compile_graph(
        filter: HtmlElement<'_>,
        target: HtmlElement<'_>,
        primitive_units: Units,
        target_box: Rectangle,
        bases: PercentBases,
        region: Rectangle,
        target_to_frame: AffineTransform,
        override_skips: &HashMap<NodeId, String>,
        servers: &PaintServers<'_>,
        paint_contexts: &[PaintContext<'_>],
    ) -> Result<Option<FilterProgram>, CompileError> {
        let mut nodes: Vec<FilterNode> = Vec::new();
        let mut names = HashMap::new();
        let mut previous = None;
        let (frame_scale_x, frame_scale_y) = target_to_frame.get_scale();
        let mut child = filter.first_element_child();
        while let Some(element) = child {
            child = element.next_element_sibling();
            let tag = element.local_name_string();
            if let Some(reason) = override_skips.get(&element.node_id()) {
                return Err(CompileError::UnsupportedFilter(format!(
                    "the <{tag}> authored state is overridden at document load: {reason}"
                )));
            }
            let (inputs, primitive) = match tag.as_str() {
                "feGaussianBlur" => {
                    patrol_color_style(element)?;
                    let input = resolve_input(element, "in", previous, &names);
                    let (mut sigma_x, mut sigma_y) =
                        parse_std_deviation(element, "feGaussianBlur", 0.0)?;
                    if primitive_units == Units::ObjectBoundingBox {
                        sigma_x *= target_box.width;
                        sigma_y *= target_box.height;
                    }
                    if !sigma_x.is_finite() || !sigma_y.is_finite() {
                        return Err(CompileError::UnsupportedFilter(
                            "feGaussianBlur stdDeviation resolves outside the finite filter range"
                                .to_string(),
                        ));
                    }
                    if blur_crosses_small_kernel_boundary(sigma_x, frame_scale_x)
                        || blur_crosses_small_kernel_boundary(sigma_y, frame_scale_y)
                    {
                        return Err(CompileError::UnsupportedFilter(
                            "feGaussianBlur has an effective sigma in the pinned-backend small-kernel precision boundary"
                                .to_string(),
                        ));
                    }
                    (
                        vec![input],
                        FilterPrimitive::GaussianBlur { sigma_x, sigma_y },
                    )
                }
                "feOffset" => {
                    patrol_color_style(element)?;
                    let input = resolve_input(element, "in", previous, &names);
                    let mut dx = svg_number(element, "dx", 0.0);
                    let mut dy = svg_number(element, "dy", 0.0);
                    if primitive_units == Units::ObjectBoundingBox {
                        dx *= target_box.width;
                        dy *= target_box.height;
                    }
                    if !dx.is_finite() || !dy.is_finite() {
                        return Err(CompileError::UnsupportedFilter(
                            "feOffset dx/dy resolve outside the finite filter range".to_string(),
                        ));
                    }
                    (vec![input], FilterPrimitive::Offset { dx, dy })
                }
                "feFlood" => {
                    patrol_color_style(element)?;
                    patrol_flood_style(element, "feFlood")?;
                    (
                        Vec::new(),
                        FilterPrimitive::SolidColor {
                            color: flood_source(element, "feFlood")?,
                        },
                    )
                }
                "feComposite" => {
                    patrol_color_style(element)?;
                    let input = resolve_input(element, "in", previous, &names);
                    let input2 = resolve_input(element, "in2", previous, &names);
                    (
                        vec![input, input2],
                        FilterPrimitive::Composite {
                            operator: composite_operator(element),
                        },
                    )
                }
                "feBlend" => {
                    patrol_color_style(element)?;
                    let input = resolve_input(element, "in", previous, &names);
                    let input2 = resolve_input(element, "in2", previous, &names);
                    (
                        vec![input, input2],
                        FilterPrimitive::Blend {
                            mode: blend_mode(element),
                        },
                    )
                }
                "feColorMatrix" => {
                    patrol_color_style(element)?;
                    (
                        vec![resolve_input(element, "in", previous, &names)],
                        FilterPrimitive::ColorMatrix {
                            matrix: color_matrix(element)?,
                        },
                    )
                }
                "feComponentTransfer" => {
                    patrol_color_style(element)?;
                    (
                        vec![resolve_input(element, "in", previous, &names)],
                        FilterPrimitive::ComponentTransfer {
                            tables: component_transfer(element, override_skips)?,
                        },
                    )
                }
                "feMorphology" => {
                    patrol_color_style(element)?;
                    let input = resolve_input(element, "in", previous, &names);
                    let (mut radius_x, mut radius_y) = morphology_radius(element);
                    if primitive_units == Units::ObjectBoundingBox {
                        radius_x *= target_box.width;
                        radius_y *= target_box.height;
                    }
                    if !radius_x.is_finite() || !radius_y.is_finite() {
                        return Err(CompileError::UnsupportedFilter(
                            "feMorphology radius resolves outside the finite filter range"
                                .to_string(),
                        ));
                    }
                    (
                        vec![input],
                        FilterPrimitive::Morphology {
                            operator: morphology_operator(element),
                            radius_x,
                            radius_y,
                        },
                    )
                }
                "feTurbulence" => {
                    patrol_color_style(element)?;
                    let (base_frequency_x, base_frequency_y) = turbulence_base_frequency(element);
                    let primitive = match turbulence_num_octaves(element) {
                        Some(num_octaves) => FilterPrimitive::Turbulence {
                            kind: turbulence_kind(element),
                            base_frequency_x,
                            base_frequency_y,
                            num_octaves,
                            seed: resolved_svg_number(element, "seed", 0.0),
                            stitch_tiles: turbulence_stitches(element),
                        },
                        // Blink's negative octave count contributes no sample:
                        // one bounded transparent source is the complete
                        // resolved image fact. Zero remains in the formula;
                        // fractal noise produces its neutral half sample.
                        None => FilterPrimitive::SolidColor {
                            color: CGColor32F::TRANSPARENT,
                        },
                    };
                    (Vec::new(), primitive)
                }
                "feDisplacementMap" => {
                    patrol_color_style(element)?;
                    let input = resolve_input(element, "in", previous, &names);
                    let input2 = resolve_input(element, "in2", previous, &names);
                    let mut scale = resolved_svg_number(element, "scale", 0.0);
                    if primitive_units == Units::ObjectBoundingBox {
                        // Blink's native filter exposes one scalar and applies
                        // the horizontal object-box scale to both channels.
                        scale *= target_box.width;
                    }
                    if !scale.is_finite() {
                        return Err(CompileError::UnsupportedFilter(
                            "feDisplacementMap scale resolves outside the finite filter range"
                                .to_string(),
                        ));
                    }
                    (
                        vec![input, input2],
                        FilterPrimitive::DisplacementMap {
                            scale,
                            x_channel: displacement_channel(element, "xChannelSelector"),
                            y_channel: displacement_channel(element, "yChannelSelector"),
                        },
                    )
                }
                "feConvolveMatrix" => {
                    patrol_color_style(element)?;
                    match convolve_matrix(element)? {
                        Some(primitive) => (
                            vec![resolve_input(element, "in", previous, &names)],
                            primitive,
                        ),
                        None => (
                            Vec::new(),
                            FilterPrimitive::SolidColor {
                                color: CGColor32F::TRANSPARENT,
                            },
                        ),
                    }
                }
                "feDiffuseLighting" => {
                    patrol_color_style(element)?;
                    patrol_lighting_style(element, "feDiffuseLighting")?;
                    match diffuse_light_source(
                        element,
                        primitive_units,
                        target_box,
                        override_skips,
                    )? {
                        Some(light) => (
                            vec![resolve_input(element, "in", previous, &names)],
                            FilterPrimitive::DiffuseLighting {
                                surface_scale: lighting_number(element, "surfaceScale", 1.0),
                                diffuse_constant: lighting_number(element, "diffuseConstant", 1.0)
                                    .max(0.0),
                                color: lighting_color(element, "feDiffuseLighting")?,
                                light,
                            },
                        ),
                        // A lighting primitive without one recognized direct
                        // light child contributes transparent black.
                        None => (
                            Vec::new(),
                            FilterPrimitive::SolidColor {
                                color: CGColor32F::TRANSPARENT,
                            },
                        ),
                    }
                }
                "feMerge" => {
                    patrol_color_style(element)?;
                    let mut inputs = Vec::new();
                    let mut merge_child = element.first_element_child();
                    while let Some(candidate) = merge_child {
                        merge_child = candidate.next_element_sibling();
                        if candidate.local_name_string() != "feMergeNode" {
                            continue;
                        }
                        if let Some(reason) = override_skips.get(&candidate.node_id()) {
                            return Err(CompileError::UnsupportedFilter(format!(
                                "the <feMergeNode> authored state is overridden at document load: {reason}"
                            )));
                        }
                        inputs.push(resolve_input(candidate, "in", previous, &names));
                    }
                    (inputs, FilterPrimitive::Merge)
                }
                "feDropShadow" => {
                    patrol_color_style(element)?;
                    patrol_flood_style(element, "feDropShadow")?;
                    if source_subtree_crosses_native_shadow_boundary(
                        target,
                        servers,
                        paint_contexts,
                    )? {
                        return Err(CompileError::UnsupportedFilter(
                            "feDropShadow's source subtree crosses the pinned-backend native-shadow source-layer precision boundary"
                                .to_string(),
                        ));
                    }
                    if !native_shadow_mapping_is_admitted(target_to_frame) {
                        return Err(CompileError::UnsupportedFilter(
                            "feDropShadow's target mapping crosses the pinned-backend native-shadow transform precision boundary"
                                .to_string(),
                        ));
                    }
                    let input = resolve_input(element, "in", previous, &names);
                    let mut dx = svg_number(element, "dx", 2.0);
                    let mut dy = svg_number(element, "dy", 2.0);
                    let (mut sigma_x, mut sigma_y) =
                        parse_std_deviation(element, "feDropShadow", 2.0)?;
                    if primitive_units == Units::ObjectBoundingBox {
                        dx *= target_box.width;
                        dy *= target_box.height;
                        sigma_x *= target_box.width;
                        sigma_y *= target_box.height;
                    }
                    let local_parameters = [dx, dy, sigma_x, sigma_y];
                    let local_range_ok = (WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX).contains(&dx)
                        && (WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX).contains(&dy)
                        && sigma_x <= WEB_USED_LENGTH_MAX
                        && sigma_y <= WEB_USED_LENGTH_MAX;
                    let (mapped_dx, mapped_dy) = mapped_offset(target_to_frame, dx, dy);
                    let mapped_parameters = [
                        mapped_dx,
                        mapped_dy,
                        sigma_x * frame_scale_x,
                        sigma_y * frame_scale_y,
                    ];
                    let mapped_range_ok = (WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX)
                        .contains(&mapped_dx)
                        && (WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX).contains(&mapped_dy)
                        && mapped_parameters[2] <= WEB_USED_LENGTH_MAX
                        && mapped_parameters[3] <= WEB_USED_LENGTH_MAX;
                    if !local_parameters.into_iter().all(f32::is_finite)
                        || !mapped_parameters.into_iter().all(f32::is_finite)
                        || !local_range_ok
                        || !mapped_range_ok
                    {
                        return Err(CompileError::UnsupportedFilter(
                            "feDropShadow parameters cross the admitted native-shadow range"
                                .to_string(),
                        ));
                    }
                    if blur_crosses_small_kernel_boundary(sigma_x, frame_scale_x)
                        || blur_crosses_small_kernel_boundary(sigma_y, frame_scale_y)
                    {
                        return Err(CompileError::UnsupportedFilter(
                            "feDropShadow has an effective sigma in the pinned-backend small-kernel precision boundary"
                                .to_string(),
                        ));
                    }
                    let color = flood_source(element, "feDropShadow")?;
                    if inherited_color_space(element)? == FilterColorSpace::LinearRgb
                        && [color.r(), color.g(), color.b()]
                            .into_iter()
                            .any(|component| component != 0.0 && component != 1.0)
                    {
                        return Err(CompileError::UnsupportedFilter(
                            "feDropShadow with an interior-channel flood color in linearRGB crosses the pinned-backend native-shadow color-conversion precision boundary"
                                .to_string(),
                        ));
                    }
                    (
                        vec![input],
                        FilterPrimitive::DropShadow {
                            dx,
                            dy,
                            sigma_x,
                            sigma_y,
                            color,
                        },
                    )
                }
                _ if tag.starts_with("fe") => {
                    return Err(CompileError::UnsupportedFilter(format!(
                        "filter graph contains unsupported primitive <{tag}>"
                    )));
                }
                // Non-primitive children do not participate in Blink's graph.
                _ => continue,
            };

            let default_region = default_primitive_region(&inputs, &nodes, region);
            let node = FilterNode::new(
                inputs.into(),
                primitive_region(
                    element,
                    primitive_units,
                    target_box,
                    bases,
                    region,
                    default_region,
                )?,
                inherited_color_space(element)?,
                primitive,
            );
            let index = nodes.len();
            nodes.push(node);
            record_result(element, index, &mut names);
            previous = Some(index);
        }
        if nodes.is_empty() {
            return Ok(None);
        }
        let mut source_dependencies = Vec::with_capacity(nodes.len());
        let mut has_source_dependent_color_matrix = false;
        let mut has_source_dependent_component_transfer = false;
        let mut has_source_dependent_multi_input = false;
        let mut has_blend = false;
        let mut has_morphology = false;
        let mut has_turbulence = false;
        let mut has_displacement_map = false;
        let mut has_convolve_matrix = false;
        let mut has_diffuse_lighting = false;
        let mut has_diffuse_lighting_composition_boundary = false;
        let mut has_source_dependent_morphology = false;
        let mut has_source_dependent_active_morphology = false;
        let mut has_source_dependent_convolve_matrix = false;
        let mut lighting_dependencies = Vec::with_capacity(nodes.len());
        for node in &nodes {
            let source_dependent = node.inputs().iter().any(|input| match *input {
                FilterInput::Source | FilterInput::SourceAlpha => true,
                FilterInput::Node(index) => source_dependencies[index],
            });
            if source_dependent && matches!(node.primitive(), FilterPrimitive::ColorMatrix { .. }) {
                has_source_dependent_color_matrix = true;
            }
            if source_dependent
                && matches!(node.primitive(), FilterPrimitive::ComponentTransfer { .. })
            {
                has_source_dependent_component_transfer = true;
            }
            if source_dependent
                && (matches!(node.primitive(), FilterPrimitive::Composite { .. })
                    || matches!(node.primitive(), FilterPrimitive::Merge)
                        && node.inputs().len() > 1)
            {
                has_source_dependent_multi_input = true;
            }
            has_blend |= matches!(node.primitive(), FilterPrimitive::Blend { .. });
            if let FilterPrimitive::Morphology {
                radius_x, radius_y, ..
            } = node.primitive()
            {
                has_morphology = true;
                has_source_dependent_morphology |= source_dependent;
                has_source_dependent_active_morphology |=
                    source_dependent && (radius_x > 0.0 || radius_y > 0.0);
            }
            has_turbulence |= matches!(node.primitive(), FilterPrimitive::Turbulence { .. });
            has_displacement_map |=
                matches!(node.primitive(), FilterPrimitive::DisplacementMap { .. });
            if matches!(node.primitive(), FilterPrimitive::ConvolveMatrix { .. }) {
                has_convolve_matrix = true;
                has_source_dependent_convolve_matrix |= source_dependent;
            }
            let lighting_dependent =
                matches!(node.primitive(), FilterPrimitive::DiffuseLighting { .. })
                    || node.inputs().iter().any(|input| match *input {
                        FilterInput::Source | FilterInput::SourceAlpha => false,
                        FilterInput::Node(index) => lighting_dependencies[index],
                    });
            has_diffuse_lighting |=
                matches!(node.primitive(), FilterPrimitive::DiffuseLighting { .. });
            if matches!(
                node.primitive(),
                FilterPrimitive::Composite {
                    operator: FilterComposite::In | FilterComposite::Atop
                }
            ) && node.inputs().first().is_some_and(|input| match *input {
                FilterInput::Source | FilterInput::SourceAlpha => false,
                FilterInput::Node(index) => lighting_dependencies[index],
            }) && node.inputs().get(1).is_some_and(|input| match *input {
                FilterInput::Source | FilterInput::SourceAlpha => true,
                FilterInput::Node(index) => source_dependencies[index],
            }) {
                has_diffuse_lighting_composition_boundary = true;
            }
            source_dependencies.push(source_dependent);
            lighting_dependencies.push(lighting_dependent);
        }
        let output_is_source_dependent = source_dependencies.last().copied().unwrap_or(false);
        if output_is_source_dependent
            && filter_source_crosses_pattern_profile_boundary(target, servers, paint_contexts)?
        {
            return Err(CompileError::UnsupportedFilter(
                "a source-derived filter reads pattern paint outside the admitted direct sharp-rect source profile at the pinned-backend filtered-pattern coverage precision boundary"
                    .to_string(),
            ));
        }
        if has_blend {
            if !blend_mapping_is_admitted(target_to_frame) {
                return Err(CompileError::UnsupportedFilter(
                    "feBlend's target mapping crosses the pinned-backend blend-filter transform precision boundary"
                        .to_string(),
                ));
            }
            if filter_crosses_clip_path(target)? {
                return Err(CompileError::UnsupportedFilter(
                    "feBlend crosses the pinned-backend filtered clip-path precision boundary"
                        .to_string(),
                ));
            }
        }
        if has_morphology && !morphology_mapping_is_admitted(target_to_frame) {
            return Err(CompileError::UnsupportedFilter(
                "feMorphology's target mapping crosses the pinned-backend morphology transform precision boundary"
                    .to_string(),
            ));
        }
        if has_turbulence && !turbulence_displacement_mapping_is_admitted(target_to_frame) {
            return Err(CompileError::UnsupportedFilter(
                "feTurbulence's target mapping crosses the pinned-backend procedural-filter transform precision boundary"
                    .to_string(),
            ));
        }
        if has_displacement_map && !turbulence_displacement_mapping_is_admitted(target_to_frame) {
            return Err(CompileError::UnsupportedFilter(
                "feDisplacementMap's target mapping crosses the pinned-backend displacement-filter transform precision boundary"
                    .to_string(),
            ));
        }
        if has_displacement_map && filter_crosses_clip_path(target)? {
            return Err(CompileError::UnsupportedFilter(
                "feDisplacementMap crosses the pinned-backend filtered clip-path precision boundary"
                    .to_string(),
            ));
        }
        if has_convolve_matrix && !morphology_mapping_is_admitted(target_to_frame) {
            return Err(CompileError::UnsupportedFilter(
                "feConvolveMatrix's target mapping crosses the pinned-backend convolution-filter transform precision boundary"
                    .to_string(),
            ));
        }
        if has_diffuse_lighting && !diffuse_lighting_mapping_is_admitted(target_to_frame) {
            return Err(CompileError::UnsupportedFilter(
                "feDiffuseLighting's target mapping crosses the pinned-backend lighting-filter transform precision boundary"
                    .to_string(),
            ));
        }
        if has_diffuse_lighting_composition_boundary {
            return Err(CompileError::UnsupportedFilter(
                "feDiffuseLighting as the foreground of feComposite in/atop against a source-derived second input crosses the pinned-backend lighting-composition precision boundary"
                .to_string(),
            ));
        }
        if has_source_dependent_convolve_matrix
            && filter_source_has_non_pattern_paint_server(target, servers, paint_contexts)?
        {
            return Err(CompileError::UnsupportedFilter(
                "feConvolveMatrix's source image crosses the pinned-backend convolution-filter paint-server precision boundary"
                    .to_string(),
            ));
        }
        if has_source_dependent_morphology
            && filter_source_has_non_pattern_paint_server(target, servers, paint_contexts)?
        {
            return Err(CompileError::UnsupportedFilter(
                "feMorphology's source image crosses the pinned-backend morphology paint-server precision boundary"
                    .to_string(),
            ));
        }
        if has_source_dependent_active_morphology && morphology_source_has_filled_ellipse(target)? {
            return Err(CompileError::UnsupportedFilter(
                "feMorphology's active source image crosses the retained filled-ellipse coverage boundary"
                .to_string(),
            ));
        }
        if has_source_dependent_multi_input
            && filter_source_has_authored_translucency(target, servers, paint_contexts)?
        {
            return Err(CompileError::UnsupportedFilter(
                "a source-derived multi-input filter graph crosses the pinned-backend translucent-source composition precision boundary"
                    .to_string(),
            ));
        }
        if has_source_dependent_color_matrix {
            if !color_matrix_source_is_admitted(target, servers, paint_contexts)? {
                return Err(CompileError::UnsupportedFilter(
                    "feColorMatrix's source image crosses the pinned-backend color-matrix source-layer precision boundary"
                        .to_string(),
                ));
            }
            if !color_matrix_mapping_is_admitted(target_to_frame) {
                return Err(CompileError::UnsupportedFilter(
                    "feColorMatrix's target mapping crosses the pinned-backend color-matrix transform precision boundary"
                        .to_string(),
                ));
            }
            if nodes.iter().any(|node| {
                matches!(
                    node.primitive(),
                    FilterPrimitive::GaussianBlur { .. }
                        | FilterPrimitive::DropShadow { .. }
                        | FilterPrimitive::Morphology { .. }
                )
            }) {
                return Err(CompileError::UnsupportedFilter(
                    "a source-derived filter graph combines feColorMatrix with a spatial filter at the pinned-backend composed-operation precision boundary"
                        .to_string(),
                ));
            }
        }
        if has_source_dependent_component_transfer {
            if filter_source_has_non_pattern_paint_server(target, servers, paint_contexts)? {
                return Err(CompileError::UnsupportedFilter(
                    "feComponentTransfer's source image crosses the pinned-backend table-filter paint-server precision boundary"
                        .to_string(),
                ));
            }
            if !component_transfer_mapping_is_admitted(target_to_frame) {
                return Err(CompileError::UnsupportedFilter(
                    "feComponentTransfer's target mapping crosses the pinned-backend table-filter transform precision boundary"
                        .to_string(),
                ));
            }
        }
        if nodes.iter().any(|node| {
            matches!(
                node.primitive(),
                FilterPrimitive::Offset { dx, dy }
                    if dx.fract() != 0.0 || dy.fract() != 0.0
            )
        }) {
            return Err(CompileError::UnsupportedFilter(
                "feOffset uses a fractional displacement, which crosses the pinned-backend rasterization boundary"
                    .to_string(),
            ));
        }
        for node in &nodes {
            let FilterPrimitive::Offset { dx, dy } = node.primitive() else {
                continue;
            };
            let (mapped_dx, mapped_dy) = mapped_offset(target_to_frame, dx, dy);
            if !mapped_dx.is_finite() || !mapped_dy.is_finite() {
                return Err(CompileError::UnsupportedFilter(
                    "feOffset resolves outside the finite mapped displacement range".to_string(),
                ));
            }
            if mapped_dx.fract() != 0.0 || mapped_dy.fract() != 0.0 {
                return Err(CompileError::UnsupportedFilter(
                    "feOffset's target mapping produces a fractional device-space displacement at the pinned-backend rasterization boundary"
                        .to_string(),
                ));
            }
        }
        let has_blur = nodes
            .iter()
            .any(|node| matches!(node.primitive(), FilterPrimitive::GaussianBlur { .. }));
        let has_offset = nodes
            .iter()
            .any(|node| matches!(node.primitive(), FilterPrimitive::Offset { .. }));
        if has_blur && has_offset {
            return Err(CompileError::UnsupportedFilter(
                "a filter graph combines feOffset with Gaussian blur, which crosses the pinned-backend composed-operation precision boundary"
                    .to_string(),
            ));
        }
        FilterProgram::new(nodes.into())
            .map(Some)
            .map_err(|error| CompileError::UnsupportedFilter(error.to_string()))
    }

    /// Resolve one target's direct filter attribute. Missing, invalid, and
    /// wrong-kind references install no effect; every valid unsupported graph
    /// branch refuses by a stable filter diagnostic.
    pub(super) fn resolve<'d>(
        resources: &Resources<'d>,
        target: HtmlElement<'d>,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        bases: PercentBases,
        override_skips: &HashMap<NodeId, String>,
        servers: &PaintServers<'d>,
        paint_contexts: &[PaintContext<'d>],
    ) -> Result<Resolution, CompileError> {
        let AuthoredFilter::Fragment(fragment) = authored_filter(target)? else {
            return Ok(Resolution::None);
        };
        let Some(resource) = resources.by_fragment.get(&fragment) else {
            return Ok(Resolution::None);
        };
        let (element, inside_compiled_svg) = match resource {
            Resource::Other => return Ok(Resolution::None),
            Resource::Filter {
                element,
                inside_compiled_svg,
            } => (*element, *inside_compiled_svg),
        };
        if !inside_compiled_svg {
            return Err(CompileError::UnsupportedFilter(format!(
                "url(#{fragment}) resolves outside the compiled SVG subtree"
            )));
        }
        if let Some(reason) = override_skips.get(&element.node_id()) {
            return Err(CompileError::UnsupportedFilter(format!(
                "the <filter> authored state is overridden at document load: {reason}"
            )));
        }
        if filter_has_href(element) {
            return Err(CompileError::UnsupportedFilter(
                "<filter> href inheritance is not yet resolved".to_string(),
            ));
        }
        if filter_crosses_same_scope_clip_opacity(target)? {
            return Err(CompileError::UnsupportedFilter(
                "a filtered target is enclosed by one element that combines clip-path with partial opacity at the pinned-backend effect-stack precision boundary"
                    .to_string(),
            ));
        }
        patrol_color_style(element)?;

        let target_box = target_box.ok_or_else(|| {
            CompileError::UnsupportedFilter(
                "filter resolution needs the target's complete fill-geometry box".to_string(),
            )
        })?;
        let units = filter_units(element);
        let primitive_units = primitive_units(element);
        if (target_box.width <= 0.0 || target_box.height <= 0.0)
            && units == Units::ObjectBoundingBox
        {
            return Ok(Resolution::Hide);
        }
        let region = filter_region(element, units, target_box, bases)?;
        if region.width <= 0.0 || region.height <= 0.0 {
            return Ok(Resolution::Hide);
        }
        let Some(program) = compile_graph(
            element,
            target,
            primitive_units,
            target_box,
            bases,
            region,
            target_to_frame,
            override_skips,
            servers,
            paint_contexts,
        )?
        else {
            return Ok(Resolution::Hide);
        };
        let filter = Filter::new(target_to_frame, region, program)
            .map_err(|error| CompileError::UnsupportedFilter(error.to_string()))?;
        Ok(Resolution::Apply(filter))
    }
}

/// Resolution of one same-document SVG `<mask>` into the source-neutral
/// two-phase mask contract. URL lookup and authored coordinate grammars stop
/// here; only resolved paint items, one alpha/luminance choice, and a geometric
/// region reach `rframe`.
mod mask_resource {
    use std::collections::HashMap;

    use cssparser::{Parser, ParserInput, Token};

    use super::*;

    enum Resource<'d> {
        Mask {
            element: HtmlElement<'d>,
            inside_compiled_svg: bool,
        },
        Other,
    }

    /// Whole-document, document-ordered, first-id-wins mask lookup.
    pub(super) struct Resources<'d> {
        by_fragment: HashMap<String, Resource<'d>>,
    }

    impl<'d> Resources<'d> {
        pub(super) fn collect(
            document_root: HtmlElement<'d>,
            compiled_svg: HtmlElement<'d>,
        ) -> Self {
            let mut by_fragment = HashMap::new();
            let mut stack = vec![document_root];
            while let Some(element) = stack.pop() {
                let mut children = Vec::new();
                let mut child = element.first_element_child();
                while let Some(next) = child {
                    children.push(next);
                    child = next.next_element_sibling();
                }
                stack.extend(children.into_iter().rev());

                // Expanded `<use>` descendants are shadow content. Their ids
                // never participate in authored DOM fragment lookup.
                if has_use_ancestor(element) {
                    continue;
                }
                let Some(id) = element_id(element) else {
                    continue;
                };
                let resource = if element.local_name_string() == "mask" {
                    Resource::Mask {
                        element,
                        inside_compiled_svg: is_inside(element, compiled_svg),
                    }
                } else {
                    Resource::Other
                };
                by_fragment.entry(id).or_insert(resource);
            }
            Self { by_fragment }
        }
    }

    fn has_use_ancestor(element: HtmlElement<'_>) -> bool {
        let mut current = element.traversal_parent();
        while let Some(parent) = current {
            if parent.local_name_string() == "use" {
                return true;
            }
            current = parent.traversal_parent();
        }
        false
    }

    fn is_inside(element: HtmlElement<'_>, ancestor: HtmlElement<'_>) -> bool {
        let mut current = Some(element);
        while let Some(node) = current {
            if node.node_id() == ancestor.node_id() {
                return true;
            }
            current = node.traversal_parent();
        }
        false
    }

    fn element_id(element: HtmlElement<'_>) -> Option<String> {
        if let DemoNodeData::Element(data) = &element.dom_node().data {
            data.id_attr.as_ref().map(ToString::to_string)
        } else {
            None
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(super) enum AuthoredMask {
        None,
        Fragment(String),
    }

    fn entire_url(raw: &str) -> Option<String> {
        let mut input = ParserInput::new(raw);
        let mut parser = Parser::new(&mut input);
        let parsed: Result<_, cssparser::ParseError<'_, ()>> =
            parser.parse_entirely(|input| input.expect_url().map_err(Into::into));
        parsed.ok().map(|url| url.to_string())
    }

    fn entire_ident(raw: &str) -> Option<String> {
        let mut input = ParserInput::new(raw);
        let mut parser = Parser::new(&mut input);
        let parsed: Result<_, cssparser::ParseError<'_, ()>> =
            parser.parse_entirely(|input| input.expect_ident_cloned().map_err(Into::into));
        parsed.ok().map(|ident| ident.to_string())
    }

    /// Decode the direct presentation-attribute spelling. The pinned cascade
    /// has no mask longhand, so authored CSS is quarantined separately and
    /// this parser owns only the attribute grammar.
    pub(super) fn authored_mask(element: HtmlElement<'_>) -> Result<AuthoredMask, CompileError> {
        let Some(raw) = get_attr(element, "mask") else {
            return Ok(AuthoredMask::None);
        };
        if let Some(url) = entire_url(&raw) {
            let base = ::url::Url::parse("about:blank").expect("fixed URL base");
            let url = base.join(&url).map_err(|_| {
                CompileError::UnsupportedMask(format!(
                    "url({url}) is a relative external reference; this compiler owns no resource base or I/O"
                ))
            })?;
            let Some(fragment) = crate::svg_paint_server::same_document_fragment(&url) else {
                return Err(CompileError::UnsupportedMask(format!(
                    "url({url}) is external; this compiler owns no resource I/O"
                )));
            };
            return Ok(AuthoredMask::Fragment(fragment.to_string()));
        }
        if let Some(ident) = entire_ident(&raw) {
            return Ok(match ident.to_ascii_lowercase().as_str() {
                "none" | "initial" | "unset" | "revert" | "revert-layer" => AuthoredMask::None,
                "inherit" => {
                    return Err(CompileError::UnsupportedMask(
                        "mask presentation attribute uses inherit, whose parent computed mask is not represented at this Stylo pin"
                            .to_string(),
                    ));
                }
                // An invalid presentation hint contributes no declaration.
                _ => AuthoredMask::None,
            });
        }

        // Distinguish a valid-but-unrepresented indirection or layer grammar
        // from malformed syntax, which contributes no presentation hint.
        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        let first = parser.next().ok().cloned();
        match first {
            Some(Token::Function(name)) if name.eq_ignore_ascii_case("var") => {
                Err(CompileError::UnsupportedMask(
                    "mask presentation attribute uses var(), whose substitution is not represented at this Stylo pin"
                        .to_string(),
                ))
            }
            Some(Token::UnquotedUrl(_))
            | Some(Token::Function(_))
            | Some(Token::Comma)
            | Some(Token::Dimension { .. })
            | Some(Token::Percentage { .. })
            | Some(Token::Number { .. }) => Err(CompileError::UnsupportedMask(
                "mask presentation attribute uses an unrepresented full shorthand or multiple mask layers"
                    .to_string(),
            )),
            _ => Ok(AuthoredMask::None),
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Units {
        UserSpaceOnUse,
        ObjectBoundingBox,
    }

    fn mask_units(element: HtmlElement<'_>) -> Units {
        match get_attr(element, "maskUnits")
            .as_deref()
            .map(trim_svg_whitespace)
        {
            Some("userSpaceOnUse") => Units::UserSpaceOnUse,
            // Missing and invalid values use the initial object-box value.
            _ => Units::ObjectBoundingBox,
        }
    }

    fn content_units(element: HtmlElement<'_>) -> Units {
        match get_attr(element, "maskContentUnits")
            .as_deref()
            .map(trim_svg_whitespace)
        {
            Some("objectBoundingBox") => Units::ObjectBoundingBox,
            // Missing and invalid values use the initial user-space value.
            _ => Units::UserSpaceOnUse,
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum RegionLength {
        Number(f32),
        /// The authored percentage number, where `100` means 100%. Keeping
        /// this un-normalized is observable: Blink resolves
        /// `basis * percentage / 100`, not `(percentage / 100) * basis`.
        Percentage(f32),
    }

    fn region_length(
        element: HtmlElement<'_>,
        name: &str,
    ) -> Result<Option<RegionLength>, CompileError> {
        let Some(raw) = get_attr(element, name) else {
            return Ok(None);
        };
        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        let token = parser.next().ok().cloned();
        if parser.expect_exhausted().is_err() {
            return Err(CompileError::UnsupportedMask(format!(
                "mask region {name} uses a value list this direct length parser cannot carry"
            )));
        }
        match token {
            Some(Token::Number { value, .. }) if value.is_finite() => {
                Ok(Some(RegionLength::Number(value)))
            }
            Some(Token::Number { .. }) => Err(CompileError::UnsupportedMask(format!(
                "mask region {name} crosses the unimplemented Web used-length range"
            ))),
            Some(Token::Percentage { unit_value, .. }) if unit_value.is_finite() => {
                let simple_source = trim_svg_whitespace(&raw).strip_suffix('%');
                let authored = simple_source
                    .and_then(|number| number.parse::<f32>().ok())
                    // Leading/trailing CSS comments can still form one token;
                    // the raw source is no longer a plain number in that case,
                    // so recover the token's authored percentage.
                    .unwrap_or(unit_value * 100.0);
                if !authored.is_finite() {
                    return Err(CompileError::UnsupportedMask(format!(
                        "mask region {name} percentage resolves outside the finite frame range"
                    )));
                }
                Ok(Some(RegionLength::Percentage(authored)))
            }
            Some(Token::Percentage { .. }) => Err(CompileError::UnsupportedMask(format!(
                "mask region {name} crosses the unimplemented Web used-length range"
            ))),
            Some(Token::Dimension { value, unit, .. })
                if value.is_finite() && unit.eq_ignore_ascii_case("px") =>
            {
                Ok(Some(RegionLength::Number(value)))
            }
            Some(Token::Dimension { unit, .. }) if unit.eq_ignore_ascii_case("px") => {
                Err(CompileError::UnsupportedMask(format!(
                    "mask region {name} crosses the unimplemented Web used-length range"
                )))
            }
            Some(Token::Dimension { unit, .. }) => Err(CompileError::UnsupportedMask(format!(
                "mask region {name} uses the {unit} unit, whose basis is not admitted"
            ))),
            Some(Token::Function(function)) => Err(CompileError::UnsupportedMask(format!(
                "mask region {name} uses {function}(), whose computed length is not represented at this Stylo pin"
            ))),
            // CSS-wide reset keywords and invalid presentation hints both
            // leave this attribute at its per-field initial value.
            _ => Ok(None),
        }
    }

    fn resolve_region_length(value: RegionLength, units: Units, basis: f32) -> f32 {
        match (units, value) {
            (Units::UserSpaceOnUse, RegionLength::Number(value)) => value,
            (Units::ObjectBoundingBox, RegionLength::Number(value)) => value * basis,
            (_, RegionLength::Percentage(percentage)) => basis * percentage / 100.0,
        }
    }

    /// Refuse region coordinates whose Chromium used-value clamp is not yet
    /// represented here. The x witness is measured against the same fixed Web
    /// range as ordinary SVG geometry; the sibling fields over-refuse through
    /// this one named route until their clamp details are independently
    /// carried. Negative extents retain their invalid empty-region meaning.
    fn patrol_region_used_range(name: &str, value: f32) -> Result<(), CompileError> {
        let outside = match name {
            "x" | "y" => !(WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX).contains(&value),
            "width" | "height" => value > WEB_USED_LENGTH_MAX,
            _ => false,
        };
        if outside {
            return Err(CompileError::UnsupportedMask(format!(
                "mask region {name} crosses the unimplemented Web used-length range"
            )));
        }
        Ok(())
    }

    fn default_region_length(fraction: f32) -> RegionLength {
        RegionLength::Percentage(fraction * 100.0)
    }

    fn object_map(reference: Rectangle) -> AffineTransform {
        AffineTransform::from_acebdf(
            reference.width,
            0.0,
            reference.x,
            0.0,
            reference.height,
            reference.y,
        )
    }

    /// Admit only the measured target-transform envelope for a hard mask
    /// region: translation plus positive axis-aligned scales no larger than
    /// one. Threshold-aligned controls are exact throughout the sampled
    /// downscale range and at identity; at a 1.01 x-scale the lower and upper
    /// controls already differ from Chromium by 96 and 48 pixels. Rotations,
    /// reflections, shears, and upscales therefore over-refuse through the
    /// same named boundary rather than inventing unmeasured hard-edge pixels.
    fn patrol_region_transform(transform: AffineTransform) -> Result<(), CompileError> {
        let [[a, c, _], [b, d, _]] = transform.matrix;
        if b != 0.0 || c != 0.0 || a <= 0.0 || d <= 0.0 || a > 1.0 || d > 1.0 {
            return Err(CompileError::UnsupportedMask(
                "mask region target transform leaves the measured translation/positive-downscale precision envelope"
                    .to_string(),
            ));
        }
        Ok(())
    }

    fn region_clip(
        to_frame: AffineTransform,
        rect: Rectangle,
        empty: bool,
    ) -> Result<ClipPath, CompileError> {
        let geometries: Arc<[ClipGeometry]> = if empty {
            Arc::from([])
        } else {
            Arc::from([ClipGeometry::new(to_frame, Geometry::Rect(rect))
                .map_err(|error| CompileError::UnsupportedMask(error.to_string()))?])
        };
        let layer = ClipLayer::new(geometries)
            .map_err(|error| CompileError::UnsupportedMask(error.to_string()))?;
        ClipPath::new(Arc::from([layer]))
            .map_err(|error| CompileError::UnsupportedMask(error.to_string()))
    }

    fn mask_mode(element: HtmlElement<'_>) -> Result<MaskMode, CompileError> {
        if let Some(style) = get_attr(element, "style")
            && (style.contains('\\') || css_declares_property(&style, "mask-type"))
        {
            return Err(CompileError::UnsupportedMask(
                "CSS mask-type on <mask> is not represented by the pinned cascade; use of it is quarantined from the direct attribute decoder"
                    .to_string(),
            ));
        }
        let Some(raw) = get_attr(element, "mask-type") else {
            return Ok(MaskMode::Luminance);
        };
        let Some(ident) = entire_ident(&raw) else {
            let mut input = ParserInput::new(&raw);
            let mut parser = Parser::new(&mut input);
            if matches!(parser.next(), Ok(Token::Function(name)) if name.eq_ignore_ascii_case("var"))
            {
                return Err(CompileError::UnsupportedMask(
                    "mask-type presentation attribute uses var(), whose substitution is not represented at this Stylo pin"
                        .to_string(),
                ));
            }
            return Ok(MaskMode::Luminance);
        };
        match ident.to_ascii_lowercase().as_str() {
            "alpha" => Ok(MaskMode::Alpha),
            "luminance" | "initial" | "unset" | "revert" | "revert-layer" => {
                Ok(MaskMode::Luminance)
            }
            "inherit" => Err(CompileError::UnsupportedMask(
                "mask-type presentation attribute uses inherit, whose parent computed value is not represented at this Stylo pin"
                    .to_string(),
            )),
            // Invalid presentation hints are absent; the initial value wins.
            _ => Ok(MaskMode::Luminance),
        }
    }

    /// A resource element does not paint itself, but its inline declarations
    /// still cascade into source descendants. Chromium inherits
    /// `shape-rendering: crispEdges` here exactly like the same declaration on
    /// the child; dropping it changed 96 pixels. Resource-own `filter`, `mask`,
    /// and `clip-path` are independently measured inert, while `mask-type` has
    /// its dedicated decoder below. Everything else the pinned cascade drops
    /// must refuse before source paint can escape.
    fn patrol_resource_style(element: HtmlElement<'_>) -> Result<(), CompileError> {
        computed_blend_scope(element)?;
        if let Some(style) = get_attr(element, "style")
            && let Some(property) =
                unrepresented_property_except(&style, &["filter", "mask", "mask-type"])
        {
            return Err(CompileError::UnsupportedMask(format!(
                "inline style on <mask> declares {property}, whose source-side cascade effect is not represented"
            )));
        }
        Ok(())
    }

    pub(super) struct Invocation<'d> {
        pub(super) element: HtmlElement<'d>,
        pub(super) fragment: String,
        pub(super) mode: MaskMode,
        pub(super) region: ClipPath,
        pub(super) content_to_frame: AffineTransform,
        pub(super) source_bases: PercentBases,
    }

    /// Resolve one target attribute. Missing, invalid, and wrong-kind
    /// references install no mask; valid unsupported branches refuse by name.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve<'d>(
        resources: &Resources<'d>,
        target: HtmlElement<'d>,
        target_to_frame: AffineTransform,
        target_box: Option<Rectangle>,
        bases: PercentBases,
        override_skips: &HashMap<NodeId, String>,
        active: &[NodeId],
    ) -> Result<Option<Invocation<'d>>, CompileError> {
        let AuthoredMask::Fragment(fragment) = authored_mask(target)? else {
            return Ok(None);
        };
        let Some(resource) = resources.by_fragment.get(&fragment) else {
            return Ok(None);
        };
        let (element, inside_compiled_svg) = match resource {
            Resource::Other => return Ok(None),
            Resource::Mask {
                element,
                inside_compiled_svg,
            } => (*element, *inside_compiled_svg),
        };
        if !inside_compiled_svg {
            return Err(CompileError::UnsupportedMask(format!(
                "url(#{fragment}) resolves outside the compiled SVG subtree"
            )));
        }
        if let Some(reason) = override_skips.get(&element.node_id()) {
            return Err(CompileError::UnsupportedMask(format!(
                "the <mask> authored state is overridden at document load: {reason}"
            )));
        }
        if active.len() >= rframe::MAX_SCOPE_DEPTH {
            return Err(CompileError::UnsupportedMask(format!(
                "a nested mask chain exceeds the resolved {}-scope limit",
                rframe::MAX_SCOPE_DEPTH
            )));
        }
        if active.contains(&element.node_id()) {
            return Err(CompileError::UnsupportedMask(format!(
                "url(#{fragment}) forms a cyclic nested mask chain"
            )));
        }

        // The mask element itself never paints, and Chromium ignores its own
        // display, opacity, transform, mask, and clip-path (both attribute and
        // CSS spellings measured). Other unconsumed rendering attributes could
        // alter the source image, so they remain patrols.
        patrol_rendering_attributes(element, "mask", &[])?;
        patrol_resource_style(element)?;

        let target_box = target_box.ok_or_else(|| {
            CompileError::UnsupportedMask(
                "mask resolution needs the target's complete fill-geometry box".to_string(),
            )
        })?;
        patrol_region_transform(target_to_frame)?;
        let units = mask_units(element);
        let content_units = content_units(element);
        let x_basis = match units {
            Units::UserSpaceOnUse => bases.width,
            Units::ObjectBoundingBox => target_box.width,
        };
        let y_basis = match units {
            Units::UserSpaceOnUse => bases.height,
            Units::ObjectBoundingBox => target_box.height,
        };
        let mut x = resolve_region_length(
            region_length(element, "x")?.unwrap_or(default_region_length(-0.1)),
            units,
            x_basis,
        );
        let mut y = resolve_region_length(
            region_length(element, "y")?.unwrap_or(default_region_length(-0.1)),
            units,
            y_basis,
        );
        let width = resolve_region_length(
            region_length(element, "width")?.unwrap_or(default_region_length(1.2)),
            units,
            x_basis,
        );
        let height = resolve_region_length(
            region_length(element, "height")?.unwrap_or(default_region_length(1.2)),
            units,
            y_basis,
        );
        if units == Units::ObjectBoundingBox {
            x += target_box.x;
            y += target_box.y;
        }
        if ![x, y, width, height].into_iter().all(f32::is_finite) {
            return Err(CompileError::UnsupportedMask(
                "mask region resolves outside the finite frame range".to_string(),
            ));
        }
        patrol_region_used_range("x", x)?;
        patrol_region_used_range("y", y)?;
        patrol_region_used_range("width", width)?;
        patrol_region_used_range("height", height)?;

        // Blink's ResourceBoundingBox resolves object-box lengths into the
        // target's user space first. Carry that same used rectangle through
        // the target mapping; retaining a normalized rect plus an extra
        // object-map matrix changes f32 operation order at amplified edges.
        let region_to_frame = target_to_frame;
        let content_to_frame = match content_units {
            Units::UserSpaceOnUse => target_to_frame,
            Units::ObjectBoundingBox => target_to_frame.compose(&object_map(target_box)),
        };
        let region = region_clip(
            region_to_frame,
            Rectangle::from_xywh(x, y, width.max(0.0), height.max(0.0)),
            width <= 0.0 || height <= 0.0,
        )?;
        Ok(Some(Invocation {
            element,
            fragment,
            mode: mask_mode(element)?,
            region,
            content_to_frame,
            source_bases: bases,
        }))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn mask_percentage_keeps_blink_multiply_then_divide_order() {
            let source = ".5%";
            let mut input = ParserInput::new(source);
            let mut parser = Parser::new(&mut input);
            let Token::Percentage { unit_value, .. } = parser.next().unwrap() else {
                panic!("percentage token")
            };
            let blink =
                resolve_region_length(RegionLength::Percentage(0.5), Units::UserSpaceOnUse, 10.0);
            assert_eq!(blink, 0.05000000074505806_f32);
            assert_ne!(blink, *unit_value * 10.0);
        }

        #[test]
        fn mask_region_transform_patrol_keeps_only_the_measured_envelope() {
            assert!(
                patrol_region_transform(AffineTransform::from_acebdf(
                    1.0, 0.0, 19.0, 0.0, 0.75, -3.0,
                ))
                .is_ok()
            );
            assert!(
                patrol_region_transform(AffineTransform::from_acebdf(
                    1.01, 0.0, 0.0, 0.0, 1.0, 0.0,
                ))
                .is_err()
            );
            assert!(
                patrol_region_transform(
                    AffineTransform::from_acebdf(0.0, 0.0, 0.0, 0.0, 1.0, 0.0,)
                )
                .is_err()
            );
            assert!(
                patrol_region_transform(
                    AffineTransform::from_acebdf(1.0, 0.1, 0.0, 0.0, 1.0, 0.0,)
                )
                .is_err()
            );
        }

        #[test]
        fn mask_region_used_range_patrol_keeps_invalid_negative_extents() {
            assert!(patrol_region_used_range("x", WEB_USED_LENGTH_MAX).is_ok());
            assert!(patrol_region_used_range("x", WEB_USED_LENGTH_MAX + 4.0).is_err());
            assert!(patrol_region_used_range("width", -1.0e20).is_ok());
            assert!(patrol_region_used_range("width", WEB_USED_LENGTH_MAX + 4.0).is_err());
        }
    }
}

/// Whether the element paints nothing *and* affects no other element's
/// painting, so it is neither compiled nor declared.
///
/// Both halves matter. Resource elements do not enter this generic predicate:
/// consumed `<clipPath>` and gradient resources have dedicated resolver/skip
/// branches, while unsupported `<mask>` and `<marker>` elements stay ordinary
/// walk entries so their effects are declared by name. (`<defs>` graduated
/// with the use/defs rung: the use expansion consumes its reference effect,
/// so the walk skips it in its own branch above.)
pub(crate) fn is_non_rendering_element(tag: &str) -> bool {
    matches!(tag, "style" | "title" | "desc" | "metadata")
}

/// Compose an element's computed `transform` onto the transform it
/// inherits, giving the local→frame mapping for it and its subtree.
///
/// The computed value is the one place both spellings meet: the `transform`
/// *attribute* enters the cascade as a presentation hint (csscascade's
/// measured rewrite), so author CSS beats it — `transform: none` included —
/// an invalid CSS declaration falls back to it, and a malformed attribute
/// contributes nothing and renders untransformed, each exactly as Chromium
/// resolves the pair (the transform rung's probe matrix). SVG composes a
/// transform list left to right and an element's own list applies inside its
/// inherited mapping — which is exactly [`AffineTransform::compose`]'s
/// "apply `other` after `self`" order with the inherited mapping on the left.
/// Percentage translations resolve against the viewport's user-unit extent
/// ([`PercentBases`]), the measured reference box.
fn compose_element_transform(
    el: HtmlElement<'_>,
    inherited: AffineTransform,
    element_name: &str,
    bases: PercentBases,
) -> Result<AffineTransform, CompileError> {
    let data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    let style: &ComputedValues = data.styles.primary();
    let transform = style.clone_transform();
    if transform.0.is_empty() {
        return Ok(inherited);
    }
    let own = computed_transform_to_affine(&transform, Some((bases.width, bases.height))).map_err(
        |refusal| {
            CompileError::UnsupportedStyle(match refusal {
                TransformRefusal::Function(name) => format!(
                    "transform on <{element_name}> uses {name}(), which is outside the 2D \
                     affine function set this slice consumes"
                ),
                TransformRefusal::Calc => format!(
                    "transform on <{element_name}> uses a calc() length, which is not yet \
                     consumed"
                ),
                // Unreachable with a supplied basis; named for the exhaustive
                // match rather than silently aliased to another hole.
                TransformRefusal::Percentage => {
                    format!("transform on <{element_name}> uses a percentage without a basis")
                }
            })
        },
    )?;
    let composed = inherited.compose(&own);
    // Each computed component is finite, but composing them can overflow.
    // The downstream contract refuses a non-finite transform for the whole
    // frame with no element named, which would turn one bad list into a
    // blank render; refuse it here, where the element is known and
    // best-effort leaves a single declared hole.
    if !composed
        .matrix
        .iter()
        .flatten()
        .all(|component| component.is_finite())
    {
        return Err(CompileError::NonFiniteTransform {
            element: element_name.to_string(),
        });
    }
    Ok(composed)
}

/// Marker facts prepared before shape compilation so the client can choose
/// the same opacity/effect route Chromium does without rescanning path data.
#[derive(Debug, Default)]
struct MarkerProjection {
    parsed_path: Option<crate::svg_path::ParsedPath>,
    positions: Vec<crate::svg_path::MarkerPosition>,
}

fn prepare_marker_projection(
    el: HtmlElement<'_>,
    tag: &str,
    values: &EffectiveValues,
    bases: PercentBases,
    requested: bool,
) -> Result<MarkerProjection, CompileError> {
    if !requested {
        return Ok(MarkerProjection::default());
    }
    let patrol = patrol_computed_style(el, false)?;
    let projects = patrol.disposition == RenderDisposition::Renders && patrol.opacity != 0.0;
    match tag {
        "path" => {
            let parsed_path = match get_attr(el, "d") {
                None => crate::svg_path::ParsedPath::default(),
                Some(value) => crate::svg_path::parse_path(&value),
            };
            let positions = if projects {
                parsed_path
                    .marker_positions()
                    .map_err(|reason| CompileError::UnsupportedMarker(reason.to_string()))?
            } else {
                Vec::new()
            };
            Ok(MarkerProjection {
                parsed_path: Some(parsed_path),
                positions,
            })
        }
        "line" if projects => {
            let start = (
                geometry_attr_f32(el, "x1", values, bases)?.unwrap_or(0.0),
                geometry_attr_f32(el, "y1", values, bases)?.unwrap_or(0.0),
            );
            let end = (
                geometry_attr_f32(el, "x2", values, bases)?.unwrap_or(0.0),
                geometry_attr_f32(el, "y2", values, bases)?.unwrap_or(0.0),
            );
            Ok(MarkerProjection {
                parsed_path: None,
                positions: crate::svg_path::line_marker_positions(start, end),
            })
        }
        "polygon" | "polyline" if projects => {
            let points = get_attr(el, "points")
                .map(|value| crate::svg_path::parse_points(&value))
                .unwrap_or_default();
            Ok(MarkerProjection {
                parsed_path: None,
                positions: crate::svg_path::points_marker_positions(&points, tag == "polygon"),
            })
        }
        "line" | "polygon" | "polyline" => Ok(MarkerProjection::default()),
        _ => unreachable!("marker projection is prepared only for applicable shapes"),
    }
}

/// Compile a single shape element into a resolved node.
///
/// Local names match exactly: SVG element names are case-sensitive, and each
/// grammar entry already applies its own canonicalization (the HTML tokenizer
/// lowercases and foreign-content-adjusts; XML preserves authored case).
#[allow(clippy::too_many_arguments)]
fn compile_shape(
    el: HtmlElement<'_>,
    inherited: AffineTransform,
    context_paint_inherited: AffineTransform,
    next_id: &mut u64,
    values: &EffectiveValues,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    defer_own_opacity: bool,
    replay_opacity: f32,
    fonts: &textlayout::Environment,
    marker_projection: MarkerProjection,
) -> Result<ShapeCompilation, CompileError> {
    let tag = el.local_name_string();
    let MarkerProjection {
        mut parsed_path,
        positions: marker_positions,
    } = marker_projection;
    let transformed = element_has_computed_transform(el)?;
    // A shape's own `transform` composes inside the mapping it inherits
    // from the viewport and its ancestor containers, exactly as a
    // container's does.
    let transform = compose_element_transform(el, inherited, &tag, bases)?;
    let context_paint_transform =
        compose_element_transform(el, context_paint_inherited, &tag, bases)?;
    let outcome = match tag.as_str() {
        "rect" => compile_rect(
            el,
            transform,
            context_paint_transform,
            next_id,
            values,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            bases,
            defer_own_opacity,
            replay_opacity,
        ),
        "circle" => compile_circle(
            el,
            transform,
            context_paint_transform,
            next_id,
            values,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            bases,
            defer_own_opacity,
            replay_opacity,
        ),
        "ellipse" => compile_ellipse(
            el,
            transform,
            context_paint_transform,
            next_id,
            values,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            bases,
            defer_own_opacity,
            replay_opacity,
        ),
        "path" => {
            let parsed = parsed_path
                .take()
                .unwrap_or_else(|| match get_attr(el, "d") {
                    None => crate::svg_path::ParsedPath::default(),
                    Some(value) => crate::svg_path::parse_path(&value),
                });
            compile_path(
                el,
                transform,
                context_paint_transform,
                next_id,
                parsed.commands,
                servers,
                patterns,
                active_patterns,
                paint_contexts,
                bases,
                defer_own_opacity,
                replay_opacity,
            )
        }
        "text" => compile_text(
            el,
            transform,
            context_paint_transform,
            next_id,
            values,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            bases,
            defer_own_opacity,
            replay_opacity,
            fonts,
        ),
        "line" => compile_line(
            el,
            transform,
            context_paint_transform,
            next_id,
            values,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            bases,
            defer_own_opacity,
            replay_opacity,
        ),
        "polygon" => compile_points_shape(
            el,
            transform,
            context_paint_transform,
            next_id,
            PointsClosure::Closed,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            bases,
            defer_own_opacity,
            replay_opacity,
        ),
        "polyline" => compile_points_shape(
            el,
            transform,
            context_paint_transform,
            next_id,
            PointsClosure::Open,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            bases,
            defer_own_opacity,
            replay_opacity,
        ),
        other => Err(CompileError::UnsupportedElement(other.to_string())),
    }?;
    let outcome = outcome.map(|outcome| ShapeOutcome {
        transformed,
        ..outcome
    });
    Ok(ShapeCompilation {
        outcome,
        marker_positions,
    })
}

/// Rendering attributes that turn a `<tspan>` into more than T4b's flat,
/// same-face, positioned source partition. `x`, `y`, `dx`, and `dy` are
/// consumed separately; everything here remains a child-local refusal even
/// where a shape or the parent `<text>` admits the same spelling.
const TSPAN_RENDERING_ATTRIBUTES_NOT_CONSUMED: &[&str] = &[
    "rotate",
    "textLength",
    "lengthAdjust",
    "xml:space",
    "writing-mode",
    "direction",
    "unicode-bidi",
    "letter-spacing",
    "word-spacing",
    "text-decoration",
    "dominant-baseline",
    "alignment-baseline",
    "baseline-shift",
    "font-variant",
    "font",
    "transform",
    "text-anchor",
    "opacity",
    "fill-opacity",
    "display",
    "visibility",
    "clip-path",
    "mask",
    "filter",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
];

/// One collapsed `<text>` subtree. `owners[0]` is the parent `<text>`; every
/// later owner is one direct `<tspan>`. Tagged byte ranges cover `content`
/// exactly and preserve DOM paint ownership without making the whitespace
/// stage know what paint means.
struct TextSubtree<'d> {
    content: String,
    ranges: Vec<crate::svg_text::TaggedRange<usize>>,
    scalar_owners: Vec<usize>,
    owners: Vec<HtmlElement<'d>>,
    has_tspan: bool,
    whitespace_was_canonical: bool,
}

fn collect_text_subtree<'d>(el: HtmlElement<'d>) -> Result<TextSubtree<'d>, CompileError> {
    let mut owners = vec![el];
    let mut fragments = Vec::<(&str, usize)>::new();
    let mut has_tspan = false;
    for child_id in &el.dom_node().children {
        match &el.dom().node(*child_id).data {
            DemoNodeData::Text(text) => fragments.push((text, 0)),
            DemoNodeData::Element(_) => {
                let child = el
                    .element(*child_id)
                    .expect("an element DOM child has an element handle");
                let tag = child.local_name_string();
                if tag != "tspan" {
                    return Err(CompileError::UnsupportedStyle(format!(
                        "unsupported <{tag}> child inside <text>; T4a admits direct <tspan> text only"
                    )));
                }
                has_tspan = true;
                let owner = owners.len();
                owners.push(child);
                for nested_id in &child.dom_node().children {
                    match &child.dom().node(*nested_id).data {
                        DemoNodeData::Text(text) => fragments.push((text, owner)),
                        DemoNodeData::Element(_) => {
                            let nested = child
                                .element(*nested_id)
                                .expect("an element DOM child has an element handle");
                            return Err(CompileError::UnsupportedStyle(format!(
                                "nested <{}> inside <tspan> is outside the direct-child T4a slice",
                                nested.local_name_string()
                            )));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let raw_content: String = fragments.iter().map(|(text, _)| *text).collect();
    let (content, ranges) = crate::svg_text::collapse_whitespace_tagged(&fragments);
    let scalar_owners = ranges
        .iter()
        .flat_map(|range| {
            content[range.source_utf8.clone()]
                .chars()
                .map(move |_| range.tag)
        })
        .collect::<Vec<_>>();
    debug_assert_eq!(scalar_owners.len(), content.chars().count());
    Ok(TextSubtree {
        whitespace_was_canonical: raw_content == content,
        content,
        ranges,
        scalar_owners,
        owners,
        has_tspan,
    })
}

/// T4b's document-side projection input. Position values index the exact
/// post-collapse scalar stream; shaping chunks are complete UTF-8 coverage
/// and split only where a consumed absolute coordinate starts one.
struct TspanPositioning {
    scalars: Vec<crate::svg_text::ScalarPosition>,
    shaping_chunks: Vec<std::ops::Range<usize>>,
}

/// Parse one T4b `<tspan>` positioning attribute as a complete unitless SVG
/// number list. The ordered parser is the same Blink-shaped decimal route
/// used by the path vocabulary, so no raw Rust `f32` alias can enter this
/// geometry. Length units and percentages remain focused refusals until their
/// own font/viewport basis rung; malformed lists over-refuse rather than
/// silently falling back to the absent value Chromium uses.
fn tspan_position_list(
    owner: HtmlElement<'_>,
    name: &str,
) -> Result<Option<Vec<f32>>, CompileError> {
    let Some(raw) = get_attr(owner, name) else {
        return Ok(None);
    };
    crate::svg_number_list::parse(&raw)
        .map(Some)
        .ok_or_else(|| {
            CompileError::UnsupportedStyle(format!(
                "<tspan> {name}={raw:?} is outside T4b's complete unitless SVG-number-list grammar; length units, percentages, and malformed lists remain refused"
            ))
        })
}

fn collect_tspan_positioning(subtree: &TextSubtree<'_>) -> Result<TspanPositioning, CompileError> {
    let mut scalars = vec![crate::svg_text::ScalarPosition::default(); subtree.scalar_owners.len()];
    let mut any_consumed = false;

    for (owner_index, owner) in subtree.owners.iter().copied().enumerate().skip(1) {
        let owner_scalars = subtree
            .scalar_owners
            .iter()
            .enumerate()
            .filter_map(|(scalar_index, owner)| (*owner == owner_index).then_some(scalar_index))
            .collect::<Vec<_>>();
        for name in ["x", "y", "dx", "dy"] {
            let Some(values) = tspan_position_list(owner, name)? else {
                continue;
            };
            for (scalar_index, value) in owner_scalars.iter().copied().zip(values) {
                if !value.is_finite()
                    || value.fract() != 0.0
                    || !(-WEB_USED_LENGTH_MAX..=WEB_USED_LENGTH_MAX).contains(&value)
                {
                    return Err(CompileError::UnsupportedStyle(format!(
                        "positioned <tspan> {name} value {value} is outside T4b's finite integral text-geometry domain"
                    )));
                }
                let position = &mut scalars[scalar_index];
                match name {
                    "x" => position.x = Some(value),
                    "y" => position.y = Some(value),
                    "dx" => position.dx = Some(value),
                    "dy" => position.dy = Some(value),
                    _ => unreachable!("the position attribute set is closed"),
                }
                any_consumed = true;
            }
        }
    }

    if any_consumed && !subtree.whitespace_was_canonical {
        return Err(CompileError::UnsupportedStyle(
            "positioned <tspan> text must already be in canonical collapsed-space form; list ownership across discarded whitespace remains outside T4b"
                .to_string(),
        ));
    }

    let scalar_offsets = subtree.content.char_indices().collect::<Vec<_>>();
    for (scalar_index, &(byte_index, character)) in scalar_offsets.iter().enumerate() {
        if matches!(character, '\u{0301}' | '\u{030b}') && scalars[scalar_index].starts_chunk() {
            return Err(CompileError::UnsupportedStyle(format!(
                "absolute <tspan> positioning at combining mark {character:?} (source byte {byte_index}) needs middle-character chunk transfer and remains outside T4b"
            )));
        }
    }

    let mut boundaries = vec![0usize];
    boundaries.extend(
        scalar_offsets
            .iter()
            .enumerate()
            .skip(1)
            .filter_map(|(index, (byte, _))| scalars[index].starts_chunk().then_some(*byte)),
    );
    boundaries.push(subtree.content.len());
    let shaping_chunks = boundaries
        .windows(2)
        .filter_map(|pair| (pair[0] < pair[1]).then_some(pair[0]..pair[1]))
        .collect();

    Ok(TspanPositioning {
        scalars,
        shaping_chunks,
    })
}

struct TextFontRequest {
    families: Vec<textlayout::FontFamily>,
    face_descriptor: textlayout::StaticFaceDescriptor,
    size: f32,
}

fn text_font_request(el: HtmlElement<'_>) -> Result<TextFontRequest, CompileError> {
    let data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    let style: &ComputedValues = data.styles.primary();
    let font = style.get_font();
    let size = font.font_size.used_size().px();
    let families = font
        .font_family
        .families
        .iter()
        .map(|family| match family {
            SingleFontFamily::FamilyName(name) => {
                textlayout::FontFamily::named(name.name.to_string())
            }
            SingleFontFamily::Generic(generic) => {
                textlayout::FontFamily::generic(generic_font_family_name(*generic))
            }
        })
        .collect();
    let computed_weight = font.font_weight.value();
    if !computed_weight.is_finite() || computed_weight.fract() != 0.0 {
        return Err(CompileError::UnsupportedStyle(format!(
            "computed font-weight {computed_weight} is outside T5b's integral static face-descriptor profile"
        )));
    }
    let weight = textlayout::FontWeight::new(computed_weight as u16).map_err(|error| {
        CompileError::UnsupportedStyle(format!(
            "computed {error}; T5b carries only exact static face descriptors"
        ))
    })?;
    let stretch = match font.font_stretch {
        StyloFontStretch::ULTRA_CONDENSED => textlayout::FontStretch::UltraCondensed,
        StyloFontStretch::EXTRA_CONDENSED => textlayout::FontStretch::ExtraCondensed,
        StyloFontStretch::CONDENSED => textlayout::FontStretch::Condensed,
        StyloFontStretch::SEMI_CONDENSED => textlayout::FontStretch::SemiCondensed,
        StyloFontStretch::NORMAL => textlayout::FontStretch::Normal,
        StyloFontStretch::SEMI_EXPANDED => textlayout::FontStretch::SemiExpanded,
        StyloFontStretch::EXPANDED => textlayout::FontStretch::Expanded,
        StyloFontStretch::EXTRA_EXPANDED => textlayout::FontStretch::ExtraExpanded,
        StyloFontStretch::ULTRA_EXPANDED => textlayout::FontStretch::UltraExpanded,
        value => {
            return Err(CompileError::UnsupportedStyle(format!(
                "computed font-stretch {value:?} is outside T5b's nine exact static face-descriptor points"
            )));
        }
    };
    let face_style = match font.font_style {
        StyloFontStyle::NORMAL => textlayout::FontStyle::Normal,
        StyloFontStyle::ITALIC => textlayout::FontStyle::Italic,
        value => {
            return Err(CompileError::UnsupportedStyle(format!(
                "computed font-style {value:?} is outside T5b's normal/italic static face-descriptor profile"
            )));
        }
    };
    drop(data);
    Ok(TextFontRequest {
        families,
        face_descriptor: textlayout::StaticFaceDescriptor::new(weight, stretch, face_style),
        size,
    })
}

fn generic_font_family_name(family: GenericFontFamily) -> &'static str {
    match family {
        GenericFontFamily::None => "none",
        GenericFontFamily::Serif => "serif",
        GenericFontFamily::SansSerif => "sans-serif",
        GenericFontFamily::Monospace => "monospace",
        GenericFontFamily::Cursive => "cursive",
        GenericFontFamily::Fantasy => "fantasy",
        GenericFontFamily::SystemUi => "system-ui",
    }
}

/// One document-side paint selection carried by a source-run tag. The tag's
/// integer is its index in the selection table; `textlayout` never sees or
/// interprets either the element or the paint.
struct TextPaintSelection<'d> {
    owner: HtmlElement<'d>,
    paints: PaintStack,
}

#[allow(clippy::too_many_arguments)]
fn tspan_paint_selection<'d>(
    owner: HtmlElement<'d>,
    is_tspan: bool,
    parent_families: &[textlayout::FontFamily],
    parent_face_descriptor: textlayout::StaticFaceDescriptor,
    parent_font_size: f32,
    servers: &PaintServers<'d>,
    patterns: &PatternCompiler<'d>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'d>],
    context_paint_transform: AffineTransform,
    bases: PercentBases,
) -> Result<PaintStack, CompileError> {
    if is_tspan {
        // The child patrol keeps every unconsumed shaping, axis, and effect
        // spelling transactional while T4b consumes its four position lists.
        patrol_rendering_attributes(owner, "tspan", TSPAN_RENDERING_ATTRIBUTES_NOT_CONSUMED)?;
        patrol_style_attribute(owner, "tspan")?;
        patrol_text_face_descriptor_attributes(owner, "tspan")?;
        if let Some(value) = get_attr(owner, "font-size")
            && let Some(reason) = text_font_size_source_refusal(&value, true)
        {
            return Err(CompileError::UnsupportedStyle(format!("<tspan> {reason}")));
        }
        if let Some(style) = get_attr(owner, "style")
            && let Some(reason) = text_css_source_refusal(&style)
        {
            return Err(CompileError::UnsupportedStyle(format!("<tspan> {reason}")));
        }
        let patrol = patrol_computed_style(owner, false)?;
        if patrol.disposition != RenderDisposition::Renders {
            return Err(CompileError::UnsupportedStyle(
                "paint-only <tspan> must participate visibly; display and visibility changes are outside T4a"
                    .to_string(),
            ));
        }
        if patrol.opacity != 1.0 {
            return Err(CompileError::UnsupportedStyle(
                "paint-only <tspan> opacity must remain 1; child compositing is outside T4a"
                    .to_string(),
            ));
        }
        if element_has_computed_transform(owner)? {
            return Err(CompileError::UnsupportedStyle(
                "paint-only <tspan> transform must remain none".to_string(),
            ));
        }
        let request = text_font_request(owner)?;
        if request.families != parent_families
            || request.face_descriptor != parent_face_descriptor
            || request.size.to_bits() != parent_font_size.to_bits()
        {
            return Err(CompileError::UnsupportedStyle(format!(
                "paint-only <tspan> resolves font families {:?}, face {:?}, at {}px, but its parent run resolves {parent_families:?}, face {parent_face_descriptor:?}, at {parent_font_size}px",
                request.families, request.face_descriptor, request.size
            )));
        }
        if resolve_stroke(
            owner,
            "tspan",
            None,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            Rectangle::from_xywh(0.0, 0.0, 1.0, 1.0),
            context_paint_transform,
            bases,
            1.0,
        )?
        .stroke
        .is_some()
        {
            return Err(CompileError::UnsupportedStroke(
                "stroke on paint-only <tspan> is outside T4a".to_string(),
            ));
        }
    }

    // T4a admits paint ownership, not text paint-server geometry or alpha
    // ordering. Check the computed kind as well as the resolved stack so a
    // degenerate gradient that happens to become one solid cannot sneak into
    // the direct-solid claim.
    let computed = computed_paint(owner, PaintProperty::Fill)?;
    if !matches!(computed.kind, SVGPaintKind::Color(_)) {
        return Err(CompileError::UnsupportedFill(
            "paint-only <tspan> runs require a direct solid fill; none, context paint, and paint servers remain outside T4a"
                .to_string(),
        ));
    }
    let fill = resolve_fill(
        owner,
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        Rectangle::from_xywh(0.0, 0.0, 1.0, 1.0),
        context_paint_transform,
        bases,
        1.0,
    )?;
    let opaque_solid = fill.opacity_pass
        && fill.paints.pattern().is_none()
        && fill.paints.len() == 1
        && fill.paints.alpha_factor() == PaintAlphaFactor::IDENTITY
        && fill
            .paints
            .iter()
            .next()
            .and_then(cg::Paint::solid_color)
            .is_some_and(|color| color.a == 255);
    if !opaque_solid {
        return Err(CompileError::UnsupportedFill(
            "paint-only <tspan> runs require one opaque direct solid fill; transparent fills and fill opacity remain outside T4a"
                .to_string(),
        ));
    }
    Ok(fill.paints)
}

#[allow(clippy::too_many_arguments)]
fn compile_tspan_text(
    subtree: TextSubtree<'_>,
    families: Vec<textlayout::FontFamily>,
    face_descriptor: textlayout::StaticFaceDescriptor,
    font_size: f32,
    x: f32,
    y: f32,
    anchor: crate::svg_text::Anchor,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    replay_opacity: f32,
    fonts: &textlayout::Environment,
) -> Result<Option<ShapeOutcome>, CompileError> {
    let positioning = collect_tspan_positioning(&subtree)?;
    let mut owner_paints = Vec::with_capacity(subtree.owners.len());
    for (index, owner) in subtree.owners.iter().copied().enumerate() {
        owner_paints.push(tspan_paint_selection(
            owner,
            index != 0,
            &families,
            face_descriptor,
            font_size,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            context_paint_transform,
            bases,
        )?);
    }

    // Equal resolved paints share one opaque tag even across distinct DOM
    // owners. Source coverage remains exact; only an irrelevant wrapper
    // boundary disappears. This keeps a same-paint <tspan> byte-equivalent to
    // flat text while unlike paints retain painter order.
    let mut selections = Vec::<TextPaintSelection<'_>>::new();
    let mut tagged_ranges = Vec::<(std::ops::Range<usize>, usize)>::new();
    for range in subtree.ranges {
        let owner = subtree.owners[range.tag];
        let paints = &owner_paints[range.tag];
        let selection = selections
            .iter()
            .position(|selection| selection.paints == *paints)
            .unwrap_or_else(|| {
                selections.push(TextPaintSelection {
                    owner,
                    paints: paints.clone(),
                });
                selections.len() - 1
            });
        if let Some((prior, prior_selection)) = tagged_ranges.last_mut()
            && *prior_selection == selection
            && prior.end == range.source_utf8.start
        {
            prior.end = range.source_utf8.end;
        } else {
            tagged_ranges.push((range.source_utf8, selection));
        }
    }
    let source_runs = tagged_ranges
        .into_iter()
        .map(|(source_utf8, selection)| {
            let tag = u32::try_from(selection).map_err(|_| {
                CompileError::UnsupportedStyle(
                    "paint-only <tspan> selection count exceeds the source-run tag domain"
                        .to_string(),
                )
            })?;
            Ok(textlayout::SourceRun::new(
                source_utf8,
                textlayout::SourceRunTag::new(tag),
            ))
        })
        .collect::<Result<Vec<_>, CompileError>>()?;
    let attributed = textlayout::AttributedText::new(
        subtree.content,
        textlayout::Style {
            families,
            face_descriptor,
            size: font_size,
        },
        source_runs,
    )
    .with_shaping_chunks(
        positioning
            .shaping_chunks
            .into_iter()
            .map(textlayout::ShapingChunk::new)
            .collect(),
    );
    let paths = crate::svg_text::resolve_positioned_tagged_text_paths(
        attributed,
        &positioning.scalars,
        x,
        y,
        anchor,
        fonts,
    )
    .map_err(|error| CompileError::UnsupportedStyle(error.to_string()))?;
    if paths.is_empty() {
        return Ok(None);
    }

    if replay_opacity == 0.0 {
        return Ok(Some(ShapeOutcome {
            nodes: Vec::new(),
            draws: 0,
            opacity_passes: 0,
            scope_opacity: None,
            has_opacity: true,
            has_geometry: true,
            transformed: false,
            omitted_stroke_extent: false,
            omitted_local_stroke_width: None,
            unresolved_fill_source_extent: false,
        }));
    }
    let one_pass_fold = (replay_opacity < 1.0 && paths.len() == 1).then_some(replay_opacity);
    let scope_opacity = (replay_opacity < 1.0 && paths.len() > 1).then_some(replay_opacity);
    let opacity_passes = paths.len();
    let mut nodes = Vec::with_capacity(paths.len());
    for tagged in paths {
        let selection = selections
            .get(tagged.tag.value() as usize)
            .expect("textlayout returns only supplied source-run tags");
        let rect = tagged.path.local_bounds();
        let paints = if let Some(opacity) = one_pass_fold {
            resolve_fill(
                selection.owner,
                servers,
                patterns,
                active_patterns,
                paint_contexts,
                rect,
                context_paint_transform,
                bases,
                opacity,
            )?
            .paints
        } else {
            selection.paints.clone()
        };
        let visual_id = *next_id + 1;
        *next_id += 1;
        nodes.push(FrameNode {
            owner: VisualRef::new(Identity::new(visual_id), Provenance::new(visual_id)),
            transform: viewport,
            geometry: Geometry::Path(Arc::new(tagged.path)),
            bounds: math2::rect_transform(rect, &viewport),
            paints,
            stroke: None,
        });
    }
    Ok(Some(ShapeOutcome {
        draws: nodes.len(),
        nodes,
        opacity_passes,
        scope_opacity,
        has_opacity: replay_opacity < 1.0,
        has_geometry: true,
        transformed: false,
        omitted_stroke_extent: false,
        omitted_local_stroke_width: None,
        unresolved_fill_source_extent: false,
    }))
}

/// Compile one `<text>` element: the document's run, resolved once by the
/// text oracle and lowered as the resolved contract's path facts.
///
/// No font identity crosses into the contract — the glyphs arrive as
/// outlines, which keeps the resolved frame glyphless. Once the posture that
/// left the D-M shaped-text join undecided, this is now what the taken low
/// join mandates: the contract carries no text fact and no resource
/// reference, and promoting one is a registered re-opening (see
/// [the text-stage evidence](../../../../docs/wg/consolidation/n0-join-point.md#the-text-stage-evidence)).
/// The run is admitted only inside the
/// ratified numeric domain, so a construct Chromium would snap refuses by
/// name here instead.
#[allow(clippy::too_many_arguments)]
fn compile_text(
    el: HtmlElement<'_>,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    values: &EffectiveValues,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    defer_own_opacity: bool,
    replay_opacity: f32,
    fonts: &textlayout::Environment,
) -> Result<Option<ShapeOutcome>, CompileError> {
    patrol_rendering_attributes(el, "text", TEXT_RENDERING_ATTRIBUTES_NOT_CONSUMED)?;
    patrol_style_attribute(el, "text")?;
    let patrol = patrol_computed_style(el, true)?;
    match patrol.disposition {
        RenderDisposition::Renders => {}
        RenderDisposition::HiddenPaint | RenderDisposition::PrunedSubtree => return Ok(None),
    }
    patrol_text_authored_semantics(el)?;
    // A stroked run strokes glyph outlines, whose edges leave the admitted
    // numeric domain — the byte-exact gate could not hold. It refuses by
    // name rather than painting a fill-only approximation.
    if resolve_stroke(
        el,
        "text",
        None,
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        Rectangle::from_xywh(0.0, 0.0, 1.0, 1.0),
        context_paint_transform,
        bases,
        1.0,
    )?
    .stroke
    .is_some()
    {
        return Err(CompileError::UnsupportedStroke(
            "stroke on <text> is outside the admitted text slice".to_string(),
        ));
    }

    // Character data and direct `<tspan>` text form one whitespace and
    // shaping continuum. Comments split DOM text nodes but contribute no
    // source; nested elements remain transactional refusals.
    let subtree = collect_text_subtree(el)?;
    let content = &subtree.content;
    if !content.is_empty() {
        patrol_text_final_ctm(viewport)?;
    }

    let x = geometry_attr_f32(el, "x", values, bases)?.unwrap_or(0.0);
    let y = geometry_attr_f32(el, "y", values, bases)?.unwrap_or(0.0);
    let anchor = match get_attr(el, "text-anchor") {
        Some(value) => crate::svg_text::Anchor::parse(&value).ok_or_else(|| {
            CompileError::UnsupportedStyle(format!(
                "text-anchor \"{value}\" is not an admitted keyword"
            ))
        })?,
        None => crate::svg_text::Anchor::Start,
    };

    // Preserve the complete computed preference order. `textlayout` owns
    // declared-environment selection and the typed generic/miss boundaries.
    let request = text_font_request(el)?;

    if subtree.has_tspan {
        if patrol.opacity != 1.0 {
            return Err(CompileError::UnsupportedStyle(
                "<text> opacity over paint-only <tspan> runs is outside T4a".to_string(),
            ));
        }
        return compile_tspan_text(
            subtree,
            request.families,
            request.face_descriptor,
            request.size,
            x,
            y,
            anchor,
            viewport,
            context_paint_transform,
            next_id,
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            bases,
            replay_opacity,
            fonts,
        );
    }

    let path = crate::svg_text::resolve_text_path(
        content,
        request.families,
        request.face_descriptor,
        request.size,
        x,
        y,
        anchor,
        fonts,
    )
    .map_err(|error| CompileError::UnsupportedStyle(error.to_string()))?;
    let Some(path) = path else {
        // A run that resolves to no ink is an admitted nothing, not a node.
        return Ok(None);
    };

    shape_node(
        el,
        Geometry::Path(std::sync::Arc::new(path)),
        viewport,
        context_paint_transform,
        next_id,
        Strokable::RenderingDisabled,
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        bases,
        if defer_own_opacity {
            1.0
        } else {
            patrol.opacity
        },
        replay_opacity,
        false,
        true,
    )
    .map(Some)
}

fn compile_rect(
    el: HtmlElement<'_>,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    values: &EffectiveValues,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    defer_own_opacity: bool,
    replay_opacity: f32,
) -> Result<Option<ShapeOutcome>, CompileError> {
    patrol_rendering_attributes(el, "rect", &[])?;
    patrol_style_attribute(el, "rect")?;
    let patrol = patrol_computed_style(el, true)?;
    match patrol.disposition {
        RenderDisposition::Renders => {}
        // A hidden or display-pruned shape is Chromium's correct nothing —
        // admitted, and not a node.
        RenderDisposition::HiddenPaint | RenderDisposition::PrunedSubtree => return Ok(None),
    }
    let x = geometry_attr_f32(el, "x", values, bases)?.unwrap_or(0.0);
    let y = geometry_attr_f32(el, "y", values, bases)?.unwrap_or(0.0);
    let w = box_extent(geometry_attr_f32(el, "width", values, bases)?.unwrap_or(0.0));
    let h = box_extent(geometry_attr_f32(el, "height", values, bases)?.unwrap_or(0.0));
    let has_geometry = w > 0.0 && h > 0.0;
    let rect = Rectangle::from_xywh(x, y, w, h);
    let geometry = match rect_corner_radii(el, values, bases, w, h)? {
        Some((rx, ry)) => Geometry::Path(Arc::new(rounded_rect_path(rect, rx, ry)?)),
        None => Geometry::Rect(rect),
    };
    shape_node(
        el,
        geometry,
        viewport,
        context_paint_transform,
        next_id,
        box_strokable(w, h),
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        bases,
        if defer_own_opacity {
            1.0
        } else {
            patrol.opacity
        },
        replay_opacity,
        false,
        has_geometry,
    )
    .map(Some)
}

/// Build the circle's local ellipse box only when every scalar the frame and
/// its corner expansion will observe remains finite. Checking the authored
/// radius alone is insufficient: doubling a finite radius, or adding that
/// diameter back to the finite origin, can overflow.
fn circle_geometry_rect(cx: f32, cy: f32, r: f32) -> Result<Rectangle, CompileError> {
    let x = cx - r;
    let y = cy - r;
    let diameter = r * 2.0;
    let right = x + diameter;
    let bottom = y + diameter;
    if [cx, cy, r, x, y, diameter, right, bottom]
        .into_iter()
        .all(f32::is_finite)
    {
        Ok(Rectangle::from_xywh(x, y, diameter, diameter))
    } else {
        Err(CompileError::UnsupportedGeometry(
            "circle bounds exceed the finite frame range".to_string(),
        ))
    }
}

fn compile_circle(
    el: HtmlElement<'_>,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    values: &EffectiveValues,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    defer_own_opacity: bool,
    replay_opacity: f32,
) -> Result<Option<ShapeOutcome>, CompileError> {
    patrol_rendering_attributes(el, "circle", &[])?;
    patrol_style_attribute(el, "circle")?;
    let patrol = patrol_computed_style(el, false)?;
    match patrol.disposition {
        RenderDisposition::Renders => {}
        // A hidden or display-pruned shape is Chromium's correct nothing —
        // admitted, and not a node.
        RenderDisposition::HiddenPaint | RenderDisposition::PrunedSubtree => return Ok(None),
    }
    // SVG2 §10.3: a negative `r` is invalid and must be ignored, and a
    // computed value of zero disables rendering. Negative, zero, and missing
    // radii therefore remove the element from the rendered tree — they are
    // admitted honest nothings, never clamped into a drawable radius and
    // never materialized as zero-extent frame nodes.
    let Some(r) = geometry_attr_f32(el, "r", values, bases)?.filter(|r| *r > 0.0) else {
        return Ok(None);
    };
    let cx = geometry_attr_f32(el, "cx", values, bases)?.unwrap_or(0.0);
    let cy = geometry_attr_f32(el, "cy", values, bases)?.unwrap_or(0.0);
    let rect = circle_geometry_rect(cx, cy, r)?;
    shape_node(
        el,
        Geometry::Ellipse(rect),
        viewport,
        context_paint_transform,
        next_id,
        box_strokable(r, r),
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        bases,
        if defer_own_opacity {
            1.0
        } else {
            patrol.opacity
        },
        replay_opacity,
        false,
        true,
    )
    .map(Some)
}

fn compile_ellipse(
    el: HtmlElement<'_>,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    values: &EffectiveValues,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    defer_own_opacity: bool,
    replay_opacity: f32,
) -> Result<Option<ShapeOutcome>, CompileError> {
    patrol_rendering_attributes(el, "ellipse", &[])?;
    patrol_style_attribute(el, "ellipse")?;
    let patrol = patrol_computed_style(el, false)?;
    match patrol.disposition {
        RenderDisposition::Renders => {}
        // A hidden or display-pruned shape is Chromium's correct nothing —
        // admitted, and not a node.
        RenderDisposition::HiddenPaint | RenderDisposition::PrunedSubtree => return Ok(None),
    }
    let cx = geometry_attr_f32(el, "cx", values, bases)?.unwrap_or(0.0);
    let cy = geometry_attr_f32(el, "cy", values, bases)?.unwrap_or(0.0);
    // SVG2 §10.4: `rx`/`ry` initially `auto`; a negative value is invalid
    // and must be ignored, which Chromium treats as `auto` (frozen donor's
    // Chrome-confirmed reading, re-proved against Chromium 148: a single
    // negative radius adopts the other axis). `auto` adopts the other
    // radius; both `auto` resolve to zero; zero on either axis disables
    // rendering — the zero-extent oval below paints nothing.
    let rx = ellipse_radius(el, "rx", values, bases)?;
    let ry = ellipse_radius(el, "ry", values, bases)?;
    let (rx, ry) = match (rx, ry) {
        (Some(rx), Some(ry)) => (rx, ry),
        (Some(rx), None) => (rx, rx),
        (None, Some(ry)) => (ry, ry),
        (None, None) => (0.0, 0.0),
    };
    let has_geometry = rx > 0.0 && ry > 0.0;
    let rect = Rectangle::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0);
    shape_node(
        el,
        Geometry::Ellipse(rect),
        viewport,
        context_paint_transform,
        next_id,
        box_strokable(rx, ry),
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        bases,
        if defer_own_opacity {
            1.0
        } else {
            patrol.opacity
        },
        replay_opacity,
        false,
        has_geometry,
    )
    .map(Some)
}

/// Compile a `<path>`: the SVG path-data grammar into the resolved
/// contract's canonical command stream, under the cascaded fill rule.
///
/// `d` is the only geometry `<path>` carries — no lengths, so no percentage
/// basis to reject — and it is deliberately not read through
/// [`EffectiveValues`]: the closed sampling inventory covers scalar `x` on a
/// `<rect>`, and `d` is neither a scalar nor on the inventory.
///
/// A `d` that draws nothing — absent, empty, `none`'s effect, or contours that
/// only move — resolves to no node. SVG renders nothing for it, and no visual
/// fact is the honest way to carry nothing.
fn compile_path(
    el: HtmlElement<'_>,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    commands: Vec<rframe::PathCommand>,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    defer_own_opacity: bool,
    replay_opacity: f32,
) -> Result<Option<ShapeOutcome>, CompileError> {
    patrol_rendering_attributes(el, "path", &[])?;
    patrol_style_attribute(el, "path")?;
    let patrol = patrol_computed_style(el, false)?;
    match patrol.disposition {
        RenderDisposition::Renders => {}
        // A hidden or display-pruned shape is Chromium's correct nothing —
        // admitted, and not a node.
        RenderDisposition::HiddenPaint | RenderDisposition::PrunedSubtree => return Ok(None),
    }
    if commands.is_empty() {
        return Ok(None);
    }
    let path = PathData::new(commands, resolve_fill_rule(el)?).map_err(|error| {
        // The producer normalizes into the contract's canonical form, so a
        // rejection here is this compiler's bug, not the document's. Refuse
        // by name rather than paint something the contract would not admit.
        CompileError::BadPathData {
            element: "path".to_string(),
            offset: 0,
            excerpt: error.to_string(),
        }
    })?;
    shape_node(
        el,
        Geometry::Path(Arc::new(path)),
        viewport,
        context_paint_transform,
        next_id,
        Strokable::Yes,
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        bases,
        if defer_own_opacity {
            1.0
        } else {
            patrol.opacity
        },
        replay_opacity,
        false,
        true,
    )
    .map(Some)
}

/// Compile a `<line>` — as a two-command path, not a geometry kind of its own.
///
/// A line is a stroke-only shape: SVG gives it no interior, and Chromium paints
/// nothing for a filled `<line>` with no stroke (measured). A two-point path
/// carries exactly that — its fill has zero area and paints nothing — and
/// Chromium's `<line>` is **byte-identical** to the equivalent `<path>`
/// (measured), so the contract needs no line variant and the cap, join and
/// zero-length rules come out identical for free.
///
/// `x1`/`y1`/`x2`/`y2` default to zero, which makes a bare `<line>` a
/// zero-length segment: nothing under a butt cap, a dot under a round or square
/// one (measured). That is why the path normalization keeps a zero-length
/// segment.
fn compile_line(
    el: HtmlElement<'_>,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    values: &EffectiveValues,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    defer_own_opacity: bool,
    replay_opacity: f32,
) -> Result<Option<ShapeOutcome>, CompileError> {
    patrol_rendering_attributes(el, "line", &[])?;
    patrol_style_attribute(el, "line")?;
    let patrol = patrol_computed_style(el, false)?;
    match patrol.disposition {
        RenderDisposition::Renders => {}
        // A hidden or display-pruned shape is Chromium's correct nothing —
        // admitted, and not a node.
        RenderDisposition::HiddenPaint | RenderDisposition::PrunedSubtree => return Ok(None),
    }
    let x1 = geometry_attr_f32(el, "x1", values, bases)?.unwrap_or(0.0);
    let y1 = geometry_attr_f32(el, "y1", values, bases)?.unwrap_or(0.0);
    let x2 = geometry_attr_f32(el, "x2", values, bases)?.unwrap_or(0.0);
    let y2 = geometry_attr_f32(el, "y2", values, bases)?.unwrap_or(0.0);
    let path = PathData::new(
        vec![
            rframe::PathCommand::MoveTo { x: x1, y: y1 },
            rframe::PathCommand::LineTo { x: x2, y: y2 },
        ],
        FillRule::NonZero,
    )
    .map_err(|error| CompileError::UnsupportedStroke(error.to_string()))?;
    shape_node(
        el,
        Geometry::Path(Arc::new(path)),
        viewport,
        context_paint_transform,
        next_id,
        Strokable::Yes,
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        bases,
        if defer_own_opacity {
            1.0
        } else {
            patrol.opacity
        },
        replay_opacity,
        true,
        true,
    )
    .map(Some)
}

/// Whether a points shape closes its contour: the one semantic difference
/// between `<polygon>` and `<polyline>`. Everything else — the `points`
/// grammar, the fill (an open contour fills as if closed, so a filled
/// polyline and the same polygon paint identical interiors), the patrols —
/// is shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PointsClosure {
    /// `<polygon>`: the contour closes, so its stroke paints the closing
    /// segment and a single-point polygon is the zero-length *closed*
    /// contour whose cap paints a dot (measured: Chromium renders
    /// `points="32,32"` under a square cap exactly as `M32 32Z`).
    Closed,
    /// `<polyline>`: the contour stays open — no closing stroke segment,
    /// and a single-point polyline is a neutral move-only contour that
    /// paints nothing under any cap (measured).
    Open,
}

/// Compile a `<polygon>` or `<polyline>` — as a line-segment path, not a
/// geometry kind of its own, exactly as `<line>` lowers.
///
/// The `points` list maps to `MoveTo` + `LineTo`* (+ `Close` for a
/// polygon). A final unmatched x coordinate is dropped after retaining every
/// complete pair; any lexical or numeric parse error clears the list. A
/// missing or empty list is valid and renders nothing, like an empty `d`.
fn compile_points_shape(
    el: HtmlElement<'_>,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    closure: PointsClosure,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    defer_own_opacity: bool,
    replay_opacity: f32,
) -> Result<Option<ShapeOutcome>, CompileError> {
    let element = match closure {
        PointsClosure::Closed => "polygon",
        PointsClosure::Open => "polyline",
    };
    patrol_rendering_attributes(el, element, &[])?;
    patrol_style_attribute(el, element)?;
    let patrol = patrol_computed_style(el, false)?;
    match patrol.disposition {
        RenderDisposition::Renders => {}
        // A hidden or display-pruned shape is Chromium's correct nothing —
        // admitted, and not a node.
        RenderDisposition::HiddenPaint | RenderDisposition::PrunedSubtree => return Ok(None),
    }
    let points = get_attr(el, "points")
        .map(|value| crate::svg_path::parse_points(&value))
        .unwrap_or_default();
    let Some(((first_x, first_y), rest)) = points.split_first() else {
        return Ok(None);
    };
    // A single-point polyline is a neutral move-only contour: it paints
    // nothing under any cap (measured), exactly as the path grammar's
    // lone moveto does, so it is admitted and is not a node.
    if rest.is_empty() && closure == PointsClosure::Open {
        return Ok(None);
    }
    let mut commands = Vec::with_capacity(points.len() + 2);
    commands.push(rframe::PathCommand::MoveTo {
        x: *first_x,
        y: *first_y,
    });
    // A single-point polygon is the zero-length *closed* contour, which
    // the contract carries only in its canonical `M x y L x y Z`
    // spelling — the same resolution the path grammar applies to
    // `M x y Z`, and the cap decides whether it paints (measured).
    if rest.is_empty() {
        commands.push(rframe::PathCommand::LineTo {
            x: *first_x,
            y: *first_y,
        });
    }
    for (x, y) in rest {
        commands.push(rframe::PathCommand::LineTo { x: *x, y: *y });
    }
    if closure == PointsClosure::Closed {
        commands.push(rframe::PathCommand::Close);
    }
    let path = PathData::new(commands, resolve_fill_rule(el)?).map_err(|error| {
        // The producer normalizes into the contract's canonical form, so a
        // rejection here is this compiler's bug, not the document's.
        CompileError::BadPathData {
            element: element.to_string(),
            offset: 0,
            excerpt: error.to_string(),
        }
    })?;
    shape_node(
        el,
        Geometry::Path(Arc::new(path)),
        viewport,
        context_paint_transform,
        next_id,
        Strokable::Yes,
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        bases,
        if defer_own_opacity {
            1.0
        } else {
            patrol.opacity
        },
        replay_opacity,
        false,
        true,
    )
    .map(Some)
}

/// The cascaded `fill-rule` — which regions of a self-overlapping path the
/// fill covers. Read as a typed computed value like `fill`, so the SVG2
/// precedence (presentation attribute below author rules), inheritance
/// through containers, and CSS keyword case-insensitivity all come from the
/// one cascade rather than from an attribute parse here.
fn resolve_fill_rule(el: HtmlElement<'_>) -> Result<FillRule, CompileError> {
    let data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    let style: &ComputedValues = data.styles.primary();
    Ok(match style.clone_fill_rule() {
        StyloFillRule::Nonzero => FillRule::NonZero,
        StyloFillRule::Evenodd => FillRule::EvenOdd,
    })
}

/// A box primitive's two extents decide whether it renders at all, and a
/// negative extent is one of the ways it does not.
///
/// A negative `width`/`height` is an error that disables rendering of the
/// element, and Chromium renders the rest of the document around it (measured:
/// a sibling still paints). So the extent is clamped to zero rather than
/// carried negative — a negative extent would reach the downstream's geometry
/// validation and abort the whole render with an internal message naming no
/// element, which is exactly what best-effort exists to prevent.
fn box_extent(value: f32) -> f32 {
    value.max(0.0)
}

fn box_strokable(width: f32, height: f32) -> Strokable {
    if width > 0.0 && height > 0.0 {
        Strokable::Yes
    } else {
        Strokable::RenderingDisabled
    }
}

/// Whether a shape can carry a stroke at all.
///
/// A `<rect>` with a zero `width`/`height`, or a `<circle>`/`<ellipse>` with a
/// zero radius, **disables rendering of the element** — not just its fill.
/// Chromium paints nothing for a zero-extent *stroked* rect (measured), while a
/// naive stroke of a zero-extent box would draw a line. A path is different: a
/// zero-extent path is a zero-length segment, which strokes as a cap-shaped
/// dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strokable {
    Yes,
    /// A box primitive with a non-positive extent: admitted, and it paints
    /// nothing at all.
    RenderingDisabled,
}

/// One compiled shape plus the facts the group-scope rung's walk decides
/// with: its visible and structural paint passes, whether its own opacity
/// needs an isolated layer, and whether prior opacity or a transform sits on
/// it.
struct ShapeCompilation {
    outcome: Option<ShapeOutcome>,
    marker_positions: Vec<crate::svg_path::MarkerPosition>,
}

struct ShapeOutcome {
    /// The resolved geometry nodes. Ordinary shapes emit one. A source leaf
    /// may emit several painter-adjacent nodes only when one source-level
    /// geometry resolution assigns disjoint paint ownership (SVG text runs).
    /// Paintless geometry remains an empty-painted node because context-paint
    /// and singular-transform consumers still need its box; zero element
    /// opacity is the one route that removes it visually.
    nodes: Vec<FrameNode>,
    /// Visible paint passes the node draws (fill + stroke).
    draws: usize,
    /// Structural paint passes Chromium's element-opacity fold observes.
    opacity_passes: usize,
    /// A selected stroke can enlarge Chromium's drawable bounds without a
    /// paint pass. Keep this separate from opacity-fold participation.
    omitted_stroke_extent: bool,
    omitted_local_stroke_width: Option<f32>,
    /// A non-stopless server resolved to no fill. Its opacity pass does not
    /// establish blend-source membership; retain the named source patrol.
    unresolved_fill_source_extent: bool,
    /// The shape's own opacity composites fill and stroke through one
    /// isolated layer — the walk wraps the node in a scope.
    scope_opacity: Option<f32>,
    /// A non-identity element-opacity stage landed on this geometry.
    has_opacity: bool,
    /// The element has non-pruned geometry for Chromium's opacity fold. A
    /// zero-extent box may still retain an empty frame node without setting
    /// this fact.
    has_geometry: bool,
    /// The element's computed `transform` is not `none` (breaks an
    /// enclosing one-pass route). Set by [`compile_shape`].
    transformed: bool,
}

/// One of SVG's three paint operations. This stays producer-private: marker
/// syntax and source channels are flattened into the resolved item stream
/// before `rframe` sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SvgPaintOperation {
    Fill,
    Stroke,
    Markers,
}

/// The complete normalized `paint-order` value. SVG appends omitted members
/// in normal fill/stroke/markers order, so every valid value becomes exactly
/// one of six permutations here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SvgPaintOrder([SvgPaintOperation; 3]);

impl SvgPaintOrder {
    const NORMAL: Self = Self([
        SvgPaintOperation::Fill,
        SvgPaintOperation::Stroke,
        SvgPaintOperation::Markers,
    ]);
}

enum AuthoredPaintOrder {
    Order(SvgPaintOrder),
    Inherit,
    Invalid,
    Function(String),
}

/// Parse one direct presentation value under CSS token rules. Comments,
/// escapes, case folding, duplicate rejection, and complete-input checking
/// therefore follow the same lexical boundary Chromium uses.
fn parse_authored_paint_order(raw: &str) -> AuthoredPaintOrder {
    use cssparser::{Parser, ParserInput, Token};

    // Substitution may contribute only a suffix of the final grammar (for
    // example `stroke var(--tail)`), so patrol the complete top-level token
    // stream before attempting the ordinary identifier grammar.
    let substitution_function = {
        let mut input = ParserInput::new(raw);
        let mut parser = Parser::new(&mut input);
        let mut found = None;
        while let Ok(token) = parser.next() {
            if let Token::Function(name) = token {
                let name = name.as_ref().to_ascii_lowercase();
                if matches!(name.as_str(), "var" | "env" | "attr" | "if") {
                    found = Some(name);
                    break;
                }
            }
        }
        found
    };
    if let Some(name) = substitution_function {
        return AuthoredPaintOrder::Function(name);
    }

    let mut input = ParserInput::new(raw);
    let mut parser = Parser::new(&mut input);
    let identifiers: Result<Vec<String>, cssparser::ParseError<'_, ()>> =
        parser.parse_entirely(|input| {
            let mut identifiers = Vec::new();
            while !input.is_exhausted() {
                identifiers.push(input.expect_ident_cloned()?.to_string());
            }
            Ok(identifiers)
        });
    let Ok(identifiers) = identifiers else {
        return AuthoredPaintOrder::Invalid;
    };
    let identifiers = identifiers
        .into_iter()
        .map(|ident| ident.to_ascii_lowercase())
        .collect::<Vec<_>>();
    if identifiers.len() == 1 {
        match identifiers[0].as_str() {
            "normal" | "initial" => {
                return AuthoredPaintOrder::Order(SvgPaintOrder::NORMAL);
            }
            "inherit" | "unset" | "revert" | "revert-layer" => {
                return AuthoredPaintOrder::Inherit;
            }
            _ => {}
        }
    }
    if identifiers.is_empty() || identifiers.len() > 3 {
        return AuthoredPaintOrder::Invalid;
    }

    let mut authored = Vec::with_capacity(3);
    for ident in identifiers {
        let operation = match ident.as_str() {
            "fill" => SvgPaintOperation::Fill,
            "stroke" => SvgPaintOperation::Stroke,
            "markers" => SvgPaintOperation::Markers,
            _ => return AuthoredPaintOrder::Invalid,
        };
        if authored.contains(&operation) {
            return AuthoredPaintOrder::Invalid;
        }
        authored.push(operation);
    }
    for operation in SvgPaintOrder::NORMAL.0 {
        if !authored.contains(&operation) {
            authored.push(operation);
        }
    }
    let order: [SvgPaintOperation; 3] = authored
        .try_into()
        .expect("the three-member grammar normalizes to three operations");
    AuthoredPaintOrder::Order(SvgPaintOrder(order))
}

/// Resolve the inherited direct presentation hint without adding a matcher
/// beside Stylo. Invalid declarations disappear; inherited CSS-wide values
/// expose the parent; `initial` resets to normal. The walk stops at the SVG
/// namespace boundary so an arbitrary HTML attribute cannot become a
/// presentation hint for an inline SVG.
fn resolve_paint_order(element: HtmlElement<'_>) -> Result<SvgPaintOrder, CompileError> {
    let mut current = Some(element);
    while let Some(candidate) = current {
        if !candidate.is_svg_element() {
            break;
        }
        if let Some(raw) = get_attr(candidate, "paint-order") {
            match parse_authored_paint_order(&raw) {
                AuthoredPaintOrder::Order(order) => return Ok(order),
                AuthoredPaintOrder::Inherit | AuthoredPaintOrder::Invalid => {}
                AuthoredPaintOrder::Function(name) => {
                    return Err(CompileError::UnsupportedStyle(format!(
                        "paint-order presentation attribute uses {name}(), whose computed result is not represented at this Stylo pin"
                    )));
                }
            }
        }
        current = candidate.traversal_parent();
    }
    Ok(SvgPaintOrder::NORMAL)
}

fn item_span_has_paint(items: &[FrameItem]) -> bool {
    items.iter().any(|item| {
        matches!(item, FrameItem::Node(node) if !node.paints.is_empty() || node.stroke.is_some())
    })
}

/// Split one source node into source-neutral fill and stroke facts. Each fact
/// owns a distinct product identity while retaining the source node's opaque
/// provenance; this is the contract-level statement that two ordered facts
/// came from one source visual.
fn split_shape_paint_channels(
    nodes: Vec<FrameNode>,
    next_id: &mut u64,
) -> (Vec<FrameItem>, Vec<FrameItem>, Vec<FrameItem>) {
    let mut fills = Vec::new();
    let mut strokes = Vec::new();
    let mut paintless = Vec::new();
    for node in nodes {
        match (!node.paints.is_empty(), node.stroke.is_some()) {
            (true, true) => {
                let mut fill = node.clone();
                fill.stroke = None;
                fills.push(FrameItem::Node(fill));

                let mut stroke = node;
                stroke.paints = PaintStack::empty();
                *next_id += 1;
                stroke.owner = VisualRef::new(Identity::new(*next_id), stroke.owner.provenance());
                strokes.push(FrameItem::Node(stroke));
            }
            (true, false) => fills.push(FrameItem::Node(node)),
            (false, true) => strokes.push(FrameItem::Node(node)),
            (false, false) => paintless.push(FrameItem::Node(node)),
        }
    }
    (fills, strokes, paintless)
}

#[cfg(test)]
mod paint_order_parser_tests {
    use super::*;

    fn order(value: &str) -> [SvgPaintOperation; 3] {
        match parse_authored_paint_order(value) {
            AuthoredPaintOrder::Order(order) => order.0,
            _ => panic!("{value:?} did not parse as an order"),
        }
    }

    #[test]
    fn complete_grammar_normalizes_to_the_six_orders() {
        use SvgPaintOperation::{Fill as F, Markers as M, Stroke as S};
        for (expected, spellings) in [
            (
                [F, S, M],
                &["normal", "fill", "fill stroke", "fill stroke markers"][..],
            ),
            ([F, M, S], &["fill markers", "fill markers stroke"][..]),
            (
                [S, F, M],
                &["stroke", "stroke fill", "stroke fill markers"][..],
            ),
            ([S, M, F], &["stroke markers", "stroke markers fill"][..]),
            (
                [M, F, S],
                &["markers", "markers fill", "markers fill stroke"][..],
            ),
            ([M, S, F], &["markers stroke", "markers stroke fill"][..]),
        ] {
            for spelling in spellings {
                assert_eq!(order(spelling), expected, "{spelling}");
            }
        }
    }

    #[test]
    fn css_tokens_carry_comments_escapes_case_and_wide_keywords() {
        use SvgPaintOperation::{Fill as F, Markers as M, Stroke as S};
        for spelling in [
            "MARKERS STROKE",
            "mar\\6b ers str\\6f ke",
            "/**/markers/**/stroke/**/",
            "\nmarkers\tstroke\r",
        ] {
            assert_eq!(order(spelling), [M, S, F], "{spelling:?}");
        }
        assert!(matches!(
            parse_authored_paint_order("initial"),
            AuthoredPaintOrder::Order(SvgPaintOrder::NORMAL)
        ));
        for spelling in ["inherit", "unset", "revert", "revert-layer"] {
            assert!(matches!(
                parse_authored_paint_order(spelling),
                AuthoredPaintOrder::Inherit
            ));
        }
    }

    #[test]
    fn duplicates_residue_and_unknown_members_are_invalid() {
        for spelling in [
            "",
            "   ",
            "markers, stroke",
            "markers markers",
            "normal stroke",
            "banana",
            "markers stroke banana",
            "fill stroke markers fill",
            "marker\\0 s stroke",
        ] {
            assert!(
                matches!(
                    parse_authored_paint_order(spelling),
                    AuthoredPaintOrder::Invalid
                ),
                "{spelling:?}"
            );
        }
    }

    #[test]
    fn live_substitution_functions_keep_their_exact_names() {
        for name in ["var", "env", "attr", "if"] {
            let value = format!("stroke {name}(--anything)");
            assert!(matches!(
                parse_authored_paint_order(&value),
                AuthoredPaintOrder::Function(found) if found == name
            ));
        }
        assert!(matches!(
            parse_authored_paint_order(r"stroke v\61 r(--anything)"),
            AuthoredPaintOrder::Function(found) if found == "var"
        ));
        assert!(matches!(
            parse_authored_paint_order("unknown(markers)"),
            AuthoredPaintOrder::Invalid
        ));
    }
}

/// The shared tail of every shape compile: resolve the typed fill and
/// stroke, apply element opacity by the measured one-pass/scope rule, and emit
/// the resolved node. The node's `bounds` is the frame-space transform of
/// its local geometry box — the exact-bounds law the n0 downstream
/// re-checks on admission.
///
/// `own_opacity` is the element's own computed opacity; `replay_opacity` is an
/// enclosing container's one-pass factor
/// mid-replay. At most one differs from 1 — container replay is only eligible
/// over a pass without prior opacity. A single solid pass **folds**
/// the factor into that pass's alpha product by re-resolving the pass, so the
/// product still quantizes once (measured byte-identical in Chromium to the
/// paint-level fold). A single valid paint-server pass carries a separate
/// post-paint alpha factor because its intrinsic paint alpha materializes
/// first, including when geometric degeneracy resolves the paint to a solid.
/// A two-pass shape asks the walk for an isolated layer instead.
#[allow(clippy::too_many_arguments)]
fn shape_node(
    el: HtmlElement<'_>,
    geometry: Geometry,
    viewport: AffineTransform,
    context_paint_transform: AffineTransform,
    next_id: &mut u64,
    strokable: Strokable,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    bases: PercentBases,
    own_opacity: f32,
    replay_opacity: f32,
    fill_never_paints: bool,
    has_geometry: bool,
) -> Result<ShapeOutcome, CompileError> {
    let rect = geometry.local_box();
    let fill = resolve_fill(
        el,
        servers,
        patterns,
        active_patterns,
        paint_contexts,
        rect,
        context_paint_transform,
        bases,
        1.0,
    )?;
    let mut paints = fill.paints;
    let fill_opacity_pass = fill.opacity_pass;
    let unresolved_fill_source_extent = fill.source_extent_unresolved;
    let resolved_stroke = match strokable {
        Strokable::Yes => resolve_stroke(
            el,
            &el.local_name_string(),
            Some(&geometry),
            servers,
            patterns,
            active_patterns,
            paint_contexts,
            rect,
            context_paint_transform,
            bases,
            1.0,
        )?,
        Strokable::RenderingDisabled => StrokeResolution::none(),
    };
    let mut stroke = resolved_stroke.stroke;
    let stroke_opacity_pass = resolved_stroke.opacity_pass;
    let omitted_stroke_extent = resolved_stroke.omitted_extent;
    let omitted_local_stroke_width = resolved_stroke.omitted_local_width;
    patrol_mixed_contour_cap(&geometry, stroke.as_ref())?;

    debug_assert!(
        own_opacity == 1.0 || replay_opacity == 1.0 || !has_geometry,
        "container replay is never eligible over a shape with its own opacity"
    );
    let opacity = own_opacity * replay_opacity;
    // A `<line>`'s fill can never paint — SVG gives it no interior — so it
    // is not a visible draw (the paint stays on the node, where its zero area
    // paints nothing). It still contributes a structural opacity pass when a
    // valid fill was selected: that pass is exactly why Chromium does not fold
    // the element layer into the line's stroke.
    let fill_passes = usize::from(!paints.is_empty() && !fill_never_paints);
    let mut draws = if has_geometry {
        fill_passes + usize::from(stroke.is_some())
    } else {
        0
    };
    let opacity_passes = if has_geometry {
        usize::from(fill_opacity_pass) + usize::from(stroke_opacity_pass)
    } else {
        0
    };
    let mut has_opacity = false;
    let mut scope_opacity = None;
    if opacity == 0.0 && has_geometry {
        // Chromium retains the non-identity opacity stage for non-pruned
        // geometry even when no paint is selected. It contributes no visual
        // node, but it remains a fold barrier for an enclosing opacity.
        return Ok(ShapeOutcome {
            nodes: Vec::new(),
            draws: 0,
            opacity_passes: 0,
            scope_opacity: None,
            has_opacity: true,
            has_geometry: true,
            transformed: false,
            omitted_stroke_extent,
            omitted_local_stroke_width,
            unresolved_fill_source_extent,
        });
    }
    if opacity < 1.0 && has_geometry {
        has_opacity = true;
        if opacity_passes > 1 {
            if draws > 0 {
                scope_opacity = Some(opacity);
            }
        } else if opacity_passes == 1 {
            if fill_opacity_pass {
                paints = resolve_fill(
                    el,
                    servers,
                    patterns,
                    active_patterns,
                    paint_contexts,
                    rect,
                    context_paint_transform,
                    bases,
                    opacity,
                )?
                .paints;
            } else {
                stroke = resolve_stroke(
                    el,
                    &el.local_name_string(),
                    Some(&geometry),
                    servers,
                    patterns,
                    active_patterns,
                    paint_contexts,
                    rect,
                    context_paint_transform,
                    bases,
                    opacity,
                )?
                .stroke;
            }
            draws = usize::from(!paints.is_empty() && !fill_never_paints)
                + usize::from(stroke.is_some());
        }
    }

    if let Some(pattern) = paints.pattern() {
        patrol_pattern_target_mapping(pattern, viewport)
            .map_err(|reason| CompileError::UnsupportedFill(reason.to_string()))?;
    }
    if let Some(pattern) = stroke.as_ref().and_then(|stroke| stroke.paints().pattern()) {
        patrol_pattern_target_mapping(pattern, viewport)
            .map_err(|reason| CompileError::UnsupportedStroke(reason.to_string()))?;
    }

    let nodes = if opacity > 0.0 || !has_geometry {
        let visual_id = *next_id + 1;
        *next_id += 1;
        vec![FrameNode {
            owner: VisualRef::new(Identity::new(visual_id), Provenance::new(visual_id)),
            transform: viewport,
            geometry,
            bounds: math2::rect_transform(rect, &viewport),
            paints,
            stroke,
        }]
    } else {
        Vec::new()
    };
    Ok(ShapeOutcome {
        nodes,
        draws,
        opacity_passes,
        omitted_stroke_extent,
        omitted_local_stroke_width,
        unresolved_fill_source_extent,
        scope_opacity,
        has_opacity,
        has_geometry,
        transformed: false,
    })
}

/// Refuse a path that mixes open and closed contours while a non-butt
/// `stroke-linecap` is in force.
///
/// A cap is a per-*contour* property on a solid stroke: a closed contour has no
/// ends, so the cap is inert on it, and Chromium's raster agrees (its butt and
/// round captures of a closed solid contour are byte-identical). The consumer
/// holds one cap per draw, so it can honor that for a path whose contours are
/// *all* closed — it strokes them under butt, byte-exact at every width — and
/// for a path with none. A mixed solid path needs both caps at once, and the two
/// ways to give it them are both measurably wrong: one draw paints the closed
/// contours' rejoin with a cap Chromium does not (~84 of 2304 pixels below a
/// device pixel wide), and two draws composite the overlapping runs'
/// anti-aliased edges twice (32 to 47 pixels at 1.25 and 2 units).
///
/// A dash cycle changes that fact: every painted dash segment has ends even on
/// a closed contour, so one authored cap is correct for every contour. The
/// dashed path therefore bypasses this solid-only patrol.
///
/// So it refuses by name. This over-refuses — the one-draw error only appears
/// once the *device* width falls to about a pixel, which the compiler cannot
/// know — and over-refusal is the trade this slice makes every time. Serving
/// the case properly means stroking each contour to an outline and unioning
/// them into one filled path, which is its own rung.
fn patrol_mixed_contour_cap(
    geometry: &Geometry,
    stroke: Option<&rframe::Stroke>,
) -> Result<(), CompileError> {
    let Geometry::Path(path) = geometry else {
        return Ok(());
    };
    let Some(stroke) = stroke else {
        return Ok(());
    };
    if stroke.dash_intervals().is_some()
        || stroke.cap() == rframe::StrokeCap::Butt
        || path.all_contours_closed()
    {
        return Ok(());
    }
    if path
        .commands()
        .iter()
        .any(|command| matches!(command, rframe::PathCommand::Close))
    {
        return Err(CompileError::UnsupportedStroke(
            "a stroke-linecap other than butt on a path that mixes open and closed contours \
             needs a cap per contour, which this consumer cannot express in one draw"
                .to_string(),
        ));
    }
    Ok(())
}

/// The used corner radii of a `<rect>`, or `None` for sharp corners.
///
/// The resolution order is measured, not assumed: `auto` adopts the other
/// axis's *authored* value first, and each axis then clamps to half its own
/// extent independently — `rx="30"` on a 40-wide, 48-tall rect rounds as
/// `(20, 24)`, not `(20, 20)`. A negative value is invalid-and-ignored,
/// which Chromium treats as `auto` (the [`ellipse_radius`] rule), and a used
/// radius of zero on either axis squares every corner. Percentages resolve
/// through the shared geometry-attribute bases: `rx` against the viewport
/// width, `ry` against its height.
fn rect_corner_radii(
    el: HtmlElement<'_>,
    values: &EffectiveValues,
    bases: PercentBases,
    width: f32,
    height: f32,
) -> Result<Option<(f32, f32)>, CompileError> {
    let rx = ellipse_radius(el, "rx", values, bases)?;
    let ry = ellipse_radius(el, "ry", values, bases)?;
    let (Some(rx), Some(ry)) = (rx.or(ry), ry.or(rx)) else {
        return Ok(None);
    };
    if !(width > 0.0 && height > 0.0) {
        return Ok(None);
    }
    let rx = rx.min(width / 2.0);
    let ry = ry.min(height / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return Ok(None);
    }
    Ok(Some((rx, ry)))
}

/// The rounded rect's canonical contour: four edges and four quarter-turn
/// conics of weight `cos 45°`, clockwise from the end of the top-left
/// corner — measured byte-identical to Chromium's rounded rect, circular
/// and elliptical corners alike. A fully-rounded axis makes its straight
/// edges zero-length; those are omitted and the conic chain carries the
/// contour alone.
fn rounded_rect_path(rect: Rectangle, rx: f32, ry: f32) -> Result<rframe::PathData, CompileError> {
    use rframe::PathCommand;
    let (x, y, w, h) = (rect.x, rect.y, rect.width, rect.height);
    let weight = std::f32::consts::FRAC_1_SQRT_2;
    let mut commands = vec![PathCommand::MoveTo { x: x + rx, y }];
    let edge = |commands: &mut Vec<PathCommand>, to_x: f32, to_y: f32| {
        let from = match *commands.last().expect("contour is open") {
            PathCommand::MoveTo { x, y }
            | PathCommand::LineTo { x, y }
            | PathCommand::ConicTo { x, y, .. } => (x, y),
            _ => unreachable!("the contour emits moves, lines and conics only"),
        };
        if from != (to_x, to_y) {
            commands.push(PathCommand::LineTo { x: to_x, y: to_y });
        }
    };
    edge(&mut commands, x + w - rx, y);
    commands.push(PathCommand::ConicTo {
        x1: x + w,
        y1: y,
        x: x + w,
        y: y + ry,
        weight,
    });
    edge(&mut commands, x + w, y + h - ry);
    commands.push(PathCommand::ConicTo {
        x1: x + w,
        y1: y + h,
        x: x + w - rx,
        y: y + h,
        weight,
    });
    edge(&mut commands, x + rx, y + h);
    commands.push(PathCommand::ConicTo {
        x1: x,
        y1: y + h,
        x,
        y: y + h - ry,
        weight,
    });
    edge(&mut commands, x, y + ry);
    commands.push(PathCommand::ConicTo {
        x1: x,
        y1: y,
        x: x + rx,
        y,
        weight,
    });
    commands.push(PathCommand::Close);
    rframe::PathData::new(commands, rframe::FillRule::NonZero).map_err(|error| {
        // Finite attribute reads make this contour canonical by
        // construction; a rejection here is arithmetic overflow on an
        // extreme authored geometry — this compiler's refusal, not a wrong
        // paint.
        CompileError::BadPathData {
            element: "rect".to_string(),
            offset: 0,
            excerpt: error.to_string(),
        }
    })
}

/// An ellipse `rx`/`ry` read: `None` is the `auto` used value, which
/// [`compile_ellipse`] resolves against the other axis.
///
/// A negative value is invalid per SVG2 §10.4 and must be ignored, which
/// Chromium implements as `auto` (`LayoutSVGEllipse`'s treat-as-auto path,
/// live-probed) — so it filters to `None` here.
///
/// The `auto` **keyword** is deliberately not read from an attribute.
/// Only the *CSS* property takes keywords: Blink parses geometry
/// presentation attributes with the SVGLength grammar, where `auto` is
/// invalid and maps an explicit `0px` hint — rendering nothing, not
/// adopting the other axis. That is the opposite of an absent attribute
/// (computed initial `auto`, which does adopt), so reading the keyword
/// here would paint an ellipse where Chromium paints none. The invalid
/// keyword instead reaches [`attr_f32`] and refuses loudly as a bad
/// number: over-refusal, never wrong pixels. (The root `width`/`height`
/// keyword read is *not* the analogous case — there the CSS sizing
/// properties genuinely accept `auto`.)
fn ellipse_radius(
    el: HtmlElement<'_>,
    name: &str,
    values: &EffectiveValues,
    bases: PercentBases,
) -> Result<Option<f32>, CompileError> {
    Ok(geometry_attr_f32(el, name, values, bases)?.filter(|value| *value >= 0.0))
}

/// Resolve the SVG `fill` paint from the typed cascaded value — the one
/// place fill meaning enters the compiler. Presentation hints, stylesheet
/// rules, and inline style attributes all feed this read through the one
/// Stylo cascade, with SVG2 precedence; `currentColor` resolves against the
/// cascaded `color`, and an invalid authored value falls back exactly as an
/// invalid CSS declaration would. A `url(#…)` paint resolves through the
/// document's paint-server table (the gradient rung). Standard context paints
/// recursively select the nearest `<use>` paint and resolve away before the
/// frame; Stylo's non-standard `context-* <fallback>` extension refuses by
/// name. `fill-opacity` belongs to the destination property (it is never
/// selected from the context owner) and folds into the paint's alpha — one
/// float multiply, quantized once for a solid, and carried as the gradient
/// paint's float opacity for a server.
#[derive(Clone, Copy)]
enum PaintProperty {
    Fill,
    Stroke,
}

struct SelectedPaint<'d> {
    value: SVGPaint,
    owner: HtmlElement<'d>,
    context: Option<PaintContext<'d>>,
}

fn computed_paint(el: HtmlElement<'_>, property: PaintProperty) -> Result<SVGPaint, CompileError> {
    let data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    let style: &ComputedValues = data.styles.primary();
    Ok(match property {
        PaintProperty::Fill => style.clone_fill(),
        PaintProperty::Stroke => style.clone_stroke(),
    })
}

/// Select the eventual ordinary paint. The nearest use is the first context;
/// a selected context keyword continues one entry outward. The eventual
/// ordinary owner's computed style remains attached so `currentColor`, URL
/// fallback, and gradient reference-box ownership all resolve there.
fn select_paint<'d>(
    element: HtmlElement<'d>,
    property: PaintProperty,
    contexts: &[PaintContext<'d>],
) -> Result<Option<SelectedPaint<'d>>, String> {
    let mut owner = element;
    let mut property = property;
    let mut next_context = contexts.len();
    loop {
        let value = computed_paint(owner, property).map_err(|error| error.to_string())?;
        if matches!(
            value.kind,
            SVGPaintKind::ContextFill | SVGPaintKind::ContextStroke
        ) && !matches!(
            value.fallback,
            style::values::generics::svg::SVGPaintFallback::Unset
        ) {
            return Err(
                "a context paint carries Stylo's non-standard fallback extension; Chromium drops this declaration"
                    .to_string(),
            );
        }
        let selected_property = match value.kind {
            SVGPaintKind::ContextFill => Some(PaintProperty::Fill),
            SVGPaintKind::ContextStroke => Some(PaintProperty::Stroke),
            _ => None,
        };
        let Some(selected_property) = selected_property else {
            let context = if next_context < contexts.len() {
                Some(contexts[next_context])
            } else {
                None
            };
            return Ok(Some(SelectedPaint {
                value,
                owner,
                context,
            }));
        };
        if next_context == 0 {
            return Ok(None);
        }
        next_context -= 1;
        owner = contexts[next_context].element;
        property = selected_property;
    }
}

/// Map the eventual context owner's user space into the destination leaf's
/// local space. A singular destination transform paints no pixels, so no
/// gradient fact is needed and the caller resolves it to no paint.
fn context_reference_space(
    context: Option<PaintContext<'_>>,
    destination_box: Rectangle,
    destination_to_frame: AffineTransform,
) -> Result<Option<(Rectangle, AffineTransform)>, String> {
    match context {
        None => Ok(Some((destination_box, AffineTransform::identity()))),
        Some(context) => {
            // Chromium paints no context gradient through a singular
            // destination CTM (full or either one-axis singularity, across
            // fill/stroke and box/path geometry). The capability probe pins
            // each as a measured nothing.
            let Some(frame_to_destination) = destination_to_frame.inverse() else {
                return Ok(None);
            };
            let reference_box = context.reference_box.ok_or_else(|| {
                "the context element's geometry box is incomplete because its instance contains an unsupported descendant"
                    .to_string()
            })?;
            Ok(Some((
                reference_box,
                frame_to_destination.compose(&context.to_frame),
            )))
        }
    }
}

/// One resolved paint plus the structural pass Chromium's element-opacity
/// folding observes. A valid paint remains a pass when its alpha or selected
/// server output is fully transparent; `none` and an invalid reference with no
/// colour fallback do not.
struct PaintResolution {
    paints: PaintStack,
    opacity_pass: bool,
    source_extent_unresolved: bool,
}

impl PaintResolution {
    /// Absent paint or an invalid reference without fallback records no pass.
    fn none() -> Self {
        Self {
            paints: PaintStack::empty(),
            opacity_pass: false,
            source_extent_unresolved: false,
        }
    }

    /// A selected paint remains an opacity pass even when its stack is empty.
    fn selected(paints: PaintStack) -> Self {
        Self {
            paints,
            opacity_pass: true,
            source_extent_unresolved: false,
        }
    }

    /// Retain a valid server's no-fallback opacity pass while refusing to infer
    /// its blend-source extent from the missing paint.
    fn disabled_server() -> Self {
        Self {
            source_extent_unresolved: true,
            ..Self::selected(PaintStack::empty())
        }
    }

    /// Attach the post-paint factor without erasing selection or extent provenance.
    fn with_alpha_factor(mut self, opacity: f32) -> Self {
        self.paints = self.paints.with_alpha_factor(
            PaintAlphaFactor::new(opacity)
                .expect("computed opacity is finite and clamped to [0, 1]"),
        );
        self
    }
}

fn resolve_fill(
    el: HtmlElement<'_>,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    consumer_box: Rectangle,
    destination_to_frame: AffineTransform,
    bases: PercentBases,
    extra_opacity: f32,
) -> Result<PaintResolution, CompileError> {
    let data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    let style: &ComputedValues = data.styles.primary();
    // A direct colour combines element opacity with `fill-opacity` in one
    // float product. A valid paint server resolves its own paint opacity
    // first and carries element opacity as a separate post-paint factor —
    // even when a degenerate gradient resolves to a solid. Invalid-reference
    // fallback colours remain direct colours. Chromium distinguishes these
    // alpha orders by one code value away from half-value coincidences.
    let paint_opacity = match style.clone_fill_opacity() {
        SVGOpacity::Opacity(value) => value,
        other => {
            return Err(CompileError::UnsupportedFill(format!(
                "fill-opacity {other:?} is a context value this slice does not consume"
            )));
        }
    };
    let solid_opacity = paint_opacity * extra_opacity;
    drop(data);
    let Some(selected) = select_paint(el, PaintProperty::Fill, paint_contexts)
        .map_err(CompileError::UnsupportedFill)?
    else {
        return Ok(PaintResolution::none());
    };
    let owner_data = selected
        .owner
        .borrow_data()
        .ok_or(CompileError::MissingComputedStyle)?;
    let owner_style: &ComputedValues = owner_data.styles.primary();
    let fill = selected.value;
    let fallback = || match &fill.fallback {
        style::values::generics::svg::SVGPaintFallback::Color(color) => {
            admitted_srgb(owner_style.resolve_color(color), solid_opacity)
                .map(PaintStack::solid)
                .map(PaintResolution::selected)
                .map_err(CompileError::UnsupportedFill)
        }
        _ => Ok(PaintResolution::none()),
    };
    match &fill.kind {
        SVGPaintKind::None => Ok(PaintResolution::none()),
        SVGPaintKind::Color(color) => {
            admitted_srgb(owner_style.resolve_color(color), solid_opacity)
                .map(PaintStack::solid)
                .map(PaintResolution::selected)
                .map_err(CompileError::UnsupportedFill)
        }
        SVGPaintKind::PaintServer(url) => {
            match resolve_paint_server_stack(
                servers,
                patterns,
                active_patterns,
                url,
                || context_reference_space(selected.context, consumer_box, destination_to_frame),
                consumer_box,
                bases,
                paint_opacity,
                extra_opacity,
                "fill",
            )? {
                Some(resolved) => Ok(resolved.with_alpha_factor(extra_opacity)),
                None => fallback(),
            }
        }
        SVGPaintKind::ContextFill | SVGPaintKind::ContextStroke => {
            unreachable!("select_paint removes every context relation")
        }
    }
}

/// Resolve one `url(#…)` paint through the table. `Ok(None)` is an
/// **invalid reference** — the caller's authored fallback decides. A valid
/// reference yields its stack (possibly empty: the measured correct
/// nothings paint nothing and deliberately do not fall back).
fn resolve_paint_server_stack(
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    url: &style::values::computed::url::ComputedUrl,
    reference_space: impl FnOnce() -> Result<Option<(Rectangle, AffineTransform)>, String>,
    destination_box: Rectangle,
    bases: PercentBases,
    paint_opacity: f32,
    post_paint_opacity: f32,
    property: &str,
) -> Result<Option<PaintResolution>, CompileError> {
    let refusal = |reason: String| match property {
        "fill" => CompileError::UnsupportedFill(reason),
        _ => CompileError::UnsupportedStroke(reason),
    };
    let Some(resolved_url) = url.url() else {
        return Err(refusal("url(<invalid>)".to_string()));
    };
    let Some(fragment) = crate::svg_paint_server::same_document_fragment(resolved_url) else {
        return Err(refusal(format!(
            "url({resolved_url}) is not a same-document fragment, and external resources \
             are not resolved"
        )));
    };
    let classified = crate::svg_paint_server::classify(servers, fragment)
        .map_err(|reason| refusal(format!("url(#{fragment}): {reason}")))?;
    match classified {
        ClassifiedServer::Invalid => Ok(None),
        ClassifiedServer::Gradient => {
            let gradient_bases = GradientBases {
                width: bases.width,
                height: bases.height,
            };
            let resolved = crate::svg_paint_server::resolve(
                servers,
                fragment,
                destination_box,
                reference_space,
                gradient_bases,
                paint_opacity,
                post_paint_opacity,
            )
            .map_err(|reason| refusal(format!("url(#{fragment}): {reason}")))?;
            Ok(match resolved {
                ResolvedPaintServer::Invalid => None,
                ResolvedPaintServer::Nothing => Some(PaintResolution::disabled_server()),
                ResolvedPaintServer::Stopless => {
                    Some(PaintResolution::selected(PaintStack::empty()))
                }
                ResolvedPaintServer::Solid(color) => {
                    Some(PaintResolution::selected(PaintStack::solid(color)))
                }
                ResolvedPaintServer::Gradient(paint) => Some(PaintResolution::selected(
                    PaintStack::try_from_paints(cg::Paints::new([paint]))
                        .map_err(|error| refusal(error.to_string()))?,
                )),
            })
        }
        ClassifiedServer::Pattern(first) => {
            let Some((reference_box, owner_to_destination)) = reference_space()
                .map_err(|reason| refusal(format!("url(#{fragment}): {reason}")))?
            else {
                // A valid server through a singular context destination paints
                // nothing and does not select fallback, matching gradients.
                return Ok(Some(PaintResolution::disabled_server()));
            };
            match patterns
                .resolve(
                    fragment,
                    first,
                    reference_box,
                    owner_to_destination,
                    bases,
                    paint_opacity,
                    active_patterns,
                )
                .map_err(|reason| refusal(format!("url(#{fragment}): {reason}")))?
            {
                PatternResolution::Invalid => Ok(None),
                PatternResolution::Paint(pattern) => {
                    // Construction erases a zero-opacity pattern. Keep its
                    // unproved resource-source extent distinct from a selected
                    // transparent solid, without changing its opacity pass.
                    let source_extent_unresolved = pattern.opacity() == 0.0;
                    Ok(Some(PaintResolution {
                        source_extent_unresolved,
                        ..PaintResolution::selected(PaintStack::from_pattern(pattern))
                    }))
                }
            }
        }
    }
}

/// Length units whose basis this build does not have, and which therefore must
/// not reach a consumed length.
///
/// The cascade hands back an absolute `px` value, so the unit is gone by the
/// time a computed value is read — the gate has to look at the authored text.
/// Two families, both measured:
///
/// - **Viewport-relative** (`vw`/`vh`/`vmin`/`vmax` and their `sv`/`lv`/`dv`
///   variants). Chromium resolves these against the SVG viewport: `1vw` on a
///   64x64 document is 0.64px, byte-identical to an authored `0.64`. The
///   cascade's device is pinned at 1280x720, so it computes 12.8px — a
///   twentyfold error, and silent. Threading the document's real viewport into
///   the cascade's device is the honest fix and its own rung (it moves media
///   queries too); until then this refuses by name.
/// - **Font-metric** (`ex`/`ch`/`ic`/`cap`/`lh`/`rlh`, and their root-relative
///   twins `rex`/`rch`/`ric`/`rcap`). The cascade's font provider returns
///   placeholder metrics (x-height = half the font size), not measured ones:
///   Chromium paints a `1ex` stroke 7.18 units wide where this build computes
///   8.0, and `1rex` is the same measurement against the root. `ch` and `ric`
///   agreeing today is an accident of the default font, not a property this
///   engine holds, so the whole family refuses.
/// - **Container-query** (`cqw`/`cqh`/`cqi`/`cqb`/`cqmin`/`cqmax`). The pinned
///   Stylo drops these as invalid declarations — the computed value falls to
///   the initial 1 — where Chromium resolves them against the small-viewport
///   fallback (measured: `12.5cqw` on a 64x64 document paints 8). A different
///   failure shape from the device pin, the same silent divergence, the same
///   refusal.
///
/// `em` and `rem` are deliberately absent: they resolve against `font-size`,
/// which this build represents and which csscascade now admits as a
/// presentation attribute, so both are measured byte-exact — *provided* the
/// font-size that set the basis is itself trustworthy, which
/// [`poisons_font_basis`] patrols.
const LENGTH_UNITS_WITHOUT_A_BASIS: &[&str] = &[
    "vw", "vh", "vmin", "vmax", "vi", "vb", "svw", "svh", "svmin", "svmax", "svi", "svb", "lvw",
    "lvh", "lvmin", "lvmax", "lvi", "lvb", "dvw", "dvh", "dvmin", "dvmax", "dvi", "dvb", "ex",
    "rex", "ch", "rch", "ic", "ric", "cap", "rcap", "lh", "rlh", "cqw", "cqh", "cqi", "cqb",
    "cqmin", "cqmax",
];

/// Whether an authored length carries a unit whose basis this build lacks.
///
/// Scans for the unit as a token suffix rather than parsing CSS: a unit follows
/// a digit or a `.`, and is followed by something that is not alphanumeric. That
/// admits `calc(1vw + 2px)` into the refusal, which is correct — the calc
/// carries the same basis.
fn has_unit_without_a_basis(value: &str) -> Option<&'static str> {
    let lower = value.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    for unit in LENGTH_UNITS_WITHOUT_A_BASIS {
        let mut from = 0;
        while let Some(offset) = lower[from..].find(unit) {
            let start = from + offset;
            let end = start + unit.len();
            let preceded_by_number =
                start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.');
            let ends_the_token = bytes
                .get(end)
                .is_none_or(|byte| !byte.is_ascii_alphanumeric() && *byte != b'-');
            if preceded_by_number && ends_the_token {
                return Some(unit);
            }
            from = start + 1;
        }
    }
    None
}

/// Whether an authored length carries `em` or `rem` — the two font-relative
/// units the admitted grammar resolves, whose basis is only as trustworthy as
/// the `font-size` that set it. Same token scan as
/// [`has_unit_without_a_basis`]; `0.5rem` never false-matches `em` because the
/// `e` is preceded by `r`, not a digit.
fn has_font_relative_unit(value: &str) -> Option<&'static str> {
    let lower = value.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    for unit in ["em", "rem"] {
        let mut from = 0;
        while let Some(offset) = lower[from..].find(unit) {
            let start = from + offset;
            let end = start + unit.len();
            let preceded_by_number =
                start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.');
            let ends_the_token = bytes
                .get(end)
                .is_none_or(|byte| !byte.is_ascii_alphanumeric() && *byte != b'-');
            if preceded_by_number && ends_the_token {
                return Some(unit);
            }
            from = start + 1;
        }
    }
    None
}

/// Whether authored `font-size`-bearing text would set an `em` basis this
/// patrol cannot vouch for: a basis-less unit (the device pin, measured
/// twentyfold wrong), `var()` indirection (the unit hides in a custom
/// property), or a CSS escape (the unit hides in the tokenizer). All three
/// were measured painting a wrong width silently before this scan.
fn poisons_font_basis(text: &str) -> Option<&'static str> {
    if let Some(unit) = has_unit_without_a_basis(text) {
        return Some(unit);
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("var(") {
        return Some("var()");
    }
    if lower.contains('\\') {
        return Some("a CSS escape");
    }
    None
}

/// Patrol every *attributable* ingress an authored stroke length property can
/// arrive through for a unit whose basis this build lacks: the presentation
/// attribute, the element's `style` attribute, and — because both supported
/// properties inherit — the same two on every ancestor.
///
/// A `<style>` sheet is the third ingress and is deliberately not here: it is
/// not attributable to one element without selector matching, so it is caught
/// document-level by [`stylesheet_findings`] instead, which refuses the whole
/// document under strict and declares once against the sheet under best-effort.
/// Between the two, all three spellings of the same declaration depart by name.
///
/// A CSS property name is case-insensitive, so the `style` leg lowercases before
/// it looks. It did not always: `style="STROKE-WIDTH:1vw"` painted a stroke
/// 12.8 units wide — the cascade's pinned 1280px device — where Chromium paints
/// 0.64, silently, because the guard here was a case-sensitive `contains`. The
/// sheet leg never had the bug; it compares with `eq_ignore_ascii_case`.
///
/// Both legs read the authored text coarsely — the `style` attribute is scanned
/// whole, so a basis-less unit belonging to some other property in the same
/// block refuses this element too. Over-refusal, never wrong pixels.
///
/// Three spellings can hide a unit from a text scan, and each was measured
/// painting a silently wrong width before it was refused here:
///
/// - **`var()` indirection**: the unit lives in a custom property
///   (`--w: 1vw; stroke-width: var(--w)` painted 12.8 where Chromium paints
///   0.64). Which declaration feeds the substitution is a resolver question,
///   not a patrol question, so any `var(` in stroke-width-bearing text refuses
///   — including a `var()` that would have resolved to an honest length.
/// - **CSS escapes**: `1\76 w` is `1vw` to the tokenizer and nothing to this
///   scan (measured: the same 12.8), and an escape can hide the property name
///   as well as the unit — so any escape in a `style` attribute in scope, or
///   in the stroke-width attribute's own value, refuses.
/// - **a poisoned `em` basis**: `em`/`rem` are admitted because `font-size` is
///   a basis this cascade has — but `font-size: 2vw` under a `stroke-width`
///   in `1em` painted 25.6 where Chromium paints 1.28. When the walk finds a
///   font-relative stroke-width, every authored `font-size` in scope — the
///   presentation attribute, `font`-bearing style attributes, and every
///   `<style>` sheet (a sheet is not attributable, so it is reached by a
///   descent from the root) — must pass [`poisons_font_basis`].
fn patrol_stroke_length_units(
    el: HtmlElement<'_>,
    element_name: &str,
    property: &str,
) -> Result<(), CompileError> {
    let mut font_relative: Option<&'static str> = None;
    let mut root = el;
    let mut ancestor = Some(el);
    while let Some(element) = ancestor {
        // An escape can hide the property name itself (`stroke-\77idth`), so
        // this check runs on every style attribute in scope, before the
        // property-bearing filter below could be fooled into skipping one.
        if let Some(style) = get_attr(element, "style")
            && style.contains('\\')
        {
            return Err(CompileError::UnsupportedStroke(format!(
                "a style attribute in scope of <{element_name}> carries a CSS escape this \
                 {property} patrol cannot read"
            )));
        }
        for value in [
            get_attr(element, property),
            get_attr(element, "style").filter(|style| css_declares_property(style, property)),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(unit) = has_unit_without_a_basis(&value) {
                return Err(CompileError::UnsupportedStroke(format!(
                    "a {property} in {unit} on <{element_name}> needs a basis this cascade does \
                     not have"
                )));
            }
            if value.contains('\\') {
                return Err(CompileError::UnsupportedStroke(format!(
                    "a {property} on <{element_name}> carries a CSS escape this patrol cannot \
                     read"
                )));
            }
            if value.to_ascii_lowercase().contains("var(") {
                return Err(CompileError::UnsupportedStroke(format!(
                    "a {property} on <{element_name}> resolves through var(), an indirection \
                     this patrol cannot follow"
                )));
            }
            if font_relative.is_none() {
                font_relative = has_font_relative_unit(&value);
            }
        }
        root = element;
        ancestor = element.traversal_parent();
    }

    let Some(unit) = font_relative else {
        return Ok(());
    };
    // The em basis is the cascaded font-size: first the attributable
    // spellings on the ancestor chain…
    let mut ancestor = Some(el);
    while let Some(element) = ancestor {
        for text in [
            get_attr(element, "font-size"),
            get_attr(element, "style").filter(|style| style.to_ascii_lowercase().contains("font")),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(poison) = poisons_font_basis(&text) {
                return Err(CompileError::UnsupportedStroke(format!(
                    "a {property} in {unit} on <{element_name}> under an authored font-size \
                     carrying {poison} needs a basis this cascade does not have"
                )));
            }
        }
        ancestor = element.traversal_parent();
    }
    // …then every sheet, which can match any ancestor without being
    // attributable to one.
    let mut stack = vec![root];
    while let Some(element) = stack.pop() {
        if element.local_name_string() == "style" {
            let mut sheet = String::new();
            for child_id in &element.dom_node().children {
                if let DemoNodeData::Text(text) = &element.dom().node(*child_id).data {
                    sheet.push_str(text);
                }
            }
            if let Some(poison) = stylesheet_font_size_poison(&sheet) {
                return Err(CompileError::UnsupportedStroke(format!(
                    "a {property} in {unit} on <{element_name}> under a stylesheet font-size \
                     carrying {poison} needs a basis this cascade does not have"
                )));
            }
        }
        let mut child = element.first_element_child();
        while let Some(c) = child {
            stack.push(c);
            child = c.next_element_sibling();
        }
    }
    Ok(())
}

fn patrol_stroke_width_units(el: HtmlElement<'_>, element_name: &str) -> Result<(), CompileError> {
    patrol_stroke_length_units(el, element_name, "stroke-width")
}

fn patrol_stroke_dashoffset_units(
    el: HtmlElement<'_>,
    element_name: &str,
) -> Result<(), CompileError> {
    patrol_stroke_length_units(el, element_name, "stroke-dashoffset")
}

/// Patrol the attributable ingresses of one stroke length property whose percentage
/// provenance cannot be recovered from Stylo's computed `f32`: the
/// presentation attribute and `style` declaration on this element and every
/// ancestor from which the property can inherit.
///
/// This runs only after the typed computed value proved that the winning value
/// still bears a percentage. That invocation boundary is load-bearing: Stylo
/// can fold authored length terms such as `+ 0px` out of a pure percentage.
/// Stylesheets cannot be attributed to the winning element without a second
/// selector matcher, so once that typed boundary is crossed every sheet is
/// scanned conservatively from the document root, matching the existing
/// stylesheet patrol posture.
fn patrol_stroke_percentage_provenance(
    el: HtmlElement<'_>,
    property: &str,
    reason: &str,
) -> Result<(), CompileError> {
    let mut ancestor = Some(el);
    while let Some(element) = ancestor {
        let attribute_loses_provenance = get_attr(element, property)
            .is_some_and(|value| stroke_percentage_source_loses_provenance(&value));
        let style_loses_provenance = get_attr(element, "style")
            .is_some_and(|style| stylesheet_stroke_percentage_precision_alias(&style, property));
        if attribute_loses_provenance || style_loses_provenance {
            return Err(CompileError::UnsupportedStroke(reason.to_string()));
        }
        ancestor = element.traversal_parent();
    }

    let mut stack = vec![document_root(el)];
    while let Some(element) = stack.pop() {
        if element.local_name_string() == "style" {
            let mut sheet = String::new();
            for child_id in &element.dom_node().children {
                if let DemoNodeData::Text(text) = &element.dom().node(*child_id).data {
                    sheet.push_str(text);
                }
            }
            if stylesheet_stroke_percentage_precision_alias(&sheet, property) {
                return Err(CompileError::UnsupportedStroke(reason.to_string()));
            }
        }
        let mut child = element.first_element_child();
        while let Some(c) = child {
            stack.push(c);
            child = c.next_element_sibling();
        }
    }
    Ok(())
}

fn patrol_stroke_width_percentage_provenance(el: HtmlElement<'_>) -> Result<(), CompileError> {
    patrol_stroke_percentage_provenance(el, "stroke-width", STROKE_WIDTH_PERCENTAGE_PRECISION_ALIAS)
}

fn patrol_stroke_dashoffset_percentage_provenance(el: HtmlElement<'_>) -> Result<(), CompileError> {
    patrol_stroke_percentage_provenance(
        el,
        "stroke-dashoffset",
        STROKE_DASHOFFSET_PERCENTAGE_PRECISION_ALIAS,
    )
}

fn patrol_stroke_dasharray_units(
    el: HtmlElement<'_>,
    element_name: &str,
) -> Result<(), CompileError> {
    patrol_stroke_length_units(el, element_name, "stroke-dasharray")
}

/// The used-value bounds for a fixed Web `<length>` consumed by SVG
/// presentation properties.
///
/// Blink mixes CSS lengths with SVG user-unit lengths by clamping the former
/// to its asymmetric fixed-point layout range. The positive integer ceiling,
/// `INT_MAX / 64 - 2` = 33,554,429, rounds to 33,554,428 as `f32`; the negative
/// floor, `INT_MIN / 64 + 2` = -33,554,430, is exactly representable. The
/// distinction is visible after dash-phase modulo (measured: on a 12-unit
/// cycle an extreme negative fixed offset starts at phase 6, not phase 4).
/// Geometry currently refuses outside this range instead of silently feeding
/// backend coordinates it cannot preserve; only the stroke resolver has an
/// exact Chromium-baked clamp and may substitute the boundary value.
pub(crate) const WEB_USED_LENGTH_MIN: f32 = (i32::MIN / 64 + 2) as f32;
pub(crate) const WEB_USED_LENGTH_MAX: f32 = (i32::MAX / 64 - 2) as f32;

fn clamp_web_used_length(length: Length) -> f32 {
    length.px().clamp(WEB_USED_LENGTH_MIN, WEB_USED_LENGTH_MAX)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum PercentageResolutionError {
    PrecisionAlias,
}

const STROKE_WIDTH_PERCENTAGE_PRECISION_ALIAS: &str =
    "stroke-width percentage precision alias loses Chromium used-value provenance";
const STROKE_DASHOFFSET_PERCENTAGE_PRECISION_ALIAS: &str =
    "stroke-dashoffset percentage precision alias loses Chromium used-value provenance";
const MAX_FINITE_F32_BITS: u32 = f32::MAX.to_bits();
const AFTER_MAX_FINITE_F32_BITS: u64 = MAX_FINITE_F32_BITS as u64 + 1;

/// Remove the ordinary CSS priority annotation before classifying the value.
/// Comments have already been stripped, so this handles both `!important` and
/// `! important` without interpreting any other part of the declaration.
fn trim_css_important(value: &str) -> &str {
    let value = trim_svg_whitespace(value);
    let Some(keyword_start) = value.len().checked_sub("important".len()) else {
        return value;
    };
    let Some(keyword) = value.get(keyword_start..) else {
        return value;
    };
    if !keyword.eq_ignore_ascii_case("important") {
        return value;
    }
    let Some(before_keyword) = value.get(..keyword_start) else {
        return value;
    };
    let before_keyword = trim_svg_whitespace(before_keyword);
    before_keyword
        .strip_suffix('!')
        .map(trim_svg_whitespace)
        .unwrap_or(value)
}

/// Whether authored percentage text has numeric or arithmetic provenance that
/// the pinned cascade erases before [`resolve_web_percentage_length`] sees it.
///
/// cssparser accumulates a percentage's source number in `f64`, divides by
/// 100, and only then stores the normalized `f32`. Blink retains the authored
/// number through a different rounding boundary before applying the viewport
/// basis. Usually those routes agree. A literal such as
/// `57384.267578125007%` proves they do not always: normalizing the raw `f64`
/// and normalizing its nearest `f32` land in adjacent buckets, and Chromium's
/// raster differs from the other source represented by Stylo's bucket.
///
/// A bare percentage (or identity `calc(<percentage>)` wrapper) is admitted
/// only when the two normalization orders agree. Any actual percentage-bearing
/// math refuses conservatively: its operations have already been folded out of
/// the computed value, and re-evaluating a CSS math expression here would be a
/// second matcher. The patrol is intentionally one-way — uncertainty adds a
/// named refusal and can never admit a guessed value.
fn stroke_percentage_source_loses_provenance(value: &str) -> bool {
    let without_comments = strip_css_comments(value);
    let mut candidate = trim_css_important(&without_comments);

    loop {
        if let Some(number) = candidate.strip_suffix('%') {
            let number = trim_svg_whitespace(number);
            if dots_carry_digits(number)
                && let Some(authored) = number.parse::<f64>().ok().filter(|n| n.is_finite())
            {
                let raw_normalized = (authored / 100.0) as f32;
                let f32_normalized = (f64::from(authored as f32) / 100.0) as f32;
                return raw_normalized.to_bits() != f32_normalized.to_bits();
            }
            // An expression can also end in `%`; classify it below rather
            // than mistaking mixed `calc(2px + 10%)` for a direct number.
        }

        // `calc(N%)` has no arithmetic history beyond its direct percentage.
        // Unwrap only that syntactic shell; an operator, another function, or
        // extra parentheses remains in `candidate` and refuses below.
        let Some(name) = candidate.get(..4) else {
            return candidate.contains('%');
        };
        let Some(after_name) = candidate.get(4..) else {
            return candidate.contains('%');
        };
        if !name.eq_ignore_ascii_case("calc")
            || !after_name.starts_with('(')
            || !after_name.ends_with(')')
        {
            return candidate.contains('%');
        }
        candidate = trim_svg_whitespace(&after_name[1..after_name.len() - 1]);
    }
}

/// First non-negative finite `f32` percentage `N` whose normalized cssparser
/// value, `(f64::from(N) / 100.0) as f32`, is greater than (or, when `strict`
/// is false, equal to) `computed_fraction`.
///
/// Positive finite floats sort in their bit order, and division by a positive
/// constant is monotone, so this is a fixed 31-step search rather than a
/// second parse of authored CSS.
fn percentage_preimage_lower_bound(computed_fraction: f32, strict: bool) -> u64 {
    let mut low = 0_u64;
    let mut high = AFTER_MAX_FINITE_F32_BITS;
    while low < high {
        let middle = low + (high - low) / 2;
        let authored = f32::from_bits(middle as u32);
        // cssparser's tokenizer accumulates the authored number and divides
        // the percentage in f64, then stores only the normalized f32.
        let normalized = (f64::from(authored) / 100.0_f64) as f32;
        let move_right = if strict {
            normalized <= computed_fraction
        } else {
            normalized < computed_fraction
        };
        if move_right {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// Resolve a pure percentage stroke distance with Blink's float operation
/// order.
///
/// The authored-source patrol above has already refused raw `f64`
/// normalization mismatches and percentage-bearing arithmetic. For the
/// remaining recoverable direct percentages, cssparser stores only the
/// normalized `f32` while Blink retains the authored `f32` number until it
/// evaluates `basis * N / 100`. Dividing before the computed-value boundary is
/// still not invertible: adjacent authored percentages can arrive as the same
/// Stylo fraction while producing distinct Blink used values (most sharply
/// when only one intermediate overflows).
///
/// The complete f32-authored preimage is a contiguous range of float bit
/// patterns, found by the two searches above. Blink's used-value operation is
/// monotone for these non-negative facts, so equal endpoint results prove that
/// every member has one result. Distinct endpoints cannot be reconstructed
/// from the computed value and refuse rather than silently choosing one
/// author's pixels. A computed fraction with no recoverable f32 preimage is
/// outside this numeric-precision boundary and refuses too.
fn resolve_web_percentage_length(
    computed_fraction: f32,
    basis: f32,
) -> Result<f32, PercentageResolutionError> {
    if !computed_fraction.is_finite()
        || computed_fraction < 0.0
        || !basis.is_finite()
        || basis < 0.0
    {
        return Err(PercentageResolutionError::PrecisionAlias);
    }

    let first = percentage_preimage_lower_bound(computed_fraction, false);
    let after = percentage_preimage_lower_bound(computed_fraction, true);
    if first == after {
        return Err(PercentageResolutionError::PrecisionAlias);
    }

    let blink_result = |authored: f32| {
        let resolved = basis * authored / 100.0;
        if resolved == f32::INFINITY {
            f32::MAX
        } else {
            resolved
        }
    };
    let lower = blink_result(f32::from_bits(first as u32));
    let upper = blink_result(f32::from_bits((after - 1) as u32));
    if lower.to_bits() != upper.to_bits() {
        return Err(PercentageResolutionError::PrecisionAlias);
    }
    Ok(lower)
}

/// Signed companion to [`resolve_web_percentage_length`]. Percentage
/// normalization is sign-symmetric; the non-negative preimage proof therefore
/// resolves the magnitude once and restores the computed sign exactly.
fn resolve_web_signed_percentage_length(
    computed_fraction: f32,
    basis: f32,
) -> Result<f32, PercentageResolutionError> {
    if !computed_fraction.is_finite() {
        return Err(PercentageResolutionError::PrecisionAlias);
    }
    let magnitude = resolve_web_percentage_length(computed_fraction.abs(), basis)?;
    Ok(magnitude.copysign(computed_fraction))
}

#[cfg(test)]
mod percentage_resolution_tests {
    use super::*;

    #[test]
    fn authored_percentage_patrol_keeps_only_recoverable_direct_values() {
        for safe in [
            "3.4e38%",
            "5e36%",
            "10%",
            "1e9%",
            "calc(3.4e38%)",
            "CALC( 10% )",
        ] {
            assert!(
                !stroke_percentage_source_loses_provenance(safe),
                "recoverable direct percentage {safe:?}"
            );
        }

        assert!(stroke_percentage_source_loses_provenance(
            "57384.267578125007%"
        ));
        assert!(stroke_percentage_source_loses_provenance(
            "calc(57384.265625% + 0.001953125007%)"
        ));
        assert!(stroke_percentage_source_loses_provenance(
            "calc(28692.1337890625035% * 2)"
        ));
    }

    #[test]
    fn adjacent_authored_percentages_straddling_blink_overflow_refuse() {
        let computed = f32::from_bits(0x7923_d70a);
        for authored_bits in [0x7c7f_ffff, 0x7c80_0000] {
            let authored = f32::from_bits(authored_bits);
            assert_eq!(
                (f64::from(authored) / 100.0_f64) as f32,
                computed,
                "both adjacent authored floats normalize to the same Stylo fact"
            );
        }
        assert_eq!(
            resolve_web_percentage_length(computed, 64.0),
            Err(PercentageResolutionError::PrecisionAlias)
        );

        assert_eq!(
            resolve_web_percentage_length(computed, 63.0),
            Err(PercentageResolutionError::PrecisionAlias),
            "finite endpoint results differ by one ULP"
        );
        let finite = resolve_web_percentage_length(computed, 1.0).expect("one finite result");
        assert!(finite.is_finite() && finite < f32::MAX);
        assert_eq!(
            resolve_web_percentage_length(computed, 65.0),
            Ok(f32::MAX),
            "both endpoints overflow"
        );
    }

    #[test]
    fn percentage_preimage_edges_are_bounded() {
        assert_eq!(resolve_web_percentage_length(0.0, 0.0), Ok(0.0));
        assert_eq!(
            resolve_web_percentage_length(0.0, 64.0),
            Err(PercentageResolutionError::PrecisionAlias),
            "the zero fraction has a subnormal authored preimage with distinct results"
        );
        assert_eq!(
            resolve_web_percentage_length(f32::MAX, 0.5),
            Err(PercentageResolutionError::PrecisionAlias),
            "no finite authored percentage normalizes to f32::MAX"
        );

        let largest_normalized = f32::MAX / 100.0;
        assert_eq!(
            resolve_web_percentage_length(largest_normalized, 64.0),
            Ok(f32::MAX)
        );

        for invalid in [f32::INFINITY, f32::NAN, -1.0] {
            assert_eq!(
                resolve_web_percentage_length(invalid, 64.0),
                Err(PercentageResolutionError::PrecisionAlias)
            );
        }
    }

    #[test]
    fn ordinary_and_aliased_finite_percentages_compare_the_full_preimage() {
        assert_eq!(
            resolve_web_percentage_length(10.0_f32 / 100.0, 64.0),
            Ok(6.4),
            "10% has one authored-f32 preimage"
        );
        assert_eq!(
            resolve_web_percentage_length(100.0_f32 / 100.0, 64.0),
            Ok(64.0),
            "100% keeps its exact result"
        );

        let one_percent = 1.0_f32 / 100.0;
        assert_eq!(
            resolve_web_percentage_length(one_percent, 64.0),
            Ok(0.64),
            "the two authored endpoints round to one result at this basis"
        );
        assert_eq!(
            resolve_web_percentage_length(one_percent, 3.0),
            Err(PercentageResolutionError::PrecisionAlias),
            "the same endpoints produce adjacent used values at this basis"
        );
    }

    #[test]
    fn signed_percentage_resolution_reuses_the_magnitude_proof() {
        assert_eq!(
            resolve_web_signed_percentage_length(-10.0_f32 / 100.0, 64.0),
            Ok(-6.4)
        );
        assert_eq!(
            resolve_web_signed_percentage_length(-1.0_f32 / 100.0, 3.0),
            Err(PercentageResolutionError::PrecisionAlias)
        );
        assert_eq!(
            resolve_web_signed_percentage_length(f32::NEG_INFINITY, 64.0),
            Err(PercentageResolutionError::PrecisionAlias)
        );
    }

    #[test]
    fn fixed_used_length_range_is_asymmetric() {
        assert_eq!(WEB_USED_LENGTH_MIN, -33_554_430.0);
        assert_eq!(WEB_USED_LENGTH_MAX, 33_554_428.0);
        assert_eq!(
            clamp_web_used_length(Length::new(-3.4e38)),
            WEB_USED_LENGTH_MIN
        );
        assert_eq!(
            clamp_web_used_length(Length::new(3.4e38)),
            WEB_USED_LENGTH_MAX
        );
    }
}

/// Resolve the SVG stroke from the one cascade, as typed values — the same
/// ingress discipline as [`resolve_fill`], so presentation attributes,
/// stylesheet rules, inheritance through containers, unit-bearing lengths
/// (`8px`, `0.5em`) and CSS keyword case-insensitivity all come from the
/// cascade rather than from an attribute parse here.
///
/// `None` means nothing is stroked: `stroke: none`, or a zero width. Chromium
/// paints nothing in both cases (measured), so this is an admitted nothing and
/// not a hole.
///
/// A negative `stroke-width` never arrives: it fails the property's
/// non-negative grammar, so the cascade drops the declaration and this read
/// sees the inherited or initial value — exactly what Chromium paints.
fn resolve_stroke_width(
    el: HtmlElement<'_>,
    element_name: &str,
    bases: PercentBases,
) -> Result<f32, CompileError> {
    let destination_data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    let destination_style: &ComputedValues = destination_data.styles.primary();
    match destination_style.clone_stroke_width() {
        SVGLength::ContextValue => Err(CompileError::UnsupportedStroke(
            "stroke-width: context-value".to_string(),
        )),
        SVGLength::LengthPercentage(width) => match width.0.to_length() {
            Some(length) => {
                patrol_stroke_width_units(el, element_name)?;
                Ok(clamp_web_used_length(length))
            }
            None => match width.0.to_percentage() {
                Some(percentage) => {
                    patrol_stroke_width_percentage_provenance(el)?;
                    resolve_web_percentage_length(percentage.0, bases.diagonal()).map_err(
                        |PercentageResolutionError::PrecisionAlias| {
                            CompileError::UnsupportedStroke(
                                STROKE_WIDTH_PERCENTAGE_PRECISION_ALIAS.to_string(),
                            )
                        },
                    )
                }
                None => Err(CompileError::UnsupportedStroke(
                    "a calc() stroke-width mixing lengths and percentages is not consumed"
                        .to_string(),
                )),
            },
        },
    }
}

struct StrokeResolution {
    stroke: Option<Stroke>,
    opacity_pass: bool,
    /// A non-none selected stroke may still enlarge SVG drawable bounds when
    /// its paint is transparent or its server is unresolved. The exact extent
    /// is absent from FrameNode; source-origin-sensitive groups must patrol it.
    omitted_extent: bool,
    /// A resolved local solid stroke's width remains a drawable contribution
    /// even when zero alpha normalizes its paint to absence.
    omitted_local_width: Option<f32>,
}

/// Blink's `markerUnits="strokeWidth"` scale for a non-scaling-stroke client.
///
/// The affine values have already crossed the resolved f32 contract. Blink
/// suppresses the marker when that backend matrix cannot supply a finite,
/// nonzero f32 determinant; only the RMS accumulation widens to f64 before the
/// returned scale re-enters Blink's f32 fact.
fn non_scaling_stroke_marker_width(width: f32, transform: AffineTransform) -> f32 {
    let [[a, c, _], [b, d, _]] = transform.matrix;
    let determinant = a * d - b * c;
    if determinant == 0.0 || !determinant.is_finite() {
        return 0.0;
    }
    let sum = f64::from(a) * f64::from(a)
        + f64::from(b) * f64::from(b)
        + f64::from(c) * f64::from(c)
        + f64::from(d) * f64::from(d);
    let scale = (sum / 2.0).sqrt() as f32;
    if scale > 0.0 && scale.is_finite() {
        width / scale
    } else {
        0.0
    }
}

#[cfg(test)]
mod vector_effect_marker_tests {
    use super::*;

    #[test]
    fn marker_stroke_width_uses_blinks_rms_affine_scale() {
        assert_eq!(
            non_scaling_stroke_marker_width(
                8.0,
                AffineTransform::from_acebdf(2.0, 0.0, 0.0, 0.0, 2.0, 0.0),
            ),
            4.0
        );
        assert_eq!(
            non_scaling_stroke_marker_width(
                8.0,
                AffineTransform::from_acebdf(0.0, -1.0, 0.0, 1.0, 0.0, 0.0),
            ),
            8.0,
            "a rotation has unit RMS scale"
        );
        let non_uniform = non_scaling_stroke_marker_width(
            8.0,
            AffineTransform::from_acebdf(2.0, 0.0, 0.0, 0.0, 1.0, 0.0),
        );
        assert_eq!(non_uniform, 8.0 / 2.5_f32.sqrt());
    }

    #[test]
    fn marker_stroke_width_suppresses_backend_unusable_maps() {
        for transform in [
            AffineTransform::from_acebdf(1.0, 2.0, 0.0, 2.0, 4.0, 0.0),
            AffineTransform::from_acebdf(1.0e-30, 0.0, 0.0, 0.0, 1.0e-30, 0.0),
            AffineTransform::from_acebdf(1.0e30, 0.0, 0.0, 0.0, 1.0e30, 0.0),
        ] {
            assert_eq!(non_scaling_stroke_marker_width(8.0, transform), 0.0);
        }
    }
}

/// Resolve the direct `vector-effect` presentation hint at the Stylo boundary.
///
/// The pinned cascade has no Servo `vector-effect` longhand, so there is no
/// computed value to read and no honest matcher to add around it. Authored CSS
/// stays in [`CASCADE_PROPERTIES_NOT_REPRESENTED`]; this function owns only the
/// direct attribute spelling. The property is not inherited, but an explicit
/// `inherit` exposes the direct parent computed value, so a missing or invalid
/// parent hint stops at the initial local-space member rather than skipping to
/// a more distant ancestor.
fn resolve_vector_effect_space(element: HtmlElement<'_>) -> Result<StrokeSpace, CompileError> {
    use cssparser::{Parser, ParserInput, Token};

    let mut candidate = Some(element);
    while let Some(current) = candidate {
        let Some(raw) = get_attr(current, "vector-effect") else {
            return Ok(StrokeSpace::Local);
        };
        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        let parsed: Result<_, cssparser::ParseError<'_, ()>> =
            parser.parse_entirely(|input| input.expect_ident_cloned().map_err(Into::into));
        if let Ok(ident) = parsed {
            match ident.to_ascii_lowercase().as_str() {
                "non-scaling-stroke" => return Ok(StrokeSpace::Frame),
                "inherit" => {
                    candidate = current.traversal_parent();
                    continue;
                }
                // `none` is the initial member. `unset` therefore selects it
                // for this non-inherited property; the two revert spellings
                // remove the presentation hint and reach the same result.
                "none" | "initial" | "unset" | "revert" | "revert-layer" => {
                    return Ok(StrokeSpace::Local);
                }
                // Chromium 149 drops malformed identifiers and every tested
                // draft/at-risk grammar member to the initial `none` result.
                _ => return Ok(StrokeSpace::Local),
            }
        }

        let mut input = ParserInput::new(&raw);
        let mut parser = Parser::new(&mut input);
        if let Ok(Token::Function(name)) = parser.next() {
            let name = name.as_ref().to_ascii_lowercase();
            return Err(CompileError::UnsupportedStroke(format!(
                "vector-effect presentation attribute uses {name}(), whose computed result is not represented at this Stylo pin"
            )));
        }
        // Every other malformed value contributes no presentation hint.
        return Ok(StrokeSpace::Local);
    }
    Ok(StrokeSpace::Local)
}

impl StrokeResolution {
    fn none() -> Self {
        Self {
            stroke: None,
            opacity_pass: false,
            omitted_extent: false,
            omitted_local_width: None,
        }
    }
}

fn resolve_stroke(
    el: HtmlElement<'_>,
    element_name: &str,
    path_length_geometry: Option<&Geometry>,
    servers: &PaintServers<'_>,
    patterns: &PatternCompiler<'_>,
    active_patterns: &[NodeId],
    paint_contexts: &[PaintContext<'_>],
    consumer_box: Rectangle,
    destination_to_frame: AffineTransform,
    bases: PercentBases,
    extra_opacity: f32,
) -> Result<StrokeResolution, CompileError> {
    let data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    let style: &ComputedValues = data.styles.primary();
    // Context paint that resolves to no paint is still not computed `none`
    // for Chromium's stroke bounding box. Preserve that distinction before
    // following the context relation (which may also have no provider).
    let computed_stroke_is_none = matches!(style.clone_stroke().kind, SVGPaintKind::None);
    let computed_stroke_is_color = matches!(style.clone_stroke().kind, SVGPaintKind::Color(_));

    // Direct colours, valid paint servers, and invalid-reference fallbacks
    // stage element opacity exactly as [`resolve_fill`] describes.
    let paint_opacity = match style.clone_stroke_opacity() {
        SVGOpacity::Opacity(value) => value,
        other => {
            return Err(CompileError::UnsupportedStroke(format!(
                "stroke-opacity {other:?} is a context value this slice does not consume"
            )));
        }
    };
    let solid_opacity = paint_opacity * extra_opacity;
    drop(data);
    let Some(selected) = select_paint(el, PaintProperty::Stroke, paint_contexts)
        .map_err(CompileError::UnsupportedStroke)?
    else {
        return Ok(StrokeResolution {
            stroke: None,
            opacity_pass: false,
            omitted_extent: !computed_stroke_is_none,
            omitted_local_width: None,
        });
    };
    let owner_data = selected
        .owner
        .borrow_data()
        .ok_or(CompileError::MissingComputedStyle)?;
    let owner_style: &ComputedValues = owner_data.styles.primary();
    let paint = selected.value;
    let stroke_fallback = || match &paint.fallback {
        style::values::generics::svg::SVGPaintFallback::Color(color) => {
            admitted_srgb(owner_style.resolve_color(color), solid_opacity)
                .map(PaintStack::solid)
                .map(PaintResolution::selected)
                .map_err(CompileError::UnsupportedStroke)
        }
        _ => Ok(PaintResolution::none()),
    };
    let paint = match paint.kind {
        SVGPaintKind::None => {
            return Ok(StrokeResolution {
                stroke: None,
                opacity_pass: false,
                omitted_extent: !computed_stroke_is_none,
                omitted_local_width: None,
            });
        }
        SVGPaintKind::Color(ref color) => {
            admitted_srgb(owner_style.resolve_color(color), solid_opacity)
                .map(PaintStack::solid)
                .map(PaintResolution::selected)
                .map_err(CompileError::UnsupportedStroke)?
        }
        SVGPaintKind::PaintServer(ref url) => {
            // The stroke's paint box is the geometry's own box — the stroke's
            // inked reach beyond it pads (measured).
            match resolve_paint_server_stack(
                servers,
                patterns,
                active_patterns,
                url,
                || context_reference_space(selected.context, consumer_box, destination_to_frame),
                consumer_box,
                bases,
                paint_opacity,
                extra_opacity,
                "stroke",
            )? {
                Some(resolved) => resolved.with_alpha_factor(extra_opacity),
                None => stroke_fallback()?,
            }
        }
        SVGPaintKind::ContextFill | SVGPaintKind::ContextStroke => {
            unreachable!("select_paint removes every context relation")
        }
    };
    if !paint.opacity_pass {
        // Paint-server failure is not computed `stroke:none`. Chromium's
        // visual rectangle can retain the selected stroke's extent even when
        // no drawing/opacity pass survives. Conservatively retain that risk;
        // do not resolve otherwise-inert width grammar solely for this patrol.
        return Ok(StrokeResolution {
            stroke: None,
            opacity_pass: false,
            omitted_extent: true,
            omitted_local_width: None,
        });
    }

    // A valid transparent paint still records the stroke pass Chromium's
    // opacity fold sees. Width zero is different: no stroke pass exists.
    let width = resolve_stroke_width(el, element_name, bases)?;
    if width == 0.0 {
        return Ok(StrokeResolution::none());
    }
    if paint.paints.is_empty() {
        return Ok(StrokeResolution {
            stroke: None,
            opacity_pass: true,
            omitted_extent: true,
            // A previously inert vector-effect grammar is not newly admitted:
            // an unproved spelling simply leaves the composition patrol intact.
            omitted_local_width: (computed_stroke_is_color
                && matches!(resolve_vector_effect_space(el), Ok(StrokeSpace::Local)))
            .then_some(width),
        });
    }

    let paints = paint.paints;

    let destination_data = el.borrow_data().ok_or(CompileError::MissingComputedStyle)?;
    let destination_style: &ComputedValues = destination_data.styles.primary();

    // Computed values have already lost the authored unit and substitution
    // provenance. Patrol every ingress before looking at the typed list: a
    // basis-less unit or var() can compute to the empty initial value in this
    // build while Chromium still paints a dash cycle, so `Values([])` is not
    // permission to skip the authored-text guard.
    patrol_stroke_dasharray_units(el, element_name)?;
    let (dash_intervals, path_length_scale) = match destination_style.clone_stroke_dasharray() {
        SVGStrokeDashArray::ContextValue => {
            return Err(CompileError::UnsupportedStroke(
                "stroke-dasharray: context-value".to_string(),
            ));
        }
        SVGStrokeDashArray::Values(values) if values.is_empty() => (None, 1.0),
        SVGStrokeDashArray::Values(values) => {
            // Chromium computes one local geometry metric, divides it by the
            // authored pathLength, and multiplies every already-resolved dash
            // distance by that same f32 scale. The scale belongs to this Web
            // producer: rframe still receives final local-space intervals and
            // phase, with no source calibration relation crossing the seam.
            let path_length_scale = match path_length_geometry {
                Some(geometry) => {
                    let authored_path_length = get_attr(el, "pathLength");
                    crate::svg_path_length::dash_scale(geometry, authored_path_length.as_deref())
                }
                None => 1.0,
            };
            let mut intervals = Vec::with_capacity(values.len() * 2);
            for value in values.iter() {
                // Blink applies the Web used-length ceiling to a pure resolved
                // `<length>` (including an SVG number and a calc() simplified
                // to one length), but not to a percentage-bearing value. Keep
                // that typed distinction through resolution: clamping the
                // resolved result wholesale would change percentage cycles.
                let interval = match value.0.to_length() {
                    Some(length) => clamp_web_used_length(length),
                    None => value.0.resolve(Length::new(bases.diagonal())).px(),
                };
                intervals.push(interval * path_length_scale);
            }
            if !intervals.len().is_multiple_of(2) {
                intervals.extend_from_within(..);
            }
            let intervals = match StrokeDashIntervals::new(intervals) {
                Ok(intervals) => intervals,
                // Chromium retains the declaration but drops the dash path
                // effect when percentage resolution produces a non-finite
                // member or repeated-cycle sum. Dash absence is therefore a
                // solid stroke with the authored cap, not a refusal and not an
                // invisible stroke.
                Err(
                    StrokeDashIntervalsError::NonFiniteInterval { .. }
                    | StrokeDashIntervalsError::UnrepresentableCycleLength,
                ) => None,
                Err(error) => {
                    return Err(CompileError::UnsupportedStroke(format!(
                        "stroke-dasharray did not resolve to one checked cycle: {error}"
                    )));
                }
            };
            (intervals, path_length_scale)
        }
    };

    // Dashoffset is inert unless a positive cycle survived normalization. A
    // present cycle receives one signed local-space phase from the same typed
    // cascade. The resolved contract is the sole modulo owner; this producer
    // supplies Blink-shaped used lengths and percentage results only.
    let dash = match dash_intervals {
        None => None,
        Some(intervals) => {
            patrol_stroke_dashoffset_units(el, element_name)?;
            let phase = match destination_style.clone_stroke_dashoffset() {
                SVGLength::ContextValue => {
                    return Err(CompileError::UnsupportedStroke(
                        "stroke-dashoffset: context-value".to_string(),
                    ));
                }
                SVGLength::LengthPercentage(offset) => match offset.to_length() {
                    Some(length) => clamp_web_used_length(length),
                    None => {
                        // Any percentage-bearing arithmetic has lost its
                        // operation history here. The source patrol refuses it
                        // conservatively; a direct percentage then still has
                        // to prove that its complete authored-f32 preimage
                        // produces one Chromium used value.
                        patrol_stroke_dashoffset_percentage_provenance(el)?;
                        let Some(percentage) = offset.to_percentage() else {
                            return Err(CompileError::UnsupportedStroke(
                                STROKE_DASHOFFSET_PERCENTAGE_PRECISION_ALIAS.to_string(),
                            ));
                        };
                        match resolve_web_signed_percentage_length(percentage.0, bases.diagonal()) {
                            Ok(phase) => phase,
                            Err(PercentageResolutionError::PrecisionAlias) => {
                                return Err(CompileError::UnsupportedStroke(
                                    STROKE_DASHOFFSET_PERCENTAGE_PRECISION_ALIAS.to_string(),
                                ));
                            }
                        }
                    }
                },
            };
            let phase = phase * path_length_scale;
            if phase.is_finite() {
                Some(StrokeDash::new(intervals, phase).map_err(|error| {
                    CompileError::UnsupportedStroke(format!(
                        "stroke-dashoffset did not resolve to one checked phase: {error}"
                    ))
                })?)
            } else {
                // A zero or sufficiently small authored pathLength can leave
                // the scaled cycle finite while overflowing the scaled phase.
                // Chromium's Skia path-effect construction rejects that phase,
                // so the dash effect disappears and the stroke stays solid.
                None
            }
        }
    };

    let cap = match destination_style.clone_stroke_linecap() {
        StyloLinecap::Butt => StrokeCap::Butt,
        StyloLinecap::Round => StrokeCap::Round,
        StyloLinecap::Square => StrokeCap::Square,
    };
    // Three variants is the full supported grammar, not a subset: the
    // SVG2-only `miter-clip` and `arcs` are invalid declarations in Chromium
    // too (measured — byte-identical to `miter`, and an invalid style-attribute
    // spelling drops so a valid attribute survives), so Stylo's three-keyword
    // parse lands both admissions on the same fallback by construction.
    let join = match destination_style.clone_stroke_linejoin() {
        StyloLinejoin::Miter => StrokeJoin::Miter,
        StyloLinejoin::Round => StrokeJoin::Round,
        StyloLinejoin::Bevel => StrokeJoin::Bevel,
    };
    // Carried as resolved, including a limit below 1 that no miter can satisfy:
    // the backend bevels it, which is what Chromium does with the same value.
    let miter_limit = destination_style.clone_stroke_miterlimit().0;

    // The cascade's non-negative types make a rejection here unreachable from a
    // document, so it would be this compiler's bug — named, never painted.
    // Resolve construction space only after proving that this element owns a
    // drawable stroke. An unsupported substitution function is inert when
    // there is no stroke to construct; markerUnits="strokeWidth" performs its
    // own resolution above because markers remain meaningful without stroke
    // paint.
    let vector_effect_space = resolve_vector_effect_space(el)?;
    let stroke = Stroke::new_with_dash(paints, width, cap, join, miter_limit, dash)
        .map_err(|error| CompileError::UnsupportedStroke(error.to_string()))?
        .map(|stroke| stroke.with_space(vector_effect_space));
    Ok(StrokeResolution {
        stroke,
        opacity_pass: true,
        omitted_extent: false,
        omitted_local_width: None,
    })
}

/// Admit a cascaded absolute color only where its fidelity is gated: the
/// opaque sRGB values the Chromium-baked primitive suite covers. Any other
/// color space would pass through an unverified conversion and per-channel
/// clamp refuses explicitly until its own capability step bakes fixtures.
///
/// The translucency rung folds paint alpha here: the color's own alpha and
/// the paint-level opacity (`fill-opacity` / `stroke-opacity`) multiply in
/// float and quantize **once** — Chromium composites the product, not the
/// quantized factors, and the multiplied cell is baked to pin the rounding.
///
/// The *reason* is returned rather than the error, so each caller names its own
/// property: the same unusable color is an unsupported `fill` in
/// [`resolve_fill`] and an unsupported `stroke` in [`resolve_stroke`], and a
/// declared hole that names the wrong property misdirects whoever reads it.
pub(crate) fn admitted_srgb(color: AbsoluteColor, paint_opacity: f32) -> Result<CGColor, String> {
    if color.color_space != ColorSpace::Srgb {
        return Err(format!(
            "color space {:?} is not yet gated against Chromium",
            color.color_space
        ));
    }
    let c = color.raw_components();
    Ok(CGColor::from_rgba(
        to_u8(c[0]),
        to_u8(c[1]),
        to_u8(c[2]),
        to_u8(color.alpha * paint_opacity),
    ))
}

fn to_u8(component: f32) -> u8 {
    (component.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn parse_viewbox(v: &str) -> Result<(f32, f32, f32, f32), CompileError> {
    let parts = parse_viewbox_numbers(v)?;
    if parts[2] <= 0.0 || parts[3] <= 0.0 {
        return Err(CompileError::BadViewBox(v.to_string()));
    }
    Ok((parts[0], parts[1], parts[2], parts[3]))
}

fn parse_nested_viewbox(v: &str) -> Result<NestedViewBox, CompileError> {
    let parts = parse_viewbox_numbers(v)?;
    if parts[2] < 0.0 || parts[3] < 0.0 {
        return Err(CompileError::BadViewBox(v.to_string()));
    }
    if parts[2] == 0.0 || parts[3] == 0.0 {
        return Ok(NestedViewBox::Degenerate);
    }
    Ok(NestedViewBox::Mapped((
        parts[0], parts[1], parts[2], parts[3],
    )))
}

fn parse_viewbox_numbers(v: &str) -> Result<[f32; 4], CompileError> {
    // Support the explicit proving-shell grammar: four finite numbers
    // separated by ASCII whitespace and/or one comma. Empty comma groups are
    // malformed; reject them instead of filtering repeated/trailing commas.
    // More compact SVG number-list forms remain unsupported rather than
    // guessed.
    let comma_groups: Vec<&str> = v.split(',').collect();
    if comma_groups
        .iter()
        .any(|group| trim_svg_whitespace(group).is_empty())
    {
        return Err(CompileError::BadViewBox(v.to_string()));
    }
    let tokens: Vec<&str> = comma_groups
        .iter()
        .flat_map(|group| group.split_ascii_whitespace())
        .collect();
    if tokens.len() != 4 {
        return Err(CompileError::BadViewBox(v.to_string()));
    }
    let mut parts = [0.0f32; 4];
    for (index, token) in tokens.iter().enumerate() {
        let value = token
            .parse::<f32>()
            .map_err(|_| CompileError::BadViewBox(v.to_string()))?;
        if !value.is_finite() {
            return Err(CompileError::BadViewBox(v.to_string()));
        }
        parts[index] = value;
    }
    Ok(parts)
}

/// The `preserveAspectRatio` fit mode: how the viewBox scales into the
/// viewport (SVG2 §8.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// `none`: non-uniform scale, each axis fills the viewport exactly.
    None,
    /// `meet`: uniform scale, the whole viewBox fits inside the viewport.
    Meet,
    /// `slice`: uniform scale, the viewBox covers the whole viewport (the
    /// overhang is cut by the frame's viewport clip).
    Slice,
}

/// One axis of the `preserveAspectRatio` alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Min,
    Mid,
    Max,
}

/// A parsed `preserveAspectRatio` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PreserveAspectRatio {
    fit: Fit,
    align_x: Align,
    align_y: Align,
}

impl Default for PreserveAspectRatio {
    /// The SVG default: `xMidYMid meet`.
    fn default() -> Self {
        Self {
            fit: Fit::Meet,
            align_x: Align::Mid,
            align_y: Align::Mid,
        }
    }
}

/// Parse `preserveAspectRatio` with the exact SVG2 grammar Chromium
/// implements: an alignment keyword (`none` or one of the nine
/// case-sensitive `x{Min,Mid,Max}Y{Min,Mid,Max}` forms) optionally followed
/// by `meet` or `slice`. The frozen donor's permissive fallback-to-default
/// (`crates/htmlcss/src/svg/dom/attrs.rs`) is deliberately not ported:
/// malformed grammar refuses loudly, the same posture as [`parse_viewbox`],
/// where Chromium silently renders the default `xMidYMid meet` mapping.
/// That includes the SVG 1.1 `defer` prefix: SVG2 dropped it, and Chromium
/// treats any value carrying it as unparseable (falling back to the
/// default), so it is malformed grammar here — a future rung must never
/// "restore" it by honoring the remainder of the value.
fn parse_preserve_aspect_ratio(v: &str) -> Result<PreserveAspectRatio, CompileError> {
    let tokens: Vec<&str> = v.split_ascii_whitespace().collect();
    let (align_token, fit_token) = match tokens.as_slice() {
        [align] => (*align, None),
        [align, fit] => (*align, Some(*fit)),
        _ => return Err(CompileError::BadPreserveAspectRatio(v.to_string())),
    };
    let (align_x, align_y) = match align_token {
        "none" | "xMinYMin" => (Align::Min, Align::Min),
        "xMidYMin" => (Align::Mid, Align::Min),
        "xMaxYMin" => (Align::Max, Align::Min),
        "xMinYMid" => (Align::Min, Align::Mid),
        "xMidYMid" => (Align::Mid, Align::Mid),
        "xMaxYMid" => (Align::Max, Align::Mid),
        "xMinYMax" => (Align::Min, Align::Max),
        "xMidYMax" => (Align::Mid, Align::Max),
        "xMaxYMax" => (Align::Max, Align::Max),
        _ => return Err(CompileError::BadPreserveAspectRatio(v.to_string())),
    };
    let fit = match (align_token, fit_token) {
        // `none` still permits an explicit meet|slice token grammatically;
        // the token is validated, then ignored per spec.
        ("none", None | Some("meet" | "slice")) => Fit::None,
        (_, None | Some("meet")) => Fit::Meet,
        (_, Some("slice")) => Fit::Slice,
        _ => return Err(CompileError::BadPreserveAspectRatio(v.to_string())),
    };
    Ok(PreserveAspectRatio {
        fit,
        align_x,
        align_y,
    })
}

/// The viewBox → viewport transform (SVG2 §8.2 `computeViewBoxTransform`):
/// translate to the aligned offset, scale by the fitted factors, translate
/// by the negated viewBox origin. A near-literal transplant of the frozen
/// donor's `compute_viewbox_matrix`
/// (`crates/htmlcss/src/svg/layout/viewport.rs`), itself Blink-shaped
/// (`core/svg/svg_svg_element.cc` ViewBoxToViewTransform as applied by
/// `core/paint/svg_root_painter.cc`); the root viewport origin is (0, 0)
/// here, so the donor's viewport-offset terms drop out.
fn viewbox_to_viewport_transform(
    viewport: (f32, f32),
    viewbox: (f32, f32, f32, f32),
    par: PreserveAspectRatio,
) -> AffineTransform {
    let (vp_w, vp_h) = viewport;
    let (vb_x, vb_y, vb_w, vb_h) = viewbox;
    let scale_x = vp_w / vb_w;
    let scale_y = vp_h / vb_h;
    let (sx, sy) = match par.fit {
        Fit::None => (scale_x, scale_y),
        Fit::Meet => {
            let s = scale_x.min(scale_y);
            (s, s)
        }
        Fit::Slice => {
            let s = scale_x.max(scale_y);
            (s, s)
        }
    };
    let dx = align_offset(par.align_x, vp_w, vb_w * sx);
    let dy = align_offset(par.align_y, vp_h, vb_h * sy);
    // translate(dx, dy) ∘ scale(sx, sy) ∘ translate(-vb_x, -vb_y)
    AffineTransform::from_acebdf(sx, 0.0, dx - vb_x * sx, 0.0, sy, dy - vb_y * sy)
}

/// One axis of the `preserveAspectRatio` alignment offset: where the scaled
/// viewBox extent sits inside the viewport extent.
fn align_offset(align: Align, viewport_extent: f32, scaled_viewbox_extent: f32) -> f32 {
    match align {
        Align::Min => 0.0,
        Align::Mid => (viewport_extent - scaled_viewbox_extent) / 2.0,
        Align::Max => viewport_extent - scaled_viewbox_extent,
    }
}

/// A root `width`/`height` read: an authored `auto` (the CSS-wide keyword
/// SVG2 gives these geometry properties, ASCII case-insensitive) is
/// literally the absent-attribute value — both resolve as `auto` — so it
/// reads as `None` instead of misreporting valid grammar as a bad number.
fn root_dimension_f32(
    svg: HtmlElement<'_>,
    name: &str,
    values: &EffectiveValues,
) -> Result<Option<f32>, CompileError> {
    if values.scalar(svg.node_id(), name).is_none()
        && get_attr(svg, name)
            .is_some_and(|value| trim_svg_whitespace(&value).eq_ignore_ascii_case("auto"))
    {
        return Ok(None);
    }
    effective_attr_f32(svg, name, values)
}

/// Refuse a root `width`/`height` authored as a percentage. `N%` is valid
/// SVG length grammar this slice does not yet resolve; refusing by name is
/// honest where the numeric parse would misreport it as
/// [`CompileError::BadNumber`] junk.
fn reject_percentage_dimension(svg: HtmlElement<'_>, attr: &str) -> Result<(), CompileError> {
    if let Some(value) = get_attr(svg, attr)
        && trim_svg_whitespace(&value).ends_with('%')
    {
        return Err(CompileError::UnsupportedSizing(format!(
            "percentage {attr}={value:?} on the root <svg> is not yet consumed"
        )));
    }
    Ok(())
}

fn reject_negative_dimension(attr: &str, value: f32) -> Result<(), CompileError> {
    if value < 0.0 {
        return Err(CompileError::InvalidDimension {
            attr: attr.to_string(),
            value: value.to_string(),
        });
    }
    Ok(())
}

/// Read an element attribute by exact local name **in no namespace** from
/// its owning document session.
///
/// SVG attribute names are case-sensitive; each grammar entry already
/// applies its own canonicalization (the HTML tokenizer lowercases and
/// foreign-content-adjusts known SVG attributes to their canonical case;
/// XML preserves authored case), so an authored `viewbox` in XML is
/// honestly not `viewBox`.
///
/// The namespace check is load-bearing under the namespace-aware XML
/// entry: every SVG rendering attribute this compiler reads is defined in
/// no namespace, so a prefixed `foo:r` is a foreign attribute Chromium
/// ignores. Matching it on local name alone would consume it as geometry
/// and paint a shape the browser does not.
pub(crate) fn get_attr(element: HtmlElement<'_>, name: &str) -> Option<String> {
    if let DemoNodeData::Element(e) = &element.dom_node().data {
        for a in &e.attrs {
            if a.name.ns.as_ref().is_empty() && a.name.local.as_ref() == name {
                return Some(a.value.to_string());
            }
        }
    }
    None
}

/// The effective scalar value of an attribute: the frame request's animated
/// override when one targets this node, the authored attribute otherwise.
fn effective_attr_f32(
    element: HtmlElement<'_>,
    name: &str,
    values: &EffectiveValues,
) -> Result<Option<f32>, CompileError> {
    if let Some(value) = values.scalar(element.node_id(), name) {
        return Ok(Some(value));
    }
    attr_f32(element, name)
}

/// [`effective_attr_f32`] for shape geometry, where the SVG length grammar
/// admits a percentage: `<number>%`, no space, resolved against the
/// attribute's axis basis. A sampled override is already resolved user
/// units and never a percentage. On `cx`/`cy`/`r`, every `x`/`y` consumer,
/// every line endpoint, and rect `width`/`height`, authored values whose direct `f32` route
/// disagrees with the measured Chromium-shaped `f64` parse route refuse by
/// name; choosing either adjacent result would silently misrender another
/// valid decimal. Anything else malformed stays the
/// [`CompileError::BadNumber`] refusal the plain read gives it.
fn geometry_attr_f32(
    element: HtmlElement<'_>,
    name: &str,
    values: &EffectiveValues,
    bases: PercentBases,
) -> Result<Option<f32>, CompileError> {
    if let Some(value) = values.scalar(element.node_id(), name) {
        return frame_safe_geometry_value(name, value).map(Some);
    }
    let Some(v) = get_attr(element, name) else {
        return Ok(None);
    };
    let trimmed = trim_svg_whitespace(&v);
    let (number, percentage_basis) = match trimmed.strip_suffix('%') {
        Some(number) => (number, Some(bases.axis(name))),
        None => (trimmed, None),
    };
    if !dots_carry_digits(number) {
        return Err(CompileError::BadNumber {
            attr: name.to_string(),
            value: v,
        });
    }
    let parsed = number.parse::<f32>().ok().filter(|value| value.is_finite());
    let Some(parsed) = parsed else {
        return Err(CompileError::BadNumber {
            attr: name.to_string(),
            value: v,
        });
    };
    let resolved =
        percentage_basis.map_or(parsed, |basis| resolve_geometry_percentage(parsed, basis));
    let resolved = frame_safe_geometry_value(name, resolved)?;
    if matches!(
        name,
        "cx" | "cy" | "r" | "x" | "y" | "width" | "height" | "x1" | "y1" | "x2" | "y2"
    ) && (!matches!(name, "r" | "width" | "height") || resolved > 0.0)
        && geometry_number_source_loses_provenance(number, percentage_basis.is_some())
    {
        return Err(CompileError::UnsupportedGeometry(format!(
            "{name} numeric precision alias loses Chromium used-value provenance"
        )));
    }
    Ok(Some(resolved))
}

/// Admit only geometry values this producer can carry through the frame and
/// backend without changing their meaning. The authored spelling remains
/// attributable at the element, so both admissions can name and skip/refuse a
/// non-finite resolution or an unimplemented Web used-range clamp before a
/// silent backend drop. Negative `r`, `width`, and `height` values are exempt
/// from the magnitude patrol: SVG makes each invalid element geometry, so the
/// callers admit the correct no-node result without constructing bounds.
fn frame_safe_geometry_value(name: &str, value: f32) -> Result<f32, CompileError> {
    if !value.is_finite() {
        return Err(CompileError::UnsupportedGeometry(format!(
            "{name} resolves outside the finite frame range"
        )));
    }
    let outside_used_range = match name {
        "cx" | "cy" | "x" | "y" | "x1" | "y1" | "x2" | "y2" => {
            !(WEB_USED_LENGTH_MIN..=WEB_USED_LENGTH_MAX).contains(&value)
        }
        "r" | "width" | "height" => value > WEB_USED_LENGTH_MAX,
        _ => false,
    };
    if outside_used_range {
        return Err(CompileError::UnsupportedGeometry(format!(
            "{name} exceeds the admitted Web used-value range"
        )));
    }
    Ok(value)
}

/// Blink applies a geometry percentage's viewport basis before dividing by
/// 100. The order is observable in `f32`: measured on a ten-unit basis,
/// `.5%` reaches `0.05000000074505806`, while division first reaches the
/// adjacent `0.04999999701976776` value.
pub(crate) fn resolve_geometry_percentage(authored: f32, basis: f32) -> f32 {
    authored * basis / 100.0
}

/// One-way patrol for geometry decimals whose source provenance is lost by the
/// raw `f32` parse.
///
/// Chromium parses these presentation values through Blink's CSS number
/// path. Three amplified probes establish the boundary: the stroke-rung
/// `57384.267578125007%` alias diverges for `cx`, `cy`, `r`, `x`, `y`,
/// `width`, and `height`; a decimal just above an exact f32 midpoint
/// double-rounds to the other neighbour for those consumers and the line
/// endpoints; and `.5%` confirms the ordinary multiply-before-divide order.
/// Two independent shadows classify the source without becoming a second
/// parser. The `f64` route catches double-rounding and percentage-normalization
/// aliases. The ordered SVG-number route catches the pinned Blink decimal
/// conversion class represented by `57384.267578125007`, which Chromium
/// rounds down while Rust's direct `f32` parser rounds up. The latter shadow
/// intentionally over-refuses if the two upstream number routes themselves
/// disagree: only unanimous source provenance is admitted, and no shadow
/// value is ever substituted into the frame.
pub(crate) fn geometry_number_source_loses_provenance(source: &str, percentage: bool) -> bool {
    let Some(authored_f64) = source.parse::<f64>().ok().filter(|value| value.is_finite()) else {
        return false;
    };
    let Some(authored_f32) = source.parse::<f32>().ok().filter(|value| value.is_finite()) else {
        return false;
    };
    let ordered_svg = crate::svg_number_list::parse(source)
        .filter(|values| values.len() == 1)
        .map(|values| values[0]);
    // Nine significant decimal digits identify any binary32 value. Only ask
    // the independent ordered parser to arbitrate longer mantissas; shorter
    // spellings must not inherit that parser's different rounding policy.
    let mantissa_digits = source
        .split(['e', 'E'])
        .next()
        .unwrap_or(source)
        .bytes()
        .filter(u8::is_ascii_digit)
        .count();
    if mantissa_digits > 9
        && ordered_svg.is_some_and(|value| value.to_bits() != authored_f32.to_bits())
    {
        return true;
    }
    if percentage {
        // The percentage parser first normalizes the source number. Compare
        // that raw-decimal route with the route after the source number has
        // already collapsed to f32; the viewport basis is deliberately not
        // part of this classifier. Including it would over-refuse ordinary
        // values on an irrational diagonal even when their source provenance
        // is intact (`25%` on the 64×32 percentage cell is the patrol case).
        let raw_normalized = (authored_f64 / 100.0) as f32;
        let f32_normalized = (f64::from(authored_f32) / 100.0) as f32;
        raw_normalized.to_bits() != f32_normalized.to_bits()
    } else {
        authored_f32.to_bits() != (authored_f64 as f32).to_bits()
    }
}

/// Whether a direct unitless source number's correctly rounded `f32` differs
/// from Chromium's measured CSS-number route. The shadow `f64` conversion is
/// a classifier only: callers refuse the source and never substitute it as a
/// second parser.
pub(crate) fn direct_number_source_loses_chromium_provenance(source: &str) -> bool {
    geometry_number_source_loses_provenance(source, false)
}

#[cfg(test)]
mod geometry_number_resolution_tests {
    use super::*;

    #[test]
    fn geometry_percentage_uses_blink_operation_order() {
        let resolved = resolve_geometry_percentage(0.5, 10.0);
        assert_eq!(resolved, 0.05000000074505806_f32);
        assert_ne!(resolved, 0.04999999701976776_f32);
        assert!(
            !geometry_number_source_loses_provenance("0.5", true),
            "the ordinary measured route retains enough provenance"
        );
    }

    #[test]
    fn geometry_numeric_aliases_refuse_instead_of_choosing_a_neighbour() {
        let percentage = "57384.267578125007";
        assert!(geometry_number_source_loses_provenance(percentage, true));

        for direct in [
            "1.000000059604644775390625000000000000000000000001",
            "57384.267578125007",
        ] {
            assert!(geometry_number_source_loses_provenance(direct, false));
        }

        // The ordered SVG-number shadow takes the adjacent value here while
        // Chromium's CSS-number route agrees with Rust's raw parser. The
        // classifier is deliberately one-way: uncertainty over-refuses and
        // never supplies either shadow value to geometry.
        assert!(geometry_number_source_loses_provenance(
            "0.04999999701976776",
            false
        ));

        for safe in ["0", "-4", "+8", ".8e1", "32", "52.5"] {
            assert!(
                !geometry_number_source_loses_provenance(safe, false),
                "ordinary source {safe:?}"
            );
        }
    }

    #[test]
    fn circle_bounds_refuse_every_non_finite_derived_branch() {
        for (branch, result) in [
            ("diameter", circle_geometry_rect(0.0, 0.0, 2.176e38)),
            ("right corner", circle_geometry_rect(3.4e38, 0.0, 1.0e38)),
            ("bottom corner", circle_geometry_rect(0.0, 3.4e38, 1.0e38)),
        ] {
            assert!(
                matches!(result, Err(CompileError::UnsupportedGeometry(reason))
                    if reason.contains("circle bounds") && reason.contains("finite frame range")),
                "{branch} must refuse before Rectangle construction"
            );
        }
    }
}

/// Whether every `.` in the token is followed by an ASCII digit. Rust's
/// float grammar is a superset of the SVG/CSS number grammar: a trailing
/// dot (`32.`, `3.e2`) parses as f32 but is an invalid number token to
/// Chromium, whose invalid attribute resolves to the property's initial
/// value — a different geometry than a parsed `32`. The other
/// Rust-accepted finite forms (`+3`, `.5`, `1e2`, `1E+2`) are valid SVG
/// numbers.
pub(crate) fn dots_carry_digits(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| *byte != b'.' || bytes.get(index + 1).is_some_and(u8::is_ascii_digit))
}

/// Strip the whitespace an SVG attribute value may carry around its
/// content — exactly the five ASCII characters the SVG/CSS grammars call
/// whitespace, never Rust's Unicode `str::trim` set. A value padded with
/// NBSP or U+3000 is invalid to Chromium (which falls back to the
/// property's initial value); trimming it here would parse a number the
/// browser never sees and silently paint different geometry, so anything
/// outside this set stays in the token and refuses as a bad number.
pub(crate) fn trim_svg_whitespace(value: &str) -> &str {
    value.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0C'))
}

fn attr_f32(element: HtmlElement<'_>, name: &str) -> Result<Option<f32>, CompileError> {
    match get_attr(element, name) {
        None => Ok(None),
        Some(v) => {
            let trimmed = trim_svg_whitespace(&v);
            if !dots_carry_digits(trimmed) {
                return Err(CompileError::BadNumber {
                    attr: name.to_string(),
                    value: v.clone(),
                });
            }
            let parsed = trimmed
                .parse::<f32>()
                .map_err(|_| CompileError::BadNumber {
                    attr: name.to_string(),
                    value: v.clone(),
                })?;
            if !parsed.is_finite() {
                return Err(CompileError::BadNumber {
                    attr: name.to_string(),
                    value: v,
                });
            }
            Ok(Some(parsed))
        }
    }
}
