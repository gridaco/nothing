# SVG ↔ .nothing crosswalk

Use this document to look up an SVG construct, its closest authored `.nothing` representation, and what each conversion would have to preserve. The baseline is the **6 October 2026 SVG 2 Candidate Recommendation Snapshot**. The element inventory follows its Appendix F, including elements defined by companion specifications. Attribute and property entries below are grouped by meaning and owner. SVG 1.1-only vocabulary, DOM API methods, and the full grammars of imported CSS modules are outside this inventory. [Dated SVG 2 specification](https://www.w3.org/TR/2026/CR-SVG2-20261006/) · [Element index](https://www.w3.org/TR/2026/CR-SVG2-20261006/eltindex.html) · [Attribute index](https://www.w3.org/TR/2026/CR-SVG2-20261006/attindex.html) · [Property index](https://www.w3.org/TR/2026/CR-SVG2-20261006/propidx.html)

The status describes the **format contract**. **Direct** means the named value has the same meaning within the stated domain. **Structural** means conversion can express a stated slice by changing ownership or syntax. **Proposal** means the design or milestone is open. **Gap** means no native representation is specified. Rows describe semantic conversion. Preserving SVG source bytes, shared identity, CSS rules, or behavior after a later edit can require additional information. Engine support is tracked separately. [Canonical draft](../spec/graphics.md) · [Property animation](../spec/animation.md) · [Sequences](../spec/sequences.md) · [Engine admission](../../n2/crates/n0_cli/README.md)

## Where the draft stands

- The seven basic geometry elements have native owners. Fixed-size roots can carry their viewport into a native scene. Shapes and groups carry translation, pivot, rotation and scale. Responsive sizing, general transform-list conversion, CSS units, paint defaults and cascade resolution still need conversion rules.
- Static gradient values can often be localized. Converting linked resources or styles needs a decision about what future edits should propagate. A frame comparison alone misses this loss.
- Horizontal text and styled ranges have native owners. Groups composite children together. A mask can cover a shape, group, or visual placement. Vertex markers have a structural mapping to attached drawables. The SVG filter graph, patterns, text on a path, interaction and accessibility still lack native contracts. [Text](../spec/text.md) · [Spatial composition](../spec/spatial.md)
- Native frame-addressed animation, audiovisual sequences and editable boolean operands need explicit export policies. The reverse lookup records which authored information an SVG export could lose.

## First milestone: a filled rectangle

Given a known viewport and matching user coordinates, the explicit SVG fragment

```xml
<rect x="0" y="0" width="64" height="48" fill="#3366FF"/>
```

maps to the following `.nothing` fragment:

```xml
<shape>
  <rect width="64" height="48" anchor-u="0" anchor-v="0"/>
  <fill><paint><solid color="#3366FFFF"/></paint></fill>
</shape>
```

Width and height map directly. Explicit top-left registration maps SVG x/y directly to local offset-x/y and preserves the response to dimension edits. Zero offsets can be omitted. Fill ownership changes and the implicit opaque alpha becomes explicit. Export can reconstruct an equivalent SVG rectangle. An SVG rectangle with omitted `fill` instead needs its cascaded value (initially black), and `width="50%"` needs a viewport. Substituting a single measured width loses responsiveness. The fixed-viewport rectangle has a complete pair of source files and an expected native edit. [Rectangle exchange case](../conformance/rectangle.md) [SVG geometry](https://www.w3.org/TR/SVG2/geometry.html) · [SVG painting](https://www.w3.org/TR/SVG2/painting.html) · [Canonical specimen](../examples/canonical-draft.nothing)

## Element lookup

One row per SVG element. The geometry rows assume plain finite local coordinates; the property tables qualify every row. A missing owner generally leaves its specific attributes without a native target.

### Document, resources, and composition

[Structure](https://www.w3.org/TR/SVG2/struct.html) · [Coordinates](https://www.w3.org/TR/SVG2/coords.html) · [Embedded content](https://www.w3.org/TR/SVG2/embedded.html) · [Linking](https://www.w3.org/TR/SVG2/linking.html)

| SVG | Status | `.nothing` counterpart and conversion boundary |
| --- | --- | --- |
| `svg` | Structural | A fixed-size root with matching user coordinates maps to paired `scene.width` and `scene.height`. The native scene also permits an implicit caller-supplied viewport. Responsive sizing, nested viewports and `viewBox` transforms remain open. |
| `g` | Structural | Use `group` for ordered children, local transforms, opacity, and a local mask. Resolve inherited SVG presentation properties into the affected owners. Check backdrop-dependent blending when an isolated SVG group needs explicit normal mode. |
| `defs` | Structural | A referenced gradient can become consumer-owned paint. Unused definitions, identity and a general definition store have no mapping. |
| `symbol` | Gap | Reusable graphic template, instance viewport, and reference points. |
| `use` | Gap | Instance relationship, inherited style and instance tree. Expanding an instance loses shared edit identity. |
| `view` | Gap | Named view of an existing document. |
| `switch` | Gap | Conditional child selection and language or extension tests. |
| `style` | Gap | Stylesheets, selectors, cascade and dynamic restyling. Materializing computed values describes one environment. |
| `title` | Gap | Accessible short name and document semantics. |
| `desc` | Gap | Accessible description. |
| `metadata` | Gap | Structured document metadata. |
| `a` | Gap | Hyperlink, target, navigation and focus behavior. |
| `script` | Gap | Script, DOM manipulation and event-driven state. |
| `foreignObject` | Gap | Embedded foreign namespace, its layout and rendering environment. |
| `image` | Structural | A whole SVG or raster image can use the same image-painted rectangle with a centered slice. Preserve the external asset and its painted alpha. Standalone intrinsic-size placement, other fit modes and links to individual SVG fragments remain open. |

### Geometry and paint

[Shapes](https://www.w3.org/TR/SVG2/shapes.html) · [Paths](https://www.w3.org/TR/SVG2/paths.html) · [Paint servers](https://www.w3.org/TR/SVG2/pservers.html)

| SVG | Status | `.nothing` counterpart and conversion boundary |
| --- | --- | --- |
| `rect` | Structural | `shape/rect`. With explicit top-left registration, x/y map to offset-x/y and width/height map directly. A uniform circular used radius maps to `corner-radius`. Match clamping on resize before claiming the authored values round-trip. Asymmetric circular corners export as a closed SVG path with quarter-arcs. Unequal horizontal and vertical radii within one corner remain open. |
| `circle` | Structural | `shape/circle`. At default center registration, cx/cy map to offset-x/y. Radius maps directly. |
| `ellipse` | Structural | `shape/ellipse`. At default center registration, cx/cy map to offset-x/y. Both radii map directly. |
| `line` | Structural | `shape/line`. Explicit `x1 y1 x2 y2` map directly. Preserve the stroke separately. |
| `polyline` | Structural | `shape/polyline`. Ordered `points` form an open contour. |
| `polygon` | Structural | `shape/polygon`. Ordered `points` close back to the first vertex. |
| `path` | Structural | `shape/path@d`. Valid SVG 2 XML path data maps directly in matching local coordinates, preserving command spelling, including arcs, shorthand, relative commands and implicit repetitions. The shape owns paint separately. Malformed values require a diagnostic. [Path data](../spec/graphics.md#path-data) |
| `linearGradient` | Structural | `paint/gradient type="linear"` with `x1 y1 x2 y2` and local stops. Export requires a paint server and URL reference. |
| `radialGradient` | Structural | `paint/gradient type="radial"` with `cx cy r`. Off-center focal circles and `fr` have no specified equivalent. |
| `stop` | Structural | `gradient/stop`. Explicit unit-interval `offset` maps directly. Static color plus opacity can be combined into RGBA within precision limits. Native stops retain their order when sampled offsets cross. Compare the separate SVG color and opacity tracks against the single native RGBA trajectory. |
| `pattern` | Gap | Repeating tile, tile and content coordinate systems, child graphics and pattern inheritance. An image fill alone cannot describe this. |
| `marker` | Structural | Expand each applicable start, mid or end role into a drawable at its host’s `vertex`. Preserve the resolved marker viewport, reference point, orientation and units. Expanding loses shared identity. [Marker conversion and losses](../spec/attached-drawables.md#svg-interchange) |
| `clipPath` | Structural | A simple closed contour or a compatible text outline in user space maps to a geometry mask on its consumer, including a group. Multiple sources, bounding-box units, and clip rules remain open. Editable boolean operands have different ownership and paint behavior. |
| `mask` | Structural | One local source shape may supply alpha or luminance coverage to a shape, group, or visual placement. When two interleaved SVG consumers reference one compatible mask, local copies can preserve coverage and drawing order. A later edit to one copy affects only its owner, so record the loss of the shared source. Account for SVG regions, content units, compound sources and the working space for luminance. |

### Text and animation

[SVG text](https://www.w3.org/TR/SVG2/text.html) · [SVG animation elements and timing](https://svgwg.org/specs/animations/) · [Native text and layout](../spec/text.md) · [Animation contract](../spec/animation.md)

| SVG | Status | `.nothing` counterpart and conversion boundary |
| --- | --- | --- |
| `text` | Structural | A horizontal text chunk with one anchor and baseline can use `shape/text`. Match processed whitespace, resolved fonts, direction and wrapping to preserve glyphs and advances. General SVG chunk positioning and vertical layout remain open. |
| `tspan` | Structural | A style-only range can become a nested `span` with local font fields and optional fill. Preserve literal copy and shape compatible runs across range boundaries. Absolute/relative position lists, per-character rotations and independently stroked ranges lack equivalents. |
| `textPath` | Proposal | Level 1 lays out horizontal lines. One path baseline for a whole text object is a design proposal. SVG can switch baselines inside mixed content and places subsequent text according to its continuation rules. |
| `animate` | Structural | Owner-local `animate` and typed `key` for deterministic property animation. See timing below for where conversion loses author intent. |
| `set` | Structural | A constant value over a finite clock interval can use two equal-valued keys with hold and remove. A one-key track is invalid in the current draft. Event timing remains open. |
| `animateTransform` | Structural | Translation, scale, and rotation about a known pivot can map to an owner's component tracks if transform order and timing agree throughout the animation. Arbitrary matrices, differently oriented skew axes, additive composition, and interpolation across transform lists require conversion rules. |
| `animateMotion` | Structural | An unpainted path host plus a child with keyed `along` and optional `orient="auto"` can carry the same trajectory. Convert timing, anchor, orientation and transform composition explicitly. |
| `mpath` | Structural | Resolve the referenced trajectory into a path host. Report loss of sharing when the same source has other consumers. |

### Filters

The NCF [source-filter list](../spec/filters.md) directly expresses isotropic Gaussian blur and an offset, colored alpha shadow on the preceding result. NCF’s [backdrop blur](../spec/filters.md#backdrop-blur) also requires the earlier pixels in the owner’s paint scope and the owner’s geometry or mask. Mapping it to a blur of SVG SourceGraphic changes the picture. An SVG graph using other inputs, regions or edge policies needs separate treatment. Remaining graph operations below are gaps. SVG connects filter primitives into an ordered image-processing graph using named inputs/results, filter regions, units and color spaces. A planned host-defined effect would need a documented equivalent for each operation and its inputs before claiming interchange. [Filter Effects](https://www.w3.org/TR/filter-effects-1/) · [Format milestones](../TODO.md)

| SVG | Operation or role |
| --- | --- |
| `filter` | Own the graph, region, input sources and output. |
| `feBlend` | Blend two inputs by mode. |
| `feColorMatrix` | Transform color channels by a matrix or a defined matrix operation. |
| `feComponentTransfer` | Apply channel transfer functions. |
| `feFuncA` | Transfer alpha. |
| `feFuncB` | Transfer blue. |
| `feFuncG` | Transfer green. |
| `feFuncR` | Transfer red. |
| `feComposite` | Combine two inputs using a compositing operator. |
| `feConvolveMatrix` | Convolve with a kernel and edge policy. |
| `feDiffuseLighting` | Compute diffuse illumination from a height field. |
| `feDisplacementMap` | Displace one image using channels of another. |
| `feDistantLight` | Define a directional light for a lighting primitive. |
| `feDropShadow` | Map to `drop-shadow` when input, color, region and offset agree. |
| `feFlood` | Generate a constant-color image. |
| `feGaussianBlur` | Map equal x/y standard deviations to `blur.sigma` when input, region, color space and edge sampling agree. |
| `feImage` | Supply a referenced image or graphic as a filter input. |
| `feMerge` | Composite a list of inputs in order. |
| `feMergeNode` | Select one input to a merge. |
| `feMorphology` | Dilate or erode. |
| `feOffset` | Offset an image within the filter pipeline. |
| `fePointLight` | Define a point light. |
| `feSpecularLighting` | Compute specular illumination. |
| `feSpotLight` | Define a spot light. |
| `feTile` | Repeat an input tile. |
| `feTurbulence` | Generate a procedural noise field. |

## Attribute and property lookup

Look up the **owner and role** as well as the spelling. For example, `fill` on a shape is paint, while `fill` on an animation controls its value after the active interval. Names in the same row share a disposition only for the owner identified there. `aria-*` and `on*` stand for their respective indexed families. SVG also draws on CSS and other modules beyond the indexes. [Regular and presentation attributes](https://www.w3.org/TR/2026/CR-SVG2-20261006/attindex.html) · [SVG properties](https://www.w3.org/TR/2026/CR-SVG2-20261006/propidx.html) · [SVG styling](https://www.w3.org/TR/SVG2/styling.html)

| Owner or role | SVG names | Mapping and open semantics |
| --- | --- | --- |
| Geometry | `x`, `y`, `width`, `height`, `cx`, `cy`, `r`, `rx`, `ry`, `x1`, `y1`, `x2`, `y2`, `points`, `d` | Use the owner-specific mappings above. For a nondefault box registration, export the resolved corner or center. When width and registration both animate, matching the endpoint positions alone can change the intervening motion. Test the trajectory and record which independent tracks survive. [Boxed geometry](../spec/boxed-geometry.md) The same names on viewport, filter, text, pattern or marker owners have different semantics. General length units, percentages, omitted values and CSS geometry resolution need conversion rules. For a valid XML `d` value, use the [path-data contract](../spec/graphics.md#path-data). |
| Distance calibration | `pathLength`, `path-length` | Gap for SVG path-distance calibration. Native stroke trim measures a selected interval as fractions of the total drawn length across the path. Dashes and text placement may also consume SVG's calibrated distances. |
| Viewports and fitting | `viewBox`, `preserveAspectRatio`, `overflow` | Image paint supports `xMidYMid slice`. A resolved fixed viewport can often be drawn with a child transform and a stationary geometry mask on its group. Export or reimport must account for alignment on resize, nested SVG viewport units, and overflow. |
| Transforms | `transform`, `transform-origin` | Native components apply scale, horizontal shear and rotation about the local pivot, then translate in parent coordinates. SVG `skewX` maps directly at the matching point in that order. Other nonsingular affine lists can be decomposed for a static pose. This can change independently editable controls such as a vertical shear. Raw matrix attributes and bounds-relative origins remain open. |
| References and identity | `id`, `href`, `xlink:href` | Local asset and sequence references exist. SVG fragment resolution, linked paint servers, external document targets and reuse have no general mapping. |
| Solid paint | `fill`, `stroke`, `color`, `fill-opacity`, `stroke-opacity` | Resolved solid paint goes on its consumer. For a static solid layer, multiply its color alpha by paint opacity if the result is representable. Distinguish omitted paint, `none`, `currentColor`, URL fallback, context paints and inherited paint. Both operations can coexist, with fill below stroke. Multiple native paints per operation may need layered SVG output. |
| Winding and stroke | `fill-rule`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`, `stroke-miterlimit`, `stroke-dasharray`, `stroke-dashoffset`, `vector-effect`, `paint-order` | Direct scalar width on `stroke` in local units. A stroke-local trim selects one interval by normalized arc length across authored subpaths. SVG dashing repeats a pattern and has an independent phase. Copy the computed SVG winding rule onto each NCF path. Gaps include general dashes, non-scaling strokes and alternate paint order. Basic caps, joins and miter limits map to the native stroke. Exporting sibling strokes requires separate SVG drawing operations in order. They can reference one geometry with `use` to preserve shared contour edits. |
| Opacity and compositing | `opacity`, `display`, `visibility`, `mix-blend-mode`, `isolation` | Opacity in [0,1] applies once to a composited shape, group, or visual placement. Plain NCF groups pass through. Map an isolated SVG group to explicit normal when blending requires it. Drawable multiply and screen use encoded sRGB. Explicit visibility and display policies still need conversion rules. |
| Gradient geometry | `gradientUnits`, `gradientTransform`, `spreadMethod`, `fx`, `fy`, `fr` | `userSpaceOnUse` is illustrated. SVG defaults to `objectBoundingBox`; its normalized radial gradient can become elliptical on a non-square box. Native ramps pad their endpoints. Reflected or repeated spread, gradient transforms and offset focal geometry require additional rules. Resolving against today's bounds can change later resize behavior. |
| Gradient stops | `offset`, `stop-color`, `stop-opacity`, `color-interpolation` | Ordered native `stop`, unit-interval offset and 8-bit RGBA. Encoded sRGB straight-channel interpolation, coincident stops and decreasing effective positions have native rules. Combining separate stop opacity into RGBA can lose independent animation. Other color spaces need conversion. Temporal RGBA keys use hold, linear, or spline easing with straight, encoded sRGB and alpha sampled independently. Check SVG's selected color space and separate channel timing. |
| Pattern and markers | `patternUnits`, `patternContentUnits`, `patternTransform`, `marker`, `marker-start`, `marker-mid`, `marker-end`, `markerWidth`, `markerHeight`, `markerUnits`, `refX`, `refY`, `orient` | Marker roles expand at vertices. Resolve stroke-relative sizing, context paint, reference point, clipping and any start reversal. Pattern repetition remains open. [SVG 2 markers](https://www.w3.org/TR/SVG2/painting.html#Markers) |
| Clipping and masking | `clip`, `clip-path`, `clip-rule`, `clipPathUnits`, `mask`, `mask-type`, `maskUnits`, `maskContentUnits` | Consumer-local geometry, alpha and luminance coverage apply to shapes, groups and visual placements. SVG regions, units, compound sources, and clip rules remain open. |
| Text flow and metrics | `x`, `y`, `dx`, `dy`, `rotate`, `textLength`, `lengthAdjust`, `text-anchor`, `alignment-baseline`, `dominant-baseline`, `baseline-shift` | Scalar baseline `x` and `y` and per-line `text-anchor` map for a compatible horizontal chunk. Native `inline-size` and `line-height` set wrap width and baseline step. SVG character-indexed lists, per-glyph rotation, baseline shifts, and length adjustment have no direct counterpart. |
| Text direction and font | `direction`, `unicode-bidi`, `writing-mode`, `glyph-orientation-horizontal`, `glyph-orientation-vertical`, `font-family`, `font-size`, `font-size-adjust`, `font-style`, `font-weight`, `font-stretch`, `font-variant`, `letter-spacing`, `word-spacing`, `text-decoration`, `xml:space`, `white-space`, `lang`, `xml:lang` | Request one family and weight. The host resolves faces and glyph fallback. [Fonts](../spec/fonts.md) Family, size and weight may be local to a span. The native paragraph supports horizontal `ltr`/`rtl` and preserves literal whitespace. SVG font fallback lists, whitespace processing, bidi overrides, vertical layout, spacing, and decoration need explicit conversion. |
| Text paths | `path`, `href`, `startOffset`, `method`, `spacing`, `side` | A path baseline remains proposed. Offset units, orientation, path fitting, and mixed-content continuation need interchange rules. |
| Styling environment | `class`, `style`, `media`, `type`, `title` | Gap for CSS selection, inheritance, priorities, media and stylesheet metadata. Native `type` on gradient or boolean geometry is a discriminator. |
| Accessibility, navigation and events | `aria-*`, `role`, `tabindex`, `autofocus`, `target`, `download`, `rel`, `hreflang`, `ping`, `referrerpolicy`, `crossorigin`, `xlink:title`, `cursor`, `pointer-events`, `on*` | Gap for accessible names, focus, hit testing, link activation, resource policy and handlers. A static picture can lose observable behavior. |
| Conditional rendering and hints | `systemLanguage`, `requiredExtensions`, `shape-rendering`, `text-rendering`, `image-rendering` | Gap for conditional branches and renderer hints. |

### Animation by field

[SVG Animations](https://svgwg.org/specs/animations/) · [Native key and sampling rules](../spec/animation.md)

| SVG | Native representation or gap |
| --- | --- |
| `attributeName`, `href` | Direct property name only when owner and type agree. Relocate a remote animation onto its resolved target. SVG `fill` as an animation target may require animating native `solid.color` for a solid fill. |
| `begin`, `dur`, `values`, `keyTimes` | Structural for fixed clock timing. For explicit normalized key time `k`, native key time is `begin + k × dur`. E.g. begin 1s, dur 2s, keys at 0, 0.25 and 1 → 1s, 1.5s and 3s. Use exact seconds for SVG clock intent. Default timing and discrete final intervals need separate handling. |
| `from`, `to`, `by` | Explicit endpoints map to keys for compatible types. A value based on an underlying animation or relative addition requires composition semantics. Sampling endpoints once can change the result. |
| `calcMode`, `keySplines` | Linear and compatible cubic segments map to outgoing `ease` and its controls. Discrete selection maps to holds when interval boundaries agree. Paced distance and continuous typed interpolation beyond the draft remain open. |
| `fill`, `repeatCount` | `remove` and `freeze` and positive integral counts have counterparts in the simple bounded profile. SVG also permits fractional counts or indefinite repetition. |
| `end`, `min`, `max`, `restart`, `repeatDur`, `additive`, `accumulate` | Gap for general active-duration constraints, restart, syncbase/event lists, accumulation and additive layering. |
| `keyPoints`, `origin`, `path`, `rotate`, `type` | Convert compatible path progress to `along` keys and tangent rotation to `orient="auto"`. Account for paced timing, anchors, automatic reversal and transform order. |
| `timelinebegin`, `playbackorder` | No native policy mapping. Native scenes declare an authored frame rate and are sampled at explicit times. |

### Filter attributes

All of the following depend on the missing filter graph. Several spellings recur on other owners. For example `offset` on `feFuncR` is a transfer parameter; `offset` on `stop` is a position. [Filter primitives](https://www.w3.org/TR/filter-effects-1/)

| Role | SVG names |
| --- | --- |
| Regions, input wiring and sampling | `filter`, `filterUnits`, `primitiveUnits`, `x`, `y`, `width`, `height`, `in`, `in2`, `result`, `color-interpolation-filters`, `href`, `preserveAspectRatio` |
| Color, blend and compositing | `mode`, `type`, `values`, `operator`, `k1`, `k2`, `k3`, `k4`, `tableValues`, `slope`, `intercept`, `amplitude`, `exponent`, `offset`, `flood-color`, `flood-opacity` |
| Kernels, displacement, blur, morphology | `order`, `kernelMatrix`, `divisor`, `bias`, `targetX`, `targetY`, `edgeMode`, `kernelUnitLength`, `preserveAlpha`, `scale`, `xChannelSelector`, `yChannelSelector`, `dx`, `dy`, `stdDeviation`, `radius` |
| Lighting and noise | `lighting-color`, `surfaceScale`, `diffuseConstant`, `specularConstant`, `specularExponent`, `azimuth`, `elevation`, `z`, `pointsAtX`, `pointsAtY`, `pointsAtZ`, `limitingConeAngle`, `baseFrequency`, `numOctaves`, `seed`, `stitchTiles` |

## Reverse lookup: native constructs with additional semantics

| `.nothing` | SVG export and information to account for |
| --- | --- |
| `scene`, `shape`, `fill/paint`, `stroke/paint`, `solid` | Emit an SVG viewport with known dimensions and coordinate mapping. Combine geometry with its paint properties. A wrapper may be necessary to preserve transform or opacity scope. |
| Consumer-owned gradient | Synthesize a uniquely addressable paint server and reference it from its consumer. Two independently editable identical gradients may need distinct definitions. In the reverse direction, copying one shared SVG definition into two fills loses the original edit relationship. |
| `gradient type="sweep"` or `"diamond"` | No matching indexed SVG gradient primitive. An approximation or raster fallback needs an explicit fidelity decision. |
| `paint/image` | SVG `image` clipped to geometry or a suitably defined `pattern` can express particular placements. Verify crop, fit and coordinates. |
| `group`, transform components, `mask` | Emit ordered SVG groups, an equivalent transform list, and if required a `clipPath` or `mask` around the assembled content. Preserve isolation when blending reads the backdrop. A fixed window uses an outer mask and inner placement transform. [Spatial composition](../spec/spatial.md) |
| Attached `shape`, `group`, `sequence` | An exporter may synthesize SVG markers where all decorations covered by a marker role share representable content and facing. Otherwise export the resolved transforms and report the lost attachment. Text-host bounds, arbitrary per-vertex edits, and canvas-relative locators have no general SVG marker equivalent. [Interchange](../spec/attached-drawables.md#svg-interchange) |
| `stroke/trim` | For a centered stroke on one known open contour, one SVG dash with a sufficient gap can approximate a reveal. Verify endpoints, caps, closure, and empty intervals. A sampled cut path loses the live relationship to the complete geometry and its other strokes. [Contour trim](../spec/contour-trim.md) |
| `stroke/brush` | SVG has no brushed stroke. Export the sampled mark as a filled path under the stroke's paint, or a tonal mark as the stroke's paint under an alpha mask that holds an image of its tones. The contour, the artwork reference and the trim are lost, so later edits to the route or the artwork do not reach the exported path. In the other direction, write an art brush from a drawing tool as the route plus an artwork file of filled paths, and report each brush option that does not carry. [Brush interchange](../spec/brush-strokes.md#svg-interchange) |
| `boolean` and ordered operand shapes | A computed SVG path can encode a static result. It loses the editable operation and operand identities. A clip or mask does not generally reconstruct them. |
| `sequence`, `source-start`, `gain` | SVG has no indexed native equivalent for this timeline of trimmed, nested audiovisual compositions and their sample-time mixing. Embedded HTML media is a separate model. A single sampled frame discards the timeline. |
| `solid.color`, `stop.stop-color` keys | An SVG color animation plus a separate opacity animation can reproduce compatible timing. Preserve the same eased straight RGB and alpha trajectory, including hidden color at zero alpha. Compare intermediate samples before rounding. [Property interpolation](../spec/animation.md#property-types-and-exceptions) |
| `key@frame`, `key@time`, `frame-rate` | A fixed clock-based scalar track can use SVG animation timing when segment semantics match. Clock export can lose whether the author pinned a key to a frame or an exact second. Mixed outgoing easing may require multiple SVG animation intervals. |
| `shape/text`, `span`, leaf copy keys | Export compatible runs to SVG `text` and `tspan` with explicit fonts and whitespace handling. Absolute line positions can preserve a sampled layout and lose its reflow behavior. A native held string track replaces the leaf's actual character data. SVG property animation has no equivalent target for that string. [Editable text](../spec/text.md) |
| Proposed inline objects and layout-derived text selectors | SVG can draw the separate graphics or express selected animation samples. Preserving reflow, an object's baseline or a selector that adapts to copy edits requires additional semantics. |

## What to test next

1. **Filled rectangle.** Use the [fixed-viewport pair](../conformance/rectangle.md) to compare geometry and explicit paint in both directions. Extend the case with SVG’s default fill and absent stroke.
2. **Shared gradient.** Give two differently sized rectangles the same SVG gradient. Resize one after conversion, then change one stop. Check coordinate units and document whether one or both shapes should change.
3. **Group opacity.** Overlap two opaque shapes inside a half-opaque SVG group. Compare the interior overlap and either exposed child on a transparent canvas. Native and SVG group opacity of 0.5 should yield alpha 0.5 in all three regions. [Group coverage](../spec/spatial.md#compositing-and-coverage)
4. **Animated geometry.** Sample a scalar track before its first key, between keys, at a repeat boundary and after its last key. Change the authored frame rate and check clock intent.
5. **Mixed text and path layout.** Keep literal spaces on either side of a styled span. Try a single curved baseline, then SVG text that resumes after a substring follows a path. Compare literal copy, whitespace and the font environment for the styled-span case. Record where curved cases lose editable copy or baseline behavior.
6. **Fixed window.** Put an animated picture behind a stationary group clip. At two known times check the same window edges and different image origins. Resize only the mask and compare the visible source region. [Pan and resize](../spec/spatial.md#footage-behind-a-stationary-window)
7. **Stroke reveal.** Keep a full-width casing behind a narrower, partially revealed stroke. Change one vertex and compare coverage at the animated tip, the full casing, and the entire filled geometry if present. [Measured stroke example](../spec/contour-trim.md#full-casing-growing-stripe)
8. **Transparent color key.** Interpolate transparent red to opaque blue. Compare the halfway RGBA and the result over a known background, with the color space and separate SVG opacity timing recorded. [Color interpolation](../spec/animation.md#property-types-and-exceptions)

Update the affected row whenever a format decision, proposal, or fixture changes its disposition. Cite the owning contract and a case that distinguishes the old and new behavior. When changing the SVG baseline, compare its element, attribute, and property indexes again. Conversion implementation evidence belongs with the fixture or test; keep open design questions in the backlog. [Format backlog](../TODO.md) · [Format cases](../conformance/README.md)
