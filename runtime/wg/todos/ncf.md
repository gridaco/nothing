# NCF cutover

The adopted Level 1 review draft is pinned at `2026-12-01T21:31:23+09:00`,
revision `6e58bd88b559c92f3f1c1e6d8ff4bd4d7c2add47`. The in-tree `ncf/`
tree is `106597d35f07a98da6074a338548fbce6242e6b0`. The timestamp identifies
the baseline. The revision identifies the actual sources and fixtures.
The native editor uses the current scene grammar.
[NCF Level 1](../../../ncf/spec/README.md) · [Internal migration](../../format/migrations/ncf.md)

| Behavior | Pinned evidence |
| --- | --- |
| Source edits and no-op save | The rectangle and source-edit table require byte identity for no-op and a value-only patch for rectangle width. [Rectangle](../../../ncf/conformance/rectangle.nothing) · [Editing observations](../../../ncf/conformance/README.md#ownership-and-source-edits) |
| Nested clocks and attachments | The moving card records sampled cuts and mask membership. The sequence attachment case reports the transformed poses and the limit cases report diagnostics. [Moving card](../../../ncf/conformance/composition-card.md) · [Sequence attachment expectations](../../../ncf/conformance/attached-drawables/17-sequence.expect) · [Attachment limits](../../../ncf/conformance/attached-drawables/21-limits.expect) |
| Current compositing | The draft isolates drawable results, uses source-over to place each result, and defines paint-stack multiply and screen in encoded sRGB. Source blur samples its owner's assembled picture. [Spatial order](../../../ncf/spec/spatial.md) · [Paint stacks](../../../ncf/spec/graphics.md#paint) · [Filter probes](../../../ncf/conformance/check_preview.py) |
| Current paths | The path example checks equivalent SVG commands in masks and a single-contour trim. Compound paths now use the total drawn length in authored order. [Example](../../../ncf/examples/path-syntax.nothing) · [Trim contract](../../../ncf/spec/contour-trim.md#directed-contour-and-distance) |
| Font binding | Nothing supplies the document's exact family-and-weight map. The wrapped-caption check moves the project with its bound arithmetic face. [Typeface contract](../../../ncf/spec/text.md#typeface-and-paragraph) · [Fixture face](../../../ncf/conformance/attached-drawables/arithmetic.ttf) |

The 2026-12-02 backdrop promotion extends that baseline. Its fixtures cover independent panel and shadow edits, reference and placement scopes, and the camera-scaled kernel at a translucent viewport edge. [Pixel expectations](../../../ncf/conformance/README.md#layer-effects) · [Native cutover tests](../../engine/tests/ncf_cutover.rs)

The 2026-12-02 layer blending contract adds drawable multiply and screen, group and shape pass-through, and a stable source scope while blur animates through zero. [Layer blending fixtures](../../../ncf/conformance/README.md#drawable-blending)

On 2026-12-02 Level 1 adopted host-resolved font requests and cluster fallback. Nothing resolves installed fonts for standalone authoring and uses an ordered, closed collection for projects with pinned fonts. The native CLI checks mixed-script and combining-mark fallback, missing-family save/reopen, and pixel identity after moving a pinned project. [Fonts](../../../ncf/spec/fonts.md)

Level 1 paths use SVG winding rules across fills, geometry masks and boolean operands. [Pixel fixture](../../../ncf/conformance/compound-path.nothing)

One trim spans the drawn lengths of all authored subpaths and preserves pen lifts and closing joins. [Trim fixture](../../../ncf/conformance/compound-trim.nothing) · [Format review](https://github.com/gridaco/nothing/issues/149)

The original Nothing image painter refused a root or group `fill`, a `viewBox` equal to the box and a decimal `width`. It enlarged a raster at file size, which made the picture softer than the brushed version. The [arrow example](../../../ncf/examples/brush-strokes/arrow.nothing) kept to both profiles. The [shared still-image reader](../../../ncf/spec/still-images.md) now sizes SVG paints to the local cover and SVG meshes to a fixed texture grid. Brush artwork retains its own profile. [Viewport cases](../../../ncf/conformance/still-images/README.md)

The notes on brushes below tell how it was on their day. Then the engine had two painters, and Skia joined and filled outlines. Since 2026-12-23 [one painter](../../engine/paint/wgpu/src/mark.rs) paints every mark, and since 2026-12-26 the engine [joins the outlines of artwork](../../engine/paint/picture/src/outline.rs) itself.

On 2026-12-06 brushed strokes were proposed for Level 1 and implemented here. On 2026-12-12 the format owner approved the stretch rules for Level 1, for opaque ink artwork. A stroke's `brush` child stretches artwork from an SVG file along each piece of contour its trim keeps, and the stroke's paint colors it. The native tests exercise every shared case and a masked reveal on the CPU painter. On a runner with a Metal device the macOS CI job also reads the GPU painter's texture and checks a crossing, an alpha ramp, a fine streak and three regions of [Koi Pond](../../examples/koi-pond/). Without a Metal device the job reports the skipped checks in its summary. Nothing reads artwork as filled SVG paths. One fit unit is the smaller of a local unit and the length corresponding to one device pixel along the most magnified axis. It measures a curved piece as chords within 1/512 of a fit unit and fits outlines to 0.01 fit units. One brushed stroke may build at most 16,777,216 points and visit at most 4,294,967,296 pairs of an edge and a run it touches. Nothing reports a stroke beyond either limit at its brush. It builds each mark from parts that overlap. A Skia fill lost coverage along an edge that two parts only shared, and more where many parts met at one point. Nothing asks Skia for the union of an artwork's fills inside the artwork box, and resolves the outlines itself when Skia returns none. Skia returned none for a traced outline that met the box, or lay inside another, and ran for more than a thousand segments without a crossing. The native tests check the resolver against the fill rules on crossing, nested, repeated and randomly drawn outlines, against Skia's answer on artwork Skia can read, and on a band of 1,200 segments an edge that Skia does not read. [Brush strokes](../../../ncf/spec/brush-strokes.md) · [Shared cases](../../../ncf/conformance/README.md#brushed-strokes) · [Decision record](../../../ncf/rfcs/artistic-strokes/README.md)

On 2026-12-12 tonal artwork was proposed, implemented here and approved for Level 2: a PNG image read by its alpha. Nothing decodes it with the image paint's decoder and keeps the alpha as a gray image. It lays that image along each piece as a mesh of textured triangles that follows the stretch map, with a fan of columns about each corner, one row for each 6 fit units of stroke width, from 2 to 48 rows, and a margin of 1.5 device pixels past the box. Along a smooth run a column falls at each end of a section, and a section ends before its chord strays 0.01 fit units from the curve at the edge of the mark, so a gentle bend is laid as closely as the outline of opaque ink. Nothing draws the mesh with a lighten blend to keep the largest tone where parts overlap. It draws the margin behind real samples, including zero tone, so an extended row cannot leak into a crossing. Nothing turns the result into alpha and clips it by the anti-aliased outline of the full box. The paint stack is laid once through the result. Both readers run the [tonal cases](../../../ncf/conformance/brush-strokes/tonal/).

On 2026-12-13 the GPU painter was found to replace tone where parts of one tonal mark cross. A GPU draw reads what lies under it once, so a later triangle of the mesh replaced an earlier one instead of keeping the larger value, and the clear edge rows of the [wash example](../../../ncf/examples/brush-strokes/wash.nothing)'s second pass cut gaps about 8 pixels wide across its first. The GPU painter also sampled the tone at the nearest pixel. It now draws a tonal mark's coverage on the CPU, at the canvas's own pixels, and lays the result down as an image. On the wash example the two painters then differ only along the edge of the disc and by one level in the swatch, and a native test draws a crossing on both.

On 2026-12-12 a width profile was proposed, implemented here and approved for Level 2. Each piece carries its own fit: the distance that each artwork x lands on and the width at each distance. The opaque fit places every point at the width of its own distance, adds a vertex at each place where the profile changes slope, and reads the fold line at the local width. The tonal mesh adds a column at each such place and lays the margin past the box at the local width. A corner turns its column at the width there. Both readers run the [profile cases](../../../ncf/conformance/brush-strokes/profile/).

On 2026-12-12 protected ends were proposed, implemented here and approved for Level 2. A piece's fit lays the artwork's head and tail at k units of distance for each unit of artwork, where k is the stroke width over the artwork's height, or the piece's length over the two slices where that is less, and stretches the middle over the rest. The opaque fit adds a vertex and the tonal mesh a column at the two places where the parts meet. Both readers run the [slice cases](../../../ncf/conformance/brush-strokes/slice/). Both runners check the location and a short identifying phrase for each diagnostic.

On 2026-12-12 loop closing was proposed, implemented here and approved for Level 2. On a single closed contour, a refitting stretch brush whose trim span passes one lap by more than a billionth of a lap is cut as one open piece. It begins at the fractional part of `start` and takes one segment of the contour for each lap it enters, so the seam is a vertex inside the piece. A span of more than 64 laps is reported. Both readers run the [loop cases](../../../ncf/conformance/brush-strokes/loop/).

On 2026-12-11 a hook tighter than the head of the [curl example](../../../ncf/examples/brush-strokes/curl.nothing) stopped the render with an internal error. A fold that begins and ends within one slab leaves the artwork across a ramp one thousandth of the neighboring slab long. At 550 units along that route the ramp was 3.6 millionths of an artwork unit, against a spacing of 7.6 millionths between the values that hold it, so it had no width. The fold line dropped straight down and listed one place twice. The part of the artwork beside it had an upright edge on a place that the other side's fold line listed, and the routine that gives a part a vertex at each such place failed there. Each edge of a fold line now lies past the one before it, so a ramp keeps a width, and that routine passes upright edges by, since they cross no line. With only the second change the scene drew stray wedges out to twice the half width, which the standalone preview does not draw. Two native tests hold both changes. On that scene the CPU painter still leaves a trace of at most 13 levels in 8 pixels where a wedge was, and the GPU painter leaves none. Tangents read from chords this short, this far along a route, differ by that much. One difference seen while that example was built is unconfirmed and not reduced: at the pole of a spiral, one pixel drew 7 to 15 levels lighter under streaked artwork than under full-box artwork, at four of five sub-pixel placements. The streaked artwork's own end may account for it. The brush examples also show the two painters apart at the edges of the ink: the GPU painter breaks streaks thinner than a pixel into dots, where the CPU painter fades them. The one painter that is left since 2026-12-23 fades them. A streak from (20, 20) to (220, 76) that is a quarter of a pixel wide has 51.9 square pixels. This painter covers 52.9, and some of it shows at every pixel along the way, as a stroke and as brush artwork.

On 2026-12-13 the [brush hardening checks](https://github.com/gridaco/nothing/issues/189) compared a cubic at native size with the same cubic magnified 8, 32, 128 and 512 times. The CPU pixels now agree at every scale for both SVG and PNG artwork. Closed circles kept their coverage at eight seam positions spaced one eighth of a pixel apart. When protected ends meet at a [turn](../../../ncf/conformance/brush-strokes/slice/07-corner.nothing), all columns of the collapsed middle sweep the corner. A single pass sends each artwork edge to the runs it touches. On an M2 Pro, median CPU composition time for an eight-stripe mark over 400 runs fell from 91 to 37 ms across 16 warm frames. All 17 frames matched the previous pixels.

On 2026-12-14 the format owner approved two more Level 2 brush types. [Progressive reveal](../../../ncf/spec/brush-strokes.md#progressive-reveal) selects ink in the original fit before passes cross. [Scatter](../../../ncf/spec/brush-strokes.md#scattered-copies) selects whole copies by center. The two readers share the placement rules, including tolerance across a closed seam, and the seeded size and turn of each traveling copy. The [required brush type](../../../ncf/spec/README.md#brush-compatibility) makes unsupported artwork visible to older validators. Both readers accept arbitrary SVG group depth and check inherited settings through 8,192 groups. The remaining [brush proposals](https://github.com/gridaco/nothing/issues/191) are deferred.

## Work after the authoring cutover

- Settle [trim over changing contour closure #206](https://github.com/gridaco/nothing/issues/206)
  with the format and reader owners. An [open sample at end 1](../sdk-harness/api-review.md#when-the-contour-closes) fails
  on a future 1.25 key used only after the path closes. Decide whether
  the [range](../../../ncf/spec/contour-trim.md#coverage) applies to
  every authored key or the effective sample. Check both directions
  of the switch, an attached marker, backward seeks and both readers
  before changing what the writer admits.
- [x] Verify the [nine-stop Metal repair](../../../sdk/parity/semantics.md#start-with-the-crash).
  Keep a separate process for it. Check the original plateau
  and a visible ninth stop. The [native tests](../../docs/tests.md) also
  cover diamond keys, clipped backdrop coverage and ordinary gain tracks.
- Settle [multi-contour stroke alignment #207](https://github.com/gridaco/nothing/issues/207)
  with the format owner. Compare the [current rule](../../../ncf/spec/graphics.md#paint)
  and the [native tests](../../docs/tests.md)
  on holes, same-winding contours, trims and mixed open and closed paths
  before adding a rule or cross-reader conformance fixture.
- [x] Document rotation, geometry registration and a fixed group hinge in the
  [NCF guide](../../../ncf/llms.txt) and
  [film authoring skill](../../skills/nothing-film/SKILL.md#place-and-turn-artwork).
  The [ratified defaults](../../../ncf/rfcs/centered-rectangles.md) apply to source edits.
  Bounds-relative pivots remain under [format review](https://github.com/gridaco/nothing/issues/161).
- Qualify remaining paint and geometry cases, including
  structured path and point interpolation, elliptic arc vertices and SVG
  image sizing. Qualify bidirectional text, non-Latin shaping and variable
  font instances. [Graphics](../../../ncf/spec/graphics.md) · [Text](../../../ncf/spec/text.md)
- Expand canvas editing to direct transforms, multi-hit and marquee selection,
  key and copy editing, and editing artwork through referenced-scene
  occurrences. Expose a standalone master's nested cuts in the editor
  timeline with their authored units. [Editor session](../../spec/editor-session.md)
- Qualify movie soundtrack offsets, off-grid audio resampling
  and exact audition seeks at fractional sample boundaries. Extend independent
  export sampling to indexed compositions. [Canonical audio timing](../../../ncf/spec/sequences.md#audio-sampling-and-mixing)
- Defer rig-driven gain. Generate ordinary gain keys from the same cue for
  now. Keep the [explicit refusal](../../engine/src/project/ncf_audio.rs)
  on active audio paths. Revisit when a recipient must change one rig input
  after handoff and retain its audio response. Compare nonzero PCM samples
  on direct and nested placements with different starts. Check each gain
  on its parent clock in playback and export, including a backward seek.
- Compare representative internal examples after their manual migration,
  including edit, undo and reopen. [Migration guide](../../format/migrations/ncf.md)
- Keep the exact last-line attachments and per-line underline cases visible.
  Preserve the parity cases for saturation, RGB grade, selective blur,
  mosaic, custom WGSL, ordered destination-out, percentage pivots, general
  layout, text animators and 3D. Kinetic Headline (`39af076a:examples/kinetic-headline`) · [NCF RFCs](../../../ncf/rfcs/README.md) · [Native-size images](../../../ncf/rfcs/native-size-images.md)
  The engine's layers from before NCF show how it painted them. Their code was
  last in `c2b8bce08`: letters that appear, move or take a color one after the
  other (`c2b8bce08:runtime/engine/src/graphics/text_animation.rs`), the end
  of the last line and an underline for each line
  (`c2b8bce08:runtime/engine/src/graphics/text_layout.rs`), grades, holes and
  masks (`c2b8bce08:runtime/engine/src/graphics.rs`), a blur with a sharp band
  (`c2b8bce08:runtime/engine/src/graphics/source_blur.rs`), shaders that read
  what lies behind a layer (`c2b8bce08:runtime/engine/src/render/gpu/backdrop.rs`)
  or earlier frames of a shot (`c2b8bce08:runtime/engine/src/render/gpu/history.rs`),
  and mattes of 3D objects (`c2b8bce08:runtime/engine/src/render/gpu/spatial.rs`).
  A [shader](../../../ncf/spec/filters.md#shaders) can do a grade today, and
  make the picture of an alpha mask.
