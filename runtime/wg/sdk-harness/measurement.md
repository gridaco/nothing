# Which measurements survive an edit?

**M12D · 18 December 2026 · Internal API decision against libnothing 0.9.9.dev21**
· [Milestones](milestones.md) · [Six decisions](#six-decisions)
· [Repeat the checks](#m13-migration-and-checks) · [M13D results](#m13d-results)

**Keep live text for copy changes and measured pieces for independent
motion.** A label can keep its width while both word pivots move.
A courier can keep its appointment while the distance to the dock
changes. The caller decides what the next edit must preserve.

| Edit | Keep | Revisit |
| --- | --- | --- |
| Reword or resize a label | Its text or span handle, anchor and surrounding scene | Edit the relevant track. Recheck fit for the new states. Rebuild any separately positioned pieces. |
| Change the entry, font binding, underlying face or shaping build | The original script and prior captures | Measure in the target environment again. Render there too. A frozen drawing owns its references only. |
| Move a title, recolor its pieces or bend their host | The measured line while its shaping inputs hold | Draw fresh groups for another placement. Existing followers move with the contour. Check spacing and overlaps again. |
| Move a dock, change the detour or extend the final leg | The schedule and visit order if still intended | Recompute local distance fractions for **all** stops. Update both trail and traveler. |
| Delay departure on an unchanged route | The fractions | Supply new times. Rebuild tracks if their key addresses change. |

## The PIP! label

The [original retail job](pip.md#change-the-label-again) supplies a
master, portrait display and protected bumper. We fixed the
[illustrative 296-unit limit](film-toolkit.md#the-printed-label) before
this trial. It applies to typographic advance in the label's own units.
The spot itself never required that limit.

**First brief.** Use Pip Sans at weight 900. Try 42, then find the
largest whole size that fits both cuts. Center a one-piece label and a
separate pair of movable words at (192, 60) on a 384 × 96 card.
An independent coding agent predicted a project font registry, a
`width` or `advance` and a save call. The installed guide already uses
this exact title. It led to `measure(entry=…)` and `freeze().ncf()`.
This checks the guide on a familiar job. It leaves the [artist trial](artist-handoff.md#artist-session)
open.

**Two placed controls.** Master frame 174 and portrait frame 18 both
use source frame 30. The editor reported local widths within 0.001
of the entry query at each cut, including a one-frame backward seek
and return. The headline and label origins were about (873, 252) apart
in the master and (204, 643) in portrait. Neither placement determines
the type advance.

| Request at size 42 | Local advance | Fits 296 |
| --- | ---: | --- |
| Installed Arial on the test Mac | 289.386 | Yes |
| Arial bound to Aileron Black in a control entry | 301.938 | No |
| Pip Sans in the retail master and display | 301.938 | No |
| Display after replacing only the font bytes with Grid Sans | 291.270 | Yes |
| Original Aileron label with one trailing space | 309.330 | No |

The last space added 7.392 units without changing the picture at a
fixed **left** origin. Moving the full project preserved both readings
and pictures. On a disposable copy, replacing the display face alone
changed its picture. The master and bumper samples held. Restoring the
face restored all samples. All 43 original project files retained their
hashes.

Pass the entry that opens the film. Its folder and `composition.timeline`
agreed. The two linked shots opened alone failed to find Pip Sans here.
A present [manifest](../../cli/README.md#measure-one-line-experimental)
defines the entire collection. A missing bound file raised `RuntimeError`
naming the manifest, binding and path. Restoring the file allowed a fresh
query. Omitting `entry` would ask a different question.

**Delivery matters even after a successful query.** With both intact
text and pieces, [standalone render](../../../sdk/python/RENDER.md) failed
for the unavailable alias. With the colliding Arial name it succeeded
and returned different pictures from the bound entry. `measure` reads
fonts without validating the film. Save the drawing with its bindings
and sample that actual entry in Nothing.

## The second spelling

The first answer was **41** at 294.749. Then the author received a
change to **Double Cherry!** at frame 6 and a later request to shorten
that key to **Cherry**. Both starting and corrected copy must fit in
each cut. In the Aileron cuts the correction needed 298.760 at size 40
and 291.291 at **39**. With the alternate display face the same correction
would fit at 41. The master still sets the shared limit.

Set `retail` to the `Path` of the supplied master folder containing
`display/`. The search policy belongs to the film. A proportional
estimate of 41.174015857560164 for the original copy measured
296.00000000000006. Choose the acceptable sizes
and precision, then check the chosen value.

```python
from pathlib import Path
import nothing as n
from nothing.typography import measure

def fit(retail: Path):
    names = ("Double Cherry", "Double Cherry!")
    for size in range(42, 0, -1):
        lines = {
            (cut, name): measure(name, font="Pip Sans", weight=900, size=size, entry=cut)
            for cut in (retail, retail / "display") for name in names
        }
        if all(line.advance <= 296 for line in lines.values()):
            return size, lines
    raise ValueError("No shared size fits")

size, lines = fit(retail)
card = n.Scene(384, 96, fps=24)
place = dict(at=(192, 60), anchor="middle", fill="#FFF8DAFF")
title = card.text("Double Cherry", font="Pip Sans", size=size, weight=900, **place)
copy = title.value.hold([(0, "Double Cherry"), (6, "Double Cherry!")], fill="freeze")
first = card.freeze()
for cut in (retail, retail / "display"):
    shorter = measure("Cherry", font="Pip Sans", size=size, weight=900, entry=cut)
    assert shorter.advance <= 296
copy.set_key(frame=6, value="Cherry")
second = card.freeze()
```

We checked the shorter copy at 39. The two holds matched
each intended static label at 6, 5, 0 and 6. Changing the key back
restored the same bytes. For a line with spans, key the changing leaf.
In a separate test the **Cherry** span grew to 44, then to 42 in a new
revision. On release at frame 12 both versions inherited the line's
new size of 38. The surrounding text moved with the sampled layout.

**Raise the second word eight units.** The author chose frame 12 for
its return. `part.text` is a string. `part.group.text("Cherry!", …)`
added a seventh child after the original six letters. Even replacing
just that word would miss the first word's shift from x = 121.7415 to
116.2815. Switch two complete layouts and keep the same motion.

```python
moving = n.Scene(384, 96, fps=24)
for index, name in enumerate(("Double Cherry", "Double Cherry!")):
    layer = moving.group()
    _, word = lines[retail, name].draw(layer, by="word", **place)
    layer.opacity.hold([(0, 1 - index), (6, index)], fill="freeze")
    word.group.y.linear([(0, word.y), (6, word.y - 8), (12, word.y)], fill="freeze")
words = moving.freeze()
```

Use the display's own line for that entry. Both originals and the
alternate face matched single-layout references at 0, 6 and 12.
Frame 6 repeated after seeking back. This is one production with
several checks.

## What width misses

**The smaller alternative worked here.** Place temporary intact text
in the editor. Measure each full line and the prefix `"Double "` through
`layerGeometry`. Place two ordinary text nodes at the centered left
edge and that edge plus the prefix width. Apply the lift to a group
around the second word. Both faces matched intact text at rest. Against
the measured pieces, zero to two pixels differed in each of 17 requests
per face, including backward seeks. Keep the ordinary solution for a
known split. A general prefix calculation cannot establish safe breaks
or preserve contextual shaping. Separate paints carry no pixel equality
promise.

**The same width can hide a stale layout.** In the
[maintained comparison](../../../sdk/python/harness/measurement_pictures.py),
replace only the bytes at one bound path. Keep the entry, family, weight,
size, copy and manifest. Center **Fizz Pop** at x = 148 and also set
the words on the full length of a line.

| Face at size 42 | Advance | Rest x of each word | Rest fraction on the path |
| --- | ---: | --- | --- |
| Grid Sans | 170.772 | 105.202, 196.153 | 0.249385, 0.781972 |
| Aileron Black | 170.772 | 103.669, 192.751 | 0.240408, 0.762051 |

The retained line still authored the old positions. Under the **same
final binding**, the old and newly laid out drawings rendered differently.
Neither a path nor an equal advance validates reuse. The line records
positions. It cannot pin the font bytes or detect a later substitution.

**An intact line can work when pieces fail.** At size 42 in Caveat,
one `b` advanced 18.27. Two isolated advances sum to the placed width
of `bb`, 36.54. The second glyph changes in context. The native query
refused the byte range `[1, 2)`. The intact label still switched to
`A` at frame 8 and back on seeking to 0. Preserve this conservative
[split check](../../engine/src/render/ncf/text/measure.rs), even for
`by="word"`. Use placed layout for intact unsupported copy. Defer a
separate width-only query until a pre-placement job requires it.

**Which positions are live?** `draw` and `follow` add fresh groups
without another query. The default unit is a shaped cluster. A word
groups nonspace clusters. Spaces contribute advance and have no group.
The returned `x`, `y` and `along` are initial local values. Animate
the returned group. Bending a three-point line under the corrected
words preserved their fractions and matched fresh attachment on the
new route. `follow` spaces pivots over an interval, facing the tangent.
It preserves size. Check legibility again on a shorter path.

## Back to the dock

A courier reaches the dock at 8, leaves at 14, visits the bin at 22,
returns at 30 and delivers at 42. The map doubles horizontal distances
on screen. First move the dock and its spur. Then extend only the
last leg. Distances for the stroke and traveler are local.

| Route | Local length | Arrival and departure | Return |
| --- | ---: | ---: | ---: |
| Original | 160 | 30/160 | 110/160 |
| Moved dock and deeper spur | 200 | 60/200 | 180/200 |
| Longer last leg | 220 | 60/220 | 180/220 |

```python
from nothing.recipes import vertex_progress

points = [(20, 30), (80, 30), (80, 30), (80, 90), (80, 30), (100, 30)]
times = (0, 8, 14, 22, 30, 42)
keys = list(zip(times, vertex_progress(points), strict=True))
map_card = n.Scene(264, 120, fps=24)
route = map_card.group(scale=(2, 1)).polyline(points)
stripe = route.stroke("red", width=3, join="round", end=0)
tip = route.attach()
tip.circle(at=(0, 0), r=4, fill="white")
trim = stripe.end.linear(keys, fill="freeze")
travel = tip.along.linear(keys, fill="freeze")

longer = [*points[:-1], (120, 30)]
revised = list(zip(times, vertex_progress(longer), strict=True))
route.set_points(longer)
for frame, value in revised:
    trim.set_key(frame=frame, value=value)
    travel.set_key(frame=frame, value=value)
```

Ordinary cumulative `math.dist` sums divided by the total produced
identical drawings on all three routes. Keep one value per visit.
The duplicate gets two equal fractions. Its two distinct times create
the wait. The return to that coordinate has a larger fraction. Using
screen distance instead gave 3/7 at the moved dock, already down the
spur. Old keys missed the new dock by 45 pixels at frame 8. Revising
only the traveler left the stripe behind. Delaying departure to 18
reused the fractions. The courier stayed at the dock at 16 and still
returned at 30.

**Remove the calculation for a marker alone.** In a separate version,
use `marker = route.at_vertex(0)` and
`marker.vertex.linear(list(zip(times, range(len(points)), strict=True)), fill="freeze")`.
Changing only the points then sufficed. With one cue per vertex and
no auto orientation, the marker matched recomputed `along` pictures
on all 129 frames across the three routes. With only endpoint keys
on a different route, passing through repeated indices introduced a
wait from 10 to 20. At 15 the marker was at x = 160 instead of 120.
Automatic orientation also differs at corners. A vertex bisects the
turn and `along` takes the outgoing direction. Keep the distinction in
[attachment](../ring-1.md#p03) and the [route checks](../../../sdk/python/harness/pictures.py).

**Validate before editing.** A stationary polyline is legal.
`vertex_progress` needs travel. Changing the points first left the
live route stationary after measurement failed. Its earlier freeze
survived. Compute the new fractions and check the schedule before
editing the existing tracks. `zip(strict=True)` catches a missing cue
but cannot check time order. A missing key address cannot be inserted
by `set_key`. Stage a fresh drawing for a different schedule or vertex
count. A sequence of successful calls has no implicit rollback.

## Six decisions

| Contract | Without it | Internal decision | Owner | Vocabulary | Revision and repair | Adjacent changes and reversal |
| --- | --- | --- | --- | --- | --- | --- |
| Bound line · D25 | Place a temporary label and read its local bounds. The CLI also supplies raw starts. | Keep the strict, optional single-line query. | Ring 1 [P14](../ring-1.md#p14) in Nothing. Python checks and presents the answer. | `nothing.typography.measure(entry=…)` and `advance`. `width` would confuse ink, layout and travel. | Restore a missing face, query each cut again and render there. | Keep fit and cache policy with the film. Reopen for a supported positioned-glyph mismatch or a required intact-only measurement before placement. |
| Editable copy and size · D40–41 | Switch whole groups and reposition neighbors manually. | Retain literal held copy and inherited size on text and spans. | Ring 1 [P01–02](../ring-1.md#p01) and the reader's layout. | `text` adds, `value.hold` switches and `size` changes layout. | Keep the track to revise one key. Animate the leaf when a span owns the copy. | Use group scale for emphasis that must leave the spacing fixed. Revisit if an author needs a single saved node with independent transforms per word. |
| Moving type · D42–43 | Independent text for a known split. A rigid label needs one follower. | Keep grouping and normalized spacing in the optional Python library. | Shared trial over P14 and P01–03. Native shaping decides which splits work. | `draw`, `follow` and `by="word"`. A group holds positioned text children. | Regenerate from new copy, preserve motion by intent and retry placement on a valid parent. | Defer mutable selectors, raw Python cluster records and physical tracking. Reopen when a second author needs information the returned pieces cannot provide. |
| Timed route · D49, D20 | Sum local distances or key vertex indices for one marker. | Keep the checked tuple as a recipe. Keep trail pairing and cues local. | Python calculation over supplied points. P03 locates the actual follower. | `nothing.recipes.vertex_progress(points)`, `vertex` for index and `along` for distance. | Compute before insertion and revise both tracks. Preserve repeats. | Reopen for sampled curves or a recipient who must retime both through one saved relationship. No universal geometry service. |

## M13 migration and checks

**One failed call left a change.** In dev21, `draw` creates the first
group before the writer refuses a text child inside a warp. Run this
on a disposable scene with the measured retail line above.

```python
trial = n.Scene(384, 96, fps=24)
warp = trial.warp(width=100, height=80, columns=1, rows=1,
                  points=[(0, 0), (100, 0), (0, 80), (100, 80)])
parent = warp.group()
line = lines[retail, "Double Cherry"]
before = trial.freeze()
counts = [before.ncf().count(b"<group")]
for _ in range(2):
    try:
        line.draw(parent, by="word", **place)
    except ValueError as error:
        assert "warp" in str(error)
    else:
        raise AssertionError("The warp accepted text")
    counts.append(trial.freeze().ncf().count(b"<group"))
```

1. Dev21 gave `[1, 2, 3]`. The earlier freeze kept one group. Rebuild
   the damaged draft from its recipe. In M13 check the destination's
   text eligibility before publishing the first group. Require `[1, 1, 1]`,
   unchanged bytes and live handles, then exactly two new groups on a
   valid parent. Put that regression with the
   [writer checks](../../../sdk/python/tests/test_typography.py).
2. Keep calls and saved data compatible. Document that `group.text`
   appends, the two-layout correction, and the difference between
   standalone and entry playback. Correct `follow`'s “polyline or path”
   diagnostic to cover eligible contour hosts such as circles. A compound
   path refused visible pieces without insertion. Spaces alone returned
   an empty tuple. An empty polyline passed the reader under the
   [origin rule](../../../ncf/spec/attached-drawables.md#locators).
   Successful attachment cannot certify usable length or clearance.
3. Keep the [retail checks](../../../sdk/python/harness/measurement_pictures.py)
   and [two reroutes](../../../sdk/python/harness/pictures.py) under
   [`--pictures`](../../../sdk/python/harness/README.md). They use the
   [two local CC0 faces](../../fixtures/fonts/README.md) and synthetic
   geometry. The production copies, competing implementations and
   frame batches remain local. Carry entry selection and replacement
   into [M12E](delivery-review.md#four-pip-entry-points).

Dev21 passed 33 portable cases and 247 package tests on each CPython
3.11–3.15. The 3.13 combined run passed 64 Python cases with Metal and
standalone preview, plus two Rust motion tests. Both native measurement
tests passed with `cargo test --locked -p nothing-engine --lib render::ncf::text::measure::tests`.
The warp reproduction was still open at the end of M12D.

## M13D results

**18 December 2026 · Python `0.9.9.dev28` and JS `0.9.9-dev.28`.**
Before adding the first visible piece, `draw` checks the parent
using the same rule as the ordinary shape writer. The saved format, successful
calls and native shaping rules are unchanged. JS stays on its existing
authoring subset.

| Same draft with a track on the group in the warp | Dev27 | Dev28 |
| --- | --- | --- |
| Group count before and after two rejected draws | 1 → 2 → 3 | 1 → 1 → 1 |
| Draft bytes after each refusal | Changed | Identical to the prior freeze |
| Count after retrying both words at the scene root | 5 | 3 |

The [writer tests](../../../sdk/python/tests/test_typography.py)
also revise the retained track and check the earlier freeze. The
[picture test](../../../sdk/python/harness/measurement_pictures.py)
retries with the same line, changes the spelling at the peak of the
lift and compares frames 6, 0, 12 and 6 with isolated layouts.
An empty group can leave the picture unchanged. Keep both checks.

**PIP!** Both wheels reproduced all nine M12D label drawings byte
for byte. The master at 174 and portrait at 18 agreed with `measure`
within 0.001. In a moved copy, swapping only the display's font bytes
changed its advance from 301.938 to 291.270 at 42. The master and
booked bumper samples held. Restoring the face restored the display.
All 43 supplied files retained their hashes. The [installed example](../../../sdk/python/README.md#move-the-letters-experimental)
fits both spellings at 39. The guide's card reproduced the independent
layout with white ink. A standalone render still failed for Pip Sans
and produced different pixels for a colliding installed name.

**Contours.** The writer placed two words on a circle at 0.875
and 1.125, across the end of the lap. A compound path, empty path
and Boolean operand refused visible followers without insertion. On an empty polyline the rendered word
matched placement at the local origin. Space-only calls still add
nothing. The [dock comparison](#back-to-the-dock) reproduced all
129 marker frames for the three full schedules. Sparse keys and automatic
orientation still differed. Keep `vertex_progress` for supplied points
and recompute before rerouting. The [open/closed switch](api-review.md#when-the-contour-closes)
remains a format and playback question.

**Guide checks.** The 320.5 × 180 scene rendered at 321 × 180.
We rechecked [local solid slots and the one-frame brush conflict](api-review.md#one-paint-two-uses)
and repeated [nine rig revisions](api-review.md#one-rig-nine-revisions). The [matte retry and parent order](api-review.md#the-two-mask-owners)
reproduced the earlier results. In the slide example the parent order
track changed frames 60 and 71 and left 59 and 72 unchanged.

**Verification and rollback.** Each CPython 3.11–3.15 passed 281
package tests, 39 portable cases and four paired cases with Node 24.
Strict mypy passed for the writer and installed caller. The staged JS
package passed strict TypeScript and 27 tests. On Apple silicon,
3.13 passed 78 combined cases including the portable set,
73 parity checks and 88 example checks. Both Rust motion tests and
both native measurement tests passed. The [18 authoring cases](authoring-review.md)
and precision regression passed again. Each writer reproduced its own
61 dev27 inputs. The prior diagnostics and partial write occurred on
[private dev27](discovery-inputs.md#m13c-results).
The [typography tests](../../../sdk/python/tests/test_typography.py)
check that repeated refusals preserve the draft. Rebuild a previously
damaged draft from its last good recipe. Retain dev20 for the artist handoff.

| Private artifact | SHA-256 |
| --- | --- |
| Python wheel | `c6c39812e33a542ac56f4d5abe177e09dfb9a3321fdfac82304ae7a856125011` |
| Python source archive | `c5c9f688a024144c9f5f8029669c69d7a7fe4b30a4f3cf6f3ec13385dea9cb61` |
| Staged JS authoring package | `da2ab86459f2f57a816c69f108706c743b3b46431293396f88ecac576c1096e5` |
