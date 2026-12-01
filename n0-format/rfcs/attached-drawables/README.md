# Attached drawables

**Promoted into the Level 1 review draft on 2026-12-01.** This directory preserves the proposal, experiments and review behind the [normative chapter](../../spec/attached-drawables.md). Decision: [gridaco/nothing#146](https://github.com/gridaco/nothing/issues/146). A drawable written inside a shape is attached to that shape's geometry, and one locator names the point where its origin sits. There are no ids and no references. It follows SVG's marker and extends it to bounds, to distance along a contour, and to text as a host.

| Read | For |
| --- | --- |
| [Level 1 chapter](../../spec/attached-drawables.md) | The chapter: hosts, locators, placement, paint order, animation, what is reported, vocabulary, SVG interchange |
| [guide.md](guide.md) | The same rules in about 900 words, as they would be taught in `llms.txt` |
| [precedents.md](precedents.md) | SVG marker, CSS motion path, After Effects nulls on paths, Blender, CAD constraints, Illustrator's pattern brush |
| [cases/](../../conformance/attached-drawables/) | 21 scenes, each with expectations a second implementation can read |
| [authors/](authors/) | Scenes and answers from authors who saw only the guide |
| [engine/](engine/) | A disposable resolver, renderer, case runner and property fuzzer |
| [pictures/](pictures/) | Five cases drawn as an inspector would show them |

## The rules

1. **The host of a drawable is the nearest enclosing shape, or the scene.** A shape, group or sequence can be written inside a shape. A group has no geometry: what is inside it is attached to the host outside it.
2. **One locator names the point.** `u` and `v` are shares of the host's bounds. `along` is a share of its contour's length, in the measure a stroke's trim uses. `vertex` is an authored point. With none, the drawable is at its parent's origin, as today.
3. **The drawable's own transform comes after.** Its translation is the offset from the point. `orient="auto"` adds the contour's direction to its rotation.
4. **Paint order is document order.** Written before the host's geometry, a drawable paints beneath it. Written after, above it.
5. **A locator is an animated number.** Keying the host's geometry moves everything on it. Keying a locator moves one drawable. Keying a transform moves a drawable and what is attached to it.

A host's geometry never depends on what is attached to it, so a scene resolves in one pass and every document has one result.

## What ran

Run these from the repository root. They need Python 3.9, Pillow and fontTools. Text in the pictures uses PT Serif from the [shared font fixtures](../../../fixtures/fonts), or from `NCF_FONTS`. The checks use arithmetic text metrics and need no font.

```sh
python3 n0-format/rfcs/attached-drawables/engine/run.py            # 21 cases, 235 checks
python3 n0-format/rfcs/attached-drawables/engine/run.py --render   # out/<case>.webp and out/<case>-strip.webp
python3 n0-format/rfcs/attached-drawables/engine/run.py --plain    # the same without the inspector overlay
python3 n0-format/rfcs/attached-drawables/engine/run.py --dir=n0-format/rfcs/attached-drawables/authors   # 4 scenes, 22 checks
python3 n0-format/rfcs/attached-drawables/engine/fuzz.py 3000 --plant
python3 n0-format/rfcs/attached-drawables/engine/run.py --render --out=n0-format/rfcs/attached-drawables/pictures markers card paint-order mask-source caret
```

| Evidence | Result |
| --- | --- |
| Cases | 21 of 21, 235 checks. Each expected number was derived by hand with arithmetic text metrics. |
| The draft's own numbers | The arrowhead on the draft's trimmed road lands on the positions that chapter publishes. A host with the spatial chapter's worked transform puts its attachment where that chapter says the point goes. |
| Edits | Five cases apply one textual change to their source and check the result, such as moving an arrowhead to another vertex, widening a rectangle or replacing a word. |
| Properties | 3,000 random documents at three frames hold eight invariants: 54,260 points placed by `u` and `v`, 37,804 by `along`, 13,110 by `vertex`, and 113,270 reports. 527 of the documents carry a number near the limit of a double. Three resolvers broken on purpose are each caught. |
| Authors | Four authors, two on a small model and two on a mid-size one, read the base guide and this entry and nothing else. Each wrote one brief the guide does not show: a progress bar, a route with an upright label, a price with a glow beneath it, and a dial inside a group. All four scenes are right as written, by 22 checks taken from the briefs. All 36 reading answers are right. The guide then gained six sentences for the points they said they had to guess. |
| Review | An independent reviewer read the chapter against the draft, ran the resolver and wrote its own probes. It found no fundamental flaw. It found five gaps that needed a rule, five that needed clearer wording, false or loose statements, and resolver bugs. All are folded in below. |

The properties are: every document resolves and stays finite; seeking gives the same result as any other order; wrapping a drawable in a plain group moves nothing; a drawable's transform and attachments move nothing outside its subtree; reordering siblings moves nothing; a transform keeps a drawable's subtree rigid; a located point lies on its host; and a whole lap of a closed contour returns to the same place.

### The cases

| Case | What it shows |
| --- | --- |
| [01 road arrow](../../conformance/attached-drawables/01-road-arrow.nothing) | An arrowhead rides the end of a trimmed stripe on the draft's own road, with the same two keys |
| [02 markers](../../conformance/attached-drawables/02-markers.nothing) | A drawable on each vertex of a polyline whose points are keyed |
| [03 travel](../../conformance/attached-drawables/03-travel.nothing) | Travel along a curve, facing it, with followers |
| [04 card](../../conformance/attached-drawables/04-card.nothing) | A badge, footer and handle on a card whose size is keyed |
| [05 counter](../../conformance/attached-drawables/05-counter.nothing) | A unit follows a number whose copy and size change |
| [06 orbit](../../conformance/attached-drawables/06-orbit.nothing) | Six discs lap an ellipse whose radius is keyed |
| [07 stagger chain](../../conformance/attached-drawables/07-stagger-chain.nothing) | A run of words, each attached to the one before |
| [08 reported](../../conformance/attached-drawables/08-reported.nothing) | Every diagnostic and its result |
| [09 groups](../../conformance/attached-drawables/09-groups.nothing) | Groups pass through; grouping moves nothing |
| [10 paint order](../../conformance/attached-drawables/10-paint-order.nothing) | A glow beneath its host, a badge above, one fade |
| [11 contours](../../conformance/attached-drawables/11-contours.nothing) | Start and direction of every geometry's contour, and facing at corners |
| [12 vertices](../../conformance/attached-drawables/12-vertices.nothing) | Vertices of lines, polylines, polygons and paths; fractions; wrapping |
| [13 bounds](../../conformance/attached-drawables/13-bounds.nothing) | Bounds of every geometry, text included, and a geometry with no points |
| [14 transforms](../../conformance/attached-drawables/14-transforms.nothing) | The composition order, with the draft's worked numbers |
| [15 keyed locators](../../conformance/attached-drawables/15-keyed-locators.nothing) | Hold, linear, spline, repeat, release, and a track with no base |
| [16 mask source](../../conformance/attached-drawables/16-mask-source.nothing) | An iris that opens from the middle of a word |
| [17 sequence](../../conformance/attached-drawables/17-sequence.nothing) | An attached placement, parent time and source time |
| [18 viewport](../../conformance/attached-drawables/18-viewport.nothing) | A scene with no dimensions places itself in any viewport |
| [19 nested hosts](../../conformance/attached-drawables/19-nested-hosts.nothing) | Three levels of attachment |
| [20 caret](../../conformance/attached-drawables/20-caret.nothing) | A caret at the end of a line being typed |
| [21 limits](../../conformance/attached-drawables/21-limits.nothing) | A report that appears at a key, hosts of one point, values that cannot be placed, rejected geometry |

`--render` draws each case as an inspector would show it: the host's contour and bounds, its vertices, the point each locator names, the offset and the facing. The pictures land in `out/`, which is not committed. The five below are kept in [pictures/](pictures/), written by the last command above.

![A dot on each vertex of a polyline whose points are keyed](pictures/02-markers.webp)
![A badge and footer on a card whose size is keyed](pictures/04-card.webp)
![A glow beneath its host and a badge above, fading as one](pictures/10-paint-order.webp)
![An iris mask that opens from the middle of a word](pictures/16-mask-source.webp)
![A caret at the end of a line being typed](pictures/20-caret.webp)

## Accepted decisions

The model was chosen on 2026-12-01. Writing it as a chapter needed these further decisions. Each is in the spec's [decision table](../../spec/attached-drawables.md#design-evidence) with its alternative.

1. **Groups pass through.** The first sketch reported a locator inside a group. Grouping is the commonest structural edit and must not move anything. Case 09 and the grouping property hold it.
2. **Position against the geometry element sets beneath or above.** The first sketch always painted attachments above.
3. **A host with attachments is one isolated picture.** Its opacity, mask and filter apply to the whole, as a group's do.
4. **One kind of locator per drawable, and a reported one leaves the drawable at its parent's origin.**
5. **`along` faces the way the contour leaves a point. A whole `vertex` faces halfway through its corner**, as an SVG mid marker does.
6. **`vertex` exists only where the author wrote points.** A rectangle and an ellipse have none. Inserting a point is a structural edit that renumbers attached `vertex` values.
7. **A mask's source takes a locator. A boolean's operand does not**, and what is written inside an operand is reported.
8. **Text's box uses the text element's own ascent and descent**, and its width is the `inline-size` when there is one.
9. **The offset turns with `orient="auto"`**, as in CSS motion path.
10. **A keyed locator needs an authored base**, as an animated `inline-size` does.
11. **A report is tested at each sample**, because a host can gain or lose points at a key.

## What the review changed

| Finding | Change |
| --- | --- |
| A report could appear or vanish at a key, and the chapter spoke only of authored values. | Reports are per sample. Case 21 checks one that appears at frame 10. |
| "Added to the rotation" and the formula gave different places when a drawable has a pivot. | The drawable is turned about the point. The formula stands. |
| `along` exactly on a corner got a halfway direction for one sample, decided by rounding. | `along` faces the leaving direction. Only a whole `vertex` faces halfway, with a stated tolerance. |
| A locator with a track and no base jumped between the origin and the contour. | A keyed locator needs a base. |
| A host of one point, a zero-width rectangle and rejected path data were unstated. | "Hosts at their limits" states each. Only a geometry with no coordinates has no bounds. |
| What is attached to a mask source or an operand was undefined. | A geometry mask ignores it, an alpha or luminance mask sees it, and an operand reports it. |
| Inserting a point renumbers `vertex`. | It is a structural edit that the editor carries through. |
| A share or geometry near the limit of a double gave a point that is not finite. | It is reported and the locator is not used. |
| The fill's bottom blend mode against a drawable beneath was unstated. | Drawables beneath are earlier operations of the same shape. |
| SVG import loses more than two things. | Five losses are listed. |
| The resolver raised on a fractional frame rate, on `M 0` and on a lone `width`, misread later subpaths, and accepted non-ASCII digits. | Fixed, and the property run now generates such inputs. |

The reviewer also listed six traps for authors. They are in the spec's design evidence. The one that matters most: an omitted `v` is the parent's y = 0, not the baseline, so a text host keeps its `x` and `y` at 0.

## Outside the chapter

Sibling relations, which are the pin proposal. Size from a host. A flat run of words. Upright attachment. Repetition. The end of a text's last line. Surfaces. The spec lists each with what it would need.

## What the resolver does not read

Elliptical arcs in path data, per-corner radii, the bounds of a boolean other than a union, shaped or right-to-left text, alpha and luminance masks, filters and referenced sources. It recurses once per level of nesting, so a tree several hundred levels deep exceeds Python's limit. A coordinate near the limit of a double overflows in ordinary transform arithmetic, which is the draft's matter and not this chapter's. The prototype mixes similarly shaped numeric strings. The [animation chapter](../../spec/animation.md#property-types-and-exceptions) specifies the typed interpolation used by Level 1.
