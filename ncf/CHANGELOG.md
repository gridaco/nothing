# Changelog

Records changes to the format and its public tooling. Version 0.9.0 names the
ratified internal Level 1 rehearsal. Unreleased collects decisions since
the first review draft. The rehearsal and its manual have no format release
tag, XML version attribute, or file migration. [Level 1 specification](spec/README.md)

## [Unreleased]

- 2026-12-14. The format owner approved [scattered copies](spec/brush-strokes.md#scattered-copies) and [progressive reveal](spec/brush-strokes.md#progressive-reveal) for Level 2. The required `brush` attribute `type` takes `stretch`, `stretch-progressive` or `scatter`, with held keys. Existing `stretch` still refits. Older strict readers reject the two new values. Review [reader compatibility and the six newly reserved names](spec/README.md#brush-compatibility) before exchanging scenes.

- 2026-12-14. [Progressive reveal](examples/brush-strokes/progressive/progressive.nothing) keeps the painting and width profile fixed as trim advances. A protected end shapes the moving edge and limits the original alpha. A positive interval on a single closed contour stays inside its authored lap. The local trial used a separate `trim-mode` attribute that older readers could silently ignore. That spelling never became part of the vocabulary. [Decision](rfcs/artistic-strokes/README.md#level-2-decisions-of-2026-12-14)

- 2026-12-14. Both readers check measured endpoints, pen lifts, corner facing and exact spline crossings. The endpoint tolerance applies across a closed seam in both directions. A whole number of spacings around a ring gives the same number of slots at every phase. The [seeded algorithm](spec/brush-strokes.md#seeded-variation) fixes the size and angle draws for each traveling copy. Nested SVG artwork groups have no depth limit in the format. Reader work limits still apply.

- 2026-12-13. The revised [scatter trial](spec/brush-strokes.md#scattered-copies) for [#184](https://github.com/gridaco/nothing/issues/184) kept centers on the original contour as trim moved. Both readers sampled local `spacing` and `phase` independently of width. PNG copies accumulated by default. With `overlap="max"` only the strongest tone counted. [Seeded size and rotation](spec/brush-strokes.md#seeded-variation) traveled with each copy. [Decisions](rfcs/artistic-strokes/README.md#overlapping-copies)

- 2026-12-13. The standalone preview now supports the first four Level 2 brush rules. Both readers check the same 369 expectations across 33 scenes, including the element responsible for each diagnostic. [Brush examples](examples/brush-strokes/README.md#level-2) · [Conformance](conformance/README.md#brushed-strokes)

- 2026-12-13. N4 and the standalone preview now read deeply nested scene groups iteratively. Attributes in a host namespace remain distinct from core attributes with the same local name. [Source and names](spec/README.md#source-and-names)

- 2026-12-13. Withdrew the scatter trial from brushed strokes, so the brush chapter holds only the rules the format owner ratified. `type` takes one value, `stretch`. `spacing` and `orient` on a brush, the limit on scattered copies and the trial's 45 observations are gone, and `spacing` is no longer reserved. A `type` key that is not held keeps a case, now in the diagnostics case. Copies placed along a piece are open item 5 of the chapter. The trial's rules, cases and open questions are recorded in [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184). [Outside this chapter](spec/brush-strokes.md#outside-this-chapter)

- 2026-12-13. Named where a reader reports a brushed stroke beyond its limits: laps at the trim and the work of one stroke at the brush. A reader may now limit that work. Both readers build at most 16,777,216 points for one stroke. [What is reported](spec/brush-strokes.md#what-is-reported)

- 2026-12-12. Added Level 2, the next level, with four brush rules: tonal artwork read from a PNG image's alpha, a width profile along each piece, protected ends and a brushed span that closes a loop. A reader of Level 1 alone reports each Level 2 construct it meets. Adding Level 2 changed Level 1 in two ways. A brushed span of more than one lap, which Level 1 drew as one lap, runs on past its start at Level 2, and a reader of Level 1 alone reports it. `stroke-profile-widths`, `stroke-profile-positions` and `slice` became core names, so a host that used one of them unqualified for its own metadata moves it into its own XML namespace. The format owner approved the four rendered [examples](examples/brush-strokes/README.md#level-2) and the rules as proposed, and kept the three names as written, so they are no longer provisional. N4 reads Level 2. The standalone preview reads Level 1 and reports each of the four by name. [Level 2](spec/README.md#level-2) · [Status](spec/brush-strokes.md)

- 2026-12-12. Proposed closing a loop for brushed strokes beyond Level 1. On a single closed contour, a brushed trim that spans more than one lap runs on past its start as one piece, so the tail of the artwork lies over its head and a ring closes the way a hand closes it. The passes are parts of one mark and are laid once. A span of exactly one lap stays a lap with two ends, and plain strokes are unchanged. No name is added, and the proposal narrows the Level 1 rule under which such a span drew one lap. N4 draws it and allows 64 laps on one piece. The standalone preview reports it. Four N4 cases with 33 observations hold it. [Closing a loop](spec/brush-strokes.md#closing-a-loop) · [The circled spot](examples/brush-strokes/circled.nothing)

- 2026-12-12. Proposed protected ends for brush artwork beyond Level 1. `slice` on a brush gives the lengths of artwork at its start and its end, in the artwork's own units, that keep their proportions at the stroke width while the middle stretches. One value slices both ends. On a piece too short for both, the two shrink by one factor, as CSS border image widths do. Slices that leave no artwork between them are diagnosed, and `slice` has no effect on scattered copies. The name follows CSS's `border-image-slice` and is provisional. N4 draws it, the standalone preview reports it, and six N4 cases with 67 observations hold it. [Protected ends](spec/brush-strokes.md#protected-ends) · [The bars](examples/brush-strokes/bars.nothing)

- 2026-12-12. Proposed a width profile for brushed strokes beyond Level 1. `stroke-profile-widths` lists widths as multiples of `stroke-width`, and `stroke-profile-positions` the fraction of each piece at which each applies. The width is linear between positions, held beyond the first and the last, and stepped where two are equal, as gradient stops are. The profile is fitted to each piece, as the artwork is, and takes held keys. It is diagnosed on a plain stroke and on a scatter brush. The two names come from the SVG working group's proposal of 2014 and are provisional. N4 draws it, the standalone preview reports it, and five N4 cases with 54 observations hold it. [Width along a piece](spec/brush-strokes.md#width-along-a-piece) · [The bamboo](examples/brush-strokes/bamboo.nothing)

- 2026-12-12. Proposed tonal brush artwork beyond Level 1. A brush whose `href` names a PNG image reads its alpha as a tone from 0 to 1 at each point of its pixel grid, and never its colors. The stroke's paint is laid through the tones, and where parts of the mark meet the largest tone counts once. Scattered copies take SVG artwork only. No attribute is added. N4 draws it, the standalone preview reports PNG artwork, and six N4 cases with 57 observations hold it. [Tonal artwork](spec/brush-strokes.md#tonal-artwork) · [The wash](examples/brush-strokes/wash.nothing)

- 2026-12-12. Ratified the stretch brush for Level 1 with opaque ink artwork: a box and the set of its points that mark, read from the SVG profile. The format owner approved the five rendered [examples](examples/brush-strokes/README.md). The names `brush`, `type`, `stretch` and `href` are kept as written and are no longer provisional. Scatter remains a trial. No rule changed. [Status](spec/brush-strokes.md)

- 2026-12-11. Brushed strokes are a proposal for Level 1 and await the format owner's approval of rendered examples. The entry of 2026-12-06 called them ratified before that approval, and now says proposed. The names `brush`, `type`, `stretch` and `href` are provisional. Artwork is now defined as a box and its ink, and the SVG profile is the one file type Level 1 accepts for it. `spacing` and the anchoring of scattered copies are trial rules, where the first pass listed them as decisions. The corner, fold and refit rules are recorded as choices among published answers, and five rendered [examples](examples/brush-strokes/README.md) carry the review. No rule changed. One N4 fault, found on a fold far tighter than the stroke's width, was fixed. [Review](rfcs/artistic-strokes/README.md#the-review-of-2026-12-11)

- 2026-12-06. Proposed brushed strokes for Level 1. A stroke can own one `brush` that fits artwork from an SVG file to each piece of contour the stroke's trim keeps. The stroke's width sets how far the artwork reaches across the contour and its paint stack colors the mark. N4 and the standalone preview implement the contract. `brush` is a new element under `stroke`. [Contract](spec/brush-strokes.md) · [Cases](conformance/brush-strokes/) · [Decision](rfcs/artistic-strokes/README.md)

- 2026-12-06. Added a runnable brush trial. `type="scatter"` places copies of the artwork every `spacing` units along each piece, turned by `orient`. Both readers run it. Its placement rules remain under review. The trial reserves `spacing` as a core attribute name while it runs. Hosts that used an unqualified `spacing` attribute for metadata can move it into their own XML namespace. The trial was withdrawn on 2026-12-13. [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184)

- 2026-12-06. The standalone preview keeps `orient="auto"` facing along a curved stretch a rounding step before its end. It previously faced along +x there.

- 2026-12-03 14:30 UTC. Ratified center registration on both axes for rectangles. Set either registration axis to zero to grow from that edge. [Decision](rfcs/centered-rectangles.md) · [Source migration](migrations/README.md)
- 2026-12-03. Ratified box-relative registration and geometry-local offsets for rectangles, circles and ellipses. Drawable translation and absolute pivot keep their existing meanings. N4 and the standalone preview implement the contract. The canonical corpus uses the new spellings. [Source migration](migrations/README.md) [Contract](spec/boxed-geometry.md) · [Cases](conformance/boxed-geometry/)

- 2026-12-02. Ratified the lens settings and circular-aperture depth-of-field model for perspective cameras. Spatial camera syntax remains under review. [Optical contract](spec/perspective-camera-optics.md)

- 2026-12-02. Added a runnable perspective focus trial with tilted planes and animated focus. The standalone preview embeds the resolved spatial picture in its SVG output. The native N4 editor can select the perspective camera and edit its optics. The trial gives new unqualified spellings such as `projection` and `focus-distance` format meaning. Hosts using these names as metadata can namespace those attributes. [Focus trial and checks](conformance/README.md#perspective-focus-pull)

- 2026-12-02. A stroke can reveal a compound path in authored order with one pair of trim keys. [Contour trim](spec/contour-trim.md#paths-with-several-subpaths)

- 2026-12-02. Level 1 paths accept the SVG winding rules for paints, geometry masks and boolean operands. Unqualified `fill-rule` now has a core meaning on paths. [Path contract](spec/graphics.md#path-data)

- 2026-12-02. Promoted host font resolution and cluster fallback for Level 1. Existing family and weight requests retain their spelling. [Fonts](spec/fonts.md)

- 2026-12-02. Promoted drawable multiply, screen and pass-through scopes with stable isolation during source-filter animation. [Compositing](spec/spatial.md#compositing-and-coverage)

- 2026-12-02. A shape, group, or sequence can own a [backdrop blur](spec/filters.md#backdrop-blur) alongside its source filter.

- Sequence starts and durations accept integer frames such as `48f` and `12f` at the enclosing scene’s authored rate. Existing seconds values keep their meaning. Source in-points continue to use exact seconds. [Sequence timing](spec/sequences.md#sequence)

- Adopted `.nothing` as the canonical text extension. The preview tool is now `ncf-preview`. The [legacy XML corpus](docs/n0-xml-migration.md#fixture-provenance) retains the originals of the duplicate migration examples.

- Promoted [attached drawables](spec/attached-drawables.md) to the Level 1 draft. `u`, `v`, `along`, `vertex` and `orient` now have core meanings on `shape`, `group` and `sequence`. Hosts that used these unqualified spellings for render-neutral metadata can move their fields into their own XML namespace. Rectangles, circles, ellipses and text can omit their origin coordinates, which default to zero per axis. The chapter binds text bounds to horizontal font metrics and resolves point-list and path-data animation before locating children. [Animation](spec/animation.md#property-types-and-exceptions)

- Clarified text as an editable geometry operand in all four boolean operations. The preview uses the bound font outlines and preserves glyph counters. [Boolean cutouts](conformance/cutout.nothing)

- Added `inner-shadow` to source filters and `inset="true"` to rectangle box shadows. Previously unqualified `inset` metadata was render-neutral. It is now a core boolean on `box-shadow`; hosts can namespace unrelated metadata. [Inner shadows example](examples/inner-shadows.nothing)

- Shapes, groups and placements accept ordered source filters. Rectangles can cast independent outer box shadows. All Gaussian blur amounts use `sigma` in local units. The new core attribute names `sigma`, `dx`, `dy` and `spread` are reserved on their defined owners. Existing host metadata using these spellings elsewhere can be namespaced. [Effects](spec/filters.md)

- Paths accept SVG 2 XML path data, including relative commands, shorthand curves, implicit repeats and elliptical arcs. Invalid data produces a diagnostic for the entire value. [Path contract](spec/graphics.md#path-data) · [Runnable example](examples/path-syntax.nothing)

- Image paint now accepts a linked still SVG with the same centered crop and painted alpha as a PNG. Existing image references keep their spelling and fit. [Linked artwork](examples/linked-artwork/scene.nothing)

- Adopted the optional, animatable `scene.background` color. Scenes that omit it retain transparency. This spelling is now a core attribute. Hosts that previously used an unqualified `background` for metadata can move it into their own XML namespace.

- Allowed render-neutral host attributes. The vocabulary checker accepts an optional host spelling list. [Runnable example](examples/host-labels/README.md)

- Rectangles accept a shared circular radius and independently keyable corner radii. The [moving-card aperture](examples/composition-card.nothing) animates one corner of a mask.

- Added optional [horizontal skew](spec/spatial.md#local-to-parent) to shapes, groups, and sequence placements. Existing scenes default to zero skew.

- Closed [stroke trims](spec/contour-trim.md#coverage) accept unwrapped
  endpoints. A single stroke can now travel across the seam.
- Added the [Rust SVG preview CLI](tools/ncf-preview/README.md) and
  [rendered edit checks](conformance/check_preview.py) for the Level 1 draft.

- Added editable text and span keys, spatial groups, masks on composed
  visuals, a common transform for artwork and media, continuous RGBA keys,
  and stroke-local contour trim. The [moving card](conformance/composition-card.md)
  exercises these contracts together.
- First [Level 1 review draft](spec/README.md), with a fixed-canvas SVG
  exchange case and source-preserving edit expectations. [Rectangle case](conformance/rectangle.md)


## Documentation

- 2026-12-04. Added authoring guides, a structural reference, exact XML
  lookup, and checked visual examples for the rehearsal. This changes the
  authoring documentation. Format behavior follows the decisions above and
  the specification. [Guides](docs/guides/index.md) · [Reference](docs/reference/index.md)
