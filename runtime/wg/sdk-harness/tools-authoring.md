# Eight authoring tools to challenge

**Ring 3 · 15 December 2026 · design comparisons only.** Each pair shows
the same job with and without a proposed operation. The *after* calls are
Python sketches. Names, types, imports and package boundaries are open.
None is an export of the [trial SDK](../../../sdk/python/README.md).
The numbers below are expected results for review.

Start each pair from the same inputs. Keep the original when a calculation
fails. A proposed edit describes changes to a particular revision. Only a
writer with authority over that revision can accept it. A calculated value
travels to another artist only if someone saves it or its derivation.

| What should survive the next edit? | Compare |
| --- | --- |
| One badge keeps its nudge. Another drawing becomes a separate asset. | [Instance overrides](#instance-overrides) · [Make independent](#make-independent) |
| The route changes shape. The arrow still follows the reveal. | [Draw-on](#draw-on) |
| A new view changes the blend. A repainted surface still carries the token. | [Pose grid](#pose-grid) · [Mesh pin](#mesh-pin) |
| Spelling changes independently of a fade. A page break moves between words. | [Text entrance cues](#text-entrance-cues) · [Caption pagination](#caption-pagination) |
| A new take appears inside the same moving window. | [Track matte](#track-matte) |

## Instance overrides

[J09](jobs.md#j09-keep-a-local-adjustment-through-a-rebuild) gives badge B
a six-unit upward nudge. The next layout inserts X, reorders the badges
and changes every border. [After Effects Essential Properties](https://helpx.adobe.com/after-effects/desktop/motion-graphics/essential-properties/essential-properties.html)
lets one use override an exposed property while other properties remain
linked. Expose a local offset here so a later layout can still move B.

**Before** · The production supplies all defined roles, including hidden
badges. Offsets are measured in local units with positive Y down.

```python
order = ("X", "C", "A", "B")
defaults = {(badge, "label.dy"): 0 for badge in order}
key = ("B", "label.dy")
edits = {key: -6}
values = {k: edits.get(k, base) for k, base in defaults.items()}
unmatched = {k: v for k, v in edits.items() if k not in defaults}
```

**After** · Ask one function to report every unresolved adjustment.

```python
result = resolve_overrides(defaults, edits)
assert result.values[key] == -6 and not result.unmatched
removed = {k: v for k, v in defaults.items() if k[0] != "B"}
assert resolve_overrides(removed, edits).unmatched == edits
assert resolve_overrides(defaults, {}).values[key] == 0
```

**Revision and handoff.** Use stable authored IDs. In this trial each
field is a finite scalar. Only the producer can say that label offsets
are exposed while borders still come from the template. The value replaces
the exposed offset. Rebuilding twice still applies −6 once, relative
to the new baseline. Filter visibility after resolving. Removing B leaves
the edit available for deliberate reassignment. Deleting the edit restores
the current default. Reject nonfinite or nonscalar values. The producer
checks field-specific units and constraints before passing these maps.
The producer must detect duplicate identities before constructing a map,
keep IDs distinct across replacements and carry the edits with the recipe.
An inspection path valid for [one session revision](../../spec/editor-session.md)
cannot supply that continuity.

**Keep local.** The dictionary already handles this job. Reconsider if
several generators need the same field checks and unmatched-edit report.
Saving arbitrary edits through regeneration requires a separate agreement
on which fields each author owns.

## Make independent

For [J07](jobs.md#j07-recolor-only-the-return-trip), copy the return arrow
before tinting it. Further changes to the original geometry should reach
only the outbound trip. [Blender Make Single User](https://docs.blender.org/manual/en/5.0/scene_layout/object/editing/relations/make_single_user.html)
distinguishes copying the object data from copying its dependencies. Limit
this comparison to one sibling drawing. Referenced assets stay shared.

**Before** · The author has read the [index](../../examples/route-card/composition.timeline)
and [artwork](../../examples/route-card/route.nothing) as bytes. These
unique byte matches are deliberately specific to this fixture.

```python
name = "return.nothing"
old = b"[52,92) V2 route.nothing in 14"
new = b"[52,92) V2 return.nothing in 14"
gold, lilac = b"#F9DE6680", b"#F5B8FF80"
assert index.count(old) == art.count(gold) == 1
changes = {"composition.timeline": index.replace(old, new),
           name: art.replace(gold, lilac)}
```

**After** · Supply the same bytes, resolved placements and revision
as one snapshot. Keep the paint decision separate.

```python
fork = make_independent(snapshot, path="V2:route.nothing@52", new_file=name)
changes = dict(fork.changes)
assert changes[name] == art and art.count(gold) == 1
changes[name] = changes[name].replace(gold, lilac)
assert changes["composition.timeline"] == index.replace(old, new)
```

**Revision and handoff.** Propose a fresh sibling and one source-preserving
reference edit. Retain all intervals, offsets and annotations. A writer
must validate the final pair, check that the sibling is still unused and
recheck both input revisions before publishing. Refuse an ambiguous use
or a row inside a reused child index. Changing that row would affect
several occurrences. A [resolved path](contracts-01.md#d09) alone supplies
neither exact file bytes nor authority to replace them.

Reopen the two drawings. Frames 30 and 60 should show gold and lilac
respectively. Move the original third vertex to (308, 164). The copy
keeps (308, 211). **Keep the distinction from an override.** Trial a
planner only if it saves repeated reference edits. Leave conflict handling
and recovery with the [writer](routes.md).

## Draw-on

**M5B follow-up.** The sketch below predates Python contour access.
[Run the trial](film-animation.md#paths-and-strokes) with two ordinary
tracks. The proposed `draw_on` helper remains a comparison.

In [Route Card](../../examples/route-card/route.nothing), a stripe grows
over a full casing. The arrow's origin follows the stripe's centerline
endpoint. [GSAP DrawSVG](https://gsap.com/docs/v3/Plugins/DrawSVGPlugin/)
expresses a visible interval as percentages or lengths. [MotionPath](https://gsap.com/docs/v3/Plugins/MotionPathPlugin/)
addresses a position along a path. Try one set of progress keys for both.

**Before** · Use local frames at 30 fps. The last key is at 1½ seconds.
The author already has the stripe and an arrow attached to its host.

```python
keys = ((0, 0.0), (18, 0.36), (45, 1.0))
tracks = {(stripe, "trim.end"): keys, (arrow, "along"): keys}
```

**After** · Ask for a checked pair of track descriptions.

```python
pair = draw_on(stripe, tip=arrow, progress=keys)
assert pair.trim_end.keys == pair.along.keys == keys
faster = draw_on(stripe, tip=arrow, progress=((0, 0.0), (30, 1.0)))
```

**Revision and handoff.** Require one open, positive-length contour, trim
starting at zero and an attached tip on that same geometry. Require
at least two keys. Validate
strictly increasing frame addresses and finite nondecreasing progress in
[0, 1]. Use linear interpolation and hold the final value. Leave tip art,
visibility, orientation and the casing with the artist. In the
[two-leg example](../../../ncf/spec/contour-trim.md#full-casing-growing-stripe),
¾ progress reaches (60, 15). Extend the second leg by 20 and both
the trimmed centerline and arrow origin reach (60, 30) in local space.
The waypoint attached to a particular vertex has a different job. It
should remain on the bend even when the reveal passes it. A round cap or
projecting arrowhead can extend beyond that point.

**Combine at authoring time.** An NCF writer can save
[trim](../../../ncf/spec/contour-trim.md) and an
[attached locator](../../../ncf/spec/attached-drawables.md#locators).
Geometry edits then carry both. Retiming one saved track independently
can separate them. At the time of this sketch the Python builder lacked
these authoring calls.
Drop the pairing helper if sharing one tuple suffices. A requirement for
one editable progress control after reopening would need a durable link.

## Pose grid

The [Live2D keyform lesson](https://docs.live2d.com/en/cubism-editor-manual/keyform-xydirection/)
arranges three X and three Y keys into nine drawings. For
[J10](jobs.md#j10-add-a-view-to-a-turning-head), inspect the contribution
of each drawing before touching a received rig. Use bilinear interpolation
on possibly uneven axes, as in the linear case of
[SciPy's regular grid interpolator](https://docs.scipy.org/doc/scipy/reference/generated/scipy.interpolate.RegularGridInterpolator.html).

**Before** · A rigger knows the current cell spans zero to one on each
axis. The top-right cheek point has a correction of (+8, −8).

```python
from fractions import Fraction as F

turn = pitch = F(1, 2)
corner = turn * pitch
delta = (8 * corner, -8 * corner)
assert delta == (2, -2)
left = F(1, 3)  # after inserting and then moving the neighboring column
assert (turn - left) / (1 - left) * pitch == F(1, 8)
```

**After** · Return weights by pose ID so they can drive different parts.

```python
columns = (("left", -1), ("front", 0), ("right", 1))
rows = (("low", -1), ("level", 0), ("high", 1))
w = pose_weights(columns, rows, at=(turn, pitch))
assert w["right", "high"] == F(1, 4) and sum(w.values()) == 1
inserted = (*columns[:2], ("detail", F(1, 4)), columns[2])
moved = (*inserted[:2], ("detail", F(1, 3)), inserted[3])
revised = pose_weights(moved, rows, at=(turn, pitch))
assert revised["detail", "high"] == F(3, 8)
assert revised["right", "high"] == F(1, 8)
```

**Revision and handoff.** First insert an interpolated column at ¼,
then move that same ID to ⅓. Normalize each coordinate between its
neighbors and multiply the two axis weights. Return only nonzero pairs.
An exact grid point selects one pose. Reject duplicate IDs per axis,
unordered or coincident stops and out-of-range coordinates. The caller
applies blink once after blending. Repeat with two paper creases and an
independent beacon on the folding map.

**Split calculation from repair.** Sharing the weight calculation may
earn its place for irregular spacing and inspection. An artist moving
the actual column still needs a roster of expected parts, correspondence
between drawings and a writer preserving the ear, fringe and note.
Removing [every target for one part](evidence.md#what-disappears-with-the-last-target)
defeats inference from surviving targets. Refuse repair without that
evidence. Keep the [D04 handoff](domain-ledger.md#d04) separate.

## Mesh pin

In [J11](jobs.md#j11-repair-a-dangling-token-after-a-redraw) a zipper
leans away from a stationary ring. [Blender's barycentric transform](https://docs.blender.org/api/main/mathutils.geometry.html#mathutils.geometry.barycentric_transform)
transfers a point between two triangles. The artist here needs only
the displacement of that contact in a common local space.

**Before** · In this triangle the contact has weights ¼, ¼ and ½.
Only the last corner moves.

```python
rest = {"a": (0, 0), "b": (12, 0), "c": (0, 12)}
posed = {**rest, "c": (-3, 8)}
dx, dy = (0.5 * (b - a) for a, b in zip(rest["c"], posed["c"]))
assert (dx, dy) == (-1.5, -2)
```

**After** · Keep vertex identity explicit through a redraw.

```python
contact = (3, 6)
offset = pin_offset(rest, posed, contact=contact)
assert offset == (-1.5, -2)
half = {**rest, "c": (-1.5, 10)}
assert pin_offset(rest, half, contact=contact) == (-0.75, -1)
```

**Revision and handoff.** Require three corresponding vertices, a
nondegenerate triangle in each pose and a contact inside or on the rest
triangle. Resolve weights there, transfer them to the posed triangle,
then subtract the rest contact. Reject unmatched vertices. When the
artist cannot identify which patch survived, ask for the contact again.
A matching set of names alone cannot verify a redraw.

**Keep the calculation small.** It earns reuse if different rigs supply
the correspondence. A moving follower also needs its existing anchor
motion subtracted in the same space. Preserve swing, offsets and shadow.
To pass the [repair test](sources.md#s10), a writer must replace the
recorded correction from its baseline and make a second repair a byte
no-op. Accumulating this vector twice would visibly break contact.
The calculation supplies no saved binding or recovery metadata.

## Text entrance cues

[After Effects text selectors](https://helpx.adobe.com/uk/after-effects/desktop/animating-text/text-animation/animating-text.html)
can animate opacity over a range of characters. In
[J04](jobs.md#j04-delay-one-beat-of-an-editable-title), two separately
editable words make the intended scope explicit. The editor replaces
NOTES with GUIDE and delays its fade by two frames.

**Before** · Keys are local frame and opacity pairs at 24 fps.

```python
copy = {"heading": "FIELD", "descriptor": "GUIDE"}
exit_keys = ((40, 1), (46, 0))
keys = {"heading": ((0, 0), (8, 1), *exit_keys),
        "descriptor": ((8, 0), (16, 1), *exit_keys)}
```

**After** · Pass any named starts, including irregular timings.

```python
starts = {"heading": 0, "descriptor": 6}
before = entrance_keys(starts, duration=8, exit=(40, 46))
starts["descriptor"] = 8
after = entrance_keys(starts, duration=8, exit=(40, 46))
assert after == keys and before["descriptor"][1] == (14, 1)
```

**Revision and handoff.** Return independent linear tracks. The writer
sets base opacity to zero so the word stays hidden before the first key
and after release. At frame 10 the
descriptor changes from ½ to ¼. Both roles reach ½ at frame 43. Reject
a nonpositive duration, negative start, reversed or empty exit, or a
fade crossing the exit. A start at 32 reaches full opacity exactly at
40. Emit that shared key once to preserve [strict key order](../../../ncf/spec/animation.md).

**Keep as a recipe.** [D11](contracts-01.md#d11) can supply uniform
starts but owns no opacity. For two roles explicit keys are persuasive.
Only extract this conversion after repeated collisions at the shared
exit. An [editable text](../../../ncf/spec/text.md) writer still has to
pair each role with its word, set its base opacity and save the tracks.
Reopen without the recipe and change the second spelling again.

## Caption pagination

[Remotion's caption pages](https://www.remotion.dev/docs/captions/create-tiktok-style-captions)
retain timed tokens and significant whitespace while grouping words by
time. Try a narrower editorial question. Can a reviewer move a break
without changing any token, including punctuation and leading spaces?

**Before** · These are already segmented words with stable IDs and
half-open local frame ranges. A pause separates the final two words.

```python
words = (("a", "Next", 0, 6), ("b", " stop,", 6, 12),
         ("c", " East", 12, 18), ("d", " Harbor.", 21, 30))
first = (words[:2], words[2:])
revised = (words[:3], words[3:])
```

**After** · Retain the reviewer's choice across an earlier insertion.

```python
pages = caption_pages(words, break_before=("d",))
assert tuple(p.tokens for p in pages) == revised
assert [(p.start, p.end) for p in pages] == [(0, 18), (21, 30)]
assert "".join(t[1] for p in pages for t in p.tokens) == "Next stop, East Harbor."
longer = (*words[:3], ("new", " Port", 18, 21), words[3])
assert caption_pages(longer, break_before=("d",))[1].tokens == (words[3],)
```

**Revision and handoff.** Each page spans its first start through its
last exclusive end. Interior pauses keep the page visible. The revised
break leaves frames 18–20 blank. A different brief might require a
continuous hold. Refuse duplicate word IDs, overlapping or empty spans,
unknown, repeated or first-word breaks. A spelling change keeps its ID.
A transcription that replaces IDs requires the editor to resolve lost
breaks. Deliver the original tokens and break IDs for further revision.

**Keep local** until review survives enough insertions to repay the
identity requirement. Two slices win for a fixed transcript. Pagination
does no transcription, word segmentation, line fitting or highlighting.
Those stages have different inputs and failure cases.

## Track matte

[After Effects track mattes](https://helpx.adobe.com/after-effects/using/track-mattes-and-traveling-mattes.html)
let another layer supply alpha or luminance. The station window should
reveal a replacement plate while its frame and captions stay untouched.

**Before** · For a plate already expressible as an NCF group and a
window drawn in its local coordinates, nest a shape in a mask. The
author supplies an unmasked group and the animated window shape.

```python
from copy import deepcopy
from xml.etree import ElementTree as ET

masked = deepcopy(plate_group)
mask = ET.SubElement(masked, "mask", type="alpha")
mask.append(deepcopy(window_shape))
```

**After** · Try two separately placed inputs on one canvas and clock.
This deliberately asks for a stronger relationship. A shorter call
would give no evidence that the required inputs are actually available.

```python
view = track_matte(plate, matte=window, channel="alpha")
replacement = track_matte(new_plate, matte=window, channel="alpha")
shaded = track_matte(new_plate, matte=window, channel="luminance")
```

**Revision and handoff.** Return an isolated composition description
retaining both inputs. Sample each at its own mapped time, align in
canvas space and apply coverage once to all premultiplied plate channels.
Outside the matte's placement coverage is zero. A missing input is an
error. The result draws no second copy of the matte. Keep the frame and
captions above it. Reject cycles and unsupported channel or space conversions.

Use [NCF coverage](../../../ncf/spec/graphics.md#mask-on-a-shape). An
opaque black-to-white ramp reveals everything in alpha mode. In luminance
mode black hides, white reveals and encoded sRGB gray 0.5 at alpha 0.5
gives 0.25 coverage. Compare the [native mask tests](../../engine/src/render/ncf/describe/walk.rs).

**Prefer the nested mask** for an owned shape. It travels with the file.
An independently editable layer used by several windows needs a persistent
reference, input visibility rules and renderer support for the two
placed pictures. Copying the shape into each mask loses shared edits.
Redirect that case to the format and renderer before offering a Python
shortcut. Keep a precomposed plate available when only pixels must travel.
