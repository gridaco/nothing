# NCF cutover

The adopted Level 1 review draft is pinned at `2026-12-01T21:31:23+09:00`,
revision `6e58bd88b559c92f3f1c1e6d8ff4bd4d7c2add47`. The in-tree `ncf/`
tree is `106597d35f07a98da6074a338548fbce6242e6b0`. The timestamp identifies
the baseline. The revision identifies the actual sources and fixtures.
N4 authoring now uses the current scene grammar on each dated build.
[NCF Level 1](../../../ncf/spec/README.md) · [Internal migration](../../format/migrations/ncf.md)

| Behavior | Pinned evidence |
| --- | --- |
| Source edits and no-op save | The rectangle and source-edit table require byte identity for no-op and a value-only patch for rectangle width. [Rectangle](../../../ncf/conformance/rectangle.nothing) · [Editing observations](../../../ncf/conformance/README.md#ownership-and-source-edits) |
| Nested clocks and attachments | The moving card records sampled cuts and mask membership. The sequence attachment case reports the transformed poses and the limit cases report diagnostics. [Moving card](../../../ncf/conformance/composition-card.md) · [Sequence attachment expectations](../../../ncf/conformance/attached-drawables/17-sequence.expect) · [Attachment limits](../../../ncf/conformance/attached-drawables/21-limits.expect) |
| Current compositing | The draft isolates drawable results, uses source-over to place each result, and defines paint-stack multiply and screen in encoded sRGB. Source blur samples its owner's assembled picture. [Spatial order](../../../ncf/spec/spatial.md) · [Paint stacks](../../../ncf/spec/graphics.md#paint) · [Filter probes](../../../ncf/conformance/check_preview.py) |
| Current paths | The path example checks equivalent SVG commands in masks and a single-contour trim. Compound paths now use the total drawn length in authored order. [Example](../../../ncf/examples/path-syntax.nothing) · [Trim contract](../../../ncf/spec/contour-trim.md#directed-contour-and-distance) |
| Font binding | N4 supplies the document's exact family-and-weight map. The wrapped-caption check moves the project with its bound arithmetic face. [Typeface contract](../../../ncf/spec/text.md#typeface-and-paragraph) · [Fixture face](../../../ncf/conformance/attached-drawables/arithmetic.ttf) |

The 2026-12-02 backdrop promotion extends that baseline. Its fixtures cover independent panel and shadow edits, reference and placement scopes, and the camera-scaled kernel at a translucent viewport edge. [Pixel expectations](../../../ncf/conformance/README.md#layer-effects) · [Native cutover tests](../../engine/tests/ncf_cutover.rs)

The 2026-12-02 layer blending contract adds drawable multiply and screen, group and shape pass-through, and a stable source scope while blur animates through zero. [Layer blending fixtures](../../../ncf/conformance/README.md#drawable-blending)

On 2026-12-02 Level 1 adopted host-resolved font requests and cluster fallback. N4 resolves installed fonts for standalone authoring and uses an ordered, closed collection for projects with pinned fonts. The native CLI checks mixed-script and combining-mark fallback, missing-family save/reopen, and pixel identity after moving a pinned project. [Fonts](../../../ncf/spec/fonts.md)

Level 1 paths use SVG winding rules across fills, geometry masks and boolean operands. [Pixel fixture](../../../ncf/conformance/compound-path.nothing)

One trim spans the drawn lengths of all authored subpaths and preserves pen lifts and closing joins. [Trim fixture](../../../ncf/conformance/compound-trim.nothing) · [Format review](https://github.com/gridaco/nothing/issues/149)

N4 reads an SVG under two profiles. As brush artwork it accepts a `fill` on the root or on a group, a `viewBox` equal to the box and a decimal `width`. As an image paint it refuses each of them, and it draws the picture from a raster at the file's own size, so an enlarged picture is soft where the same file brushed is sharp. The [arrow example](../../../ncf/examples/brush-strokes/arrow.nothing) keeps to what both accept.

On 2026-12-06 brushed strokes were proposed for Level 1 and implemented here. The format owner's approval is pending, and the names are provisional. A stroke's `brush` child stretches artwork from an SVG file along each piece of contour its trim keeps, and the stroke's paint colors it. N4 also runs the scatter trial. The native tests run every shared case on the GPU and CPU painters, and a masked reveal that the standalone preview does not draw. N4 reads artwork as filled SVG paths, measures a curved piece as chords within 1/512 of a local unit, fits outlines to 0.01 local units and places at most 65,536 scattered copies on one piece. It builds each mark from parts that overlap. A Skia fill lost coverage along an edge that two parts only shared, and more where many parts met at one point. N4 asks Skia for the union of an artwork's fills inside the artwork box, and resolves the outlines itself when Skia returns none. Skia returned none for a traced outline that met the box, or lay inside another, and ran for more than a thousand segments without a crossing. The native tests check the resolver against the fill rules on crossing, nested, repeated and randomly drawn outlines, against Skia's answer on artwork Skia can read, and on a band of 1,200 segments an edge that Skia does not read. [Brush strokes](../../../ncf/spec/brush-strokes.md) · [Shared cases](../../../ncf/conformance/README.md#brushed-strokes) · [Decision record](../../../ncf/rfcs/artistic-strokes/README.md)

## Work after the authoring cutover

- [x] Document rotation, geometry registration and a fixed group hinge in the
  [NCF guide](../../../ncf/llms.txt) and
  [N4 authoring skill](../../skills/n4-film/SKILL.md#place-and-turn-artwork).
  The [ratified defaults](../../../ncf/rfcs/centered-rectangles.md) apply to source edits.
  Bounds-relative pivots remain under [format review](https://github.com/gridaco/nothing/issues/161).
- Qualify remaining paint and geometry cases, including diamond gradients,
  structured path and point interpolation, elliptic arc vertices and SVG
  image sizing. Qualify bidirectional text, non-Latin shaping and variable
  font instances. [Graphics](../../../ncf/spec/graphics.md) · [Text](../../../ncf/spec/text.md)
- Expand canvas editing to direct transforms, multi-hit and marquee selection,
  key and copy editing, and editing artwork through referenced-scene
  occurrences. Expose a standalone master's nested cuts in the editor
  timeline with their authored units. [Editor session](../../spec/editor-session.md)
- Qualify movie soundtrack offsets, animated gain, off-grid audio resampling
  and exact audition seeks at fractional sample boundaries. Extend independent
  export sampling to indexed compositions. [Canonical audio timing](../../../ncf/spec/sequences.md#audio-sampling-and-mixing)
- Compare representative internal examples after their manual migration,
  including edit, undo and reopen. [Migration guide](../../format/migrations/ncf.md)
- Keep the exact last-line attachments and per-line underline cases visible.
  Preserve the parity cases for saturation, RGB grade, selective blur,
  mosaic, custom WGSL, ordered destination-out, percentage pivots, general
  layout, text animators and 3D. Kinetic Headline (`b95c2ded:n4/examples/kinetic-headline`) · [NCF RFCs](../../../ncf/rfcs/README.md) · [Native-size images](../../../ncf/rfcs/native-size-images.md)
