# Graphics authoring in libnothing

**M6B · Internal alpha review · 16 December 2026 · `0.9.9.dev11`**

[Try two films](../../../sdk/python/examples/README.md#raise-a-skyline) ·
[Installed guide](../../../sdk/python/README.md#pick-a-tool) ·
[Engineering decision](parity.md) · [Coverage](../../../sdk/python/parity/coverage.txt)

Keep the editable geometry, paint, brush and effect controls in
[Ring 1](../ring-1.md). The recipient can still change a corner, the
tip of a stroke or the order of operations in ordinary NCF. Keep
art direction, lettering, release timing and the choice of assets in
the script. These are trials of P01, P02 and P10. No new domain tool
or release commitment follows from the examples.

## Two edits to try first

In [Dawn](../../../sdk/python/examples/dawn.py), make one tower shorter.
With only a width track an author could rotate a horizontal bar or
multiply a group's vertical scale. The latter stretches the top corners
and the paint. The edit here is a change of height in the frame of
the original gradient. Registration keeps the foot on the skyline.

```python
bar = page.rect(at=(780, 590), width=62, height=16, anchor=(.5, 1),
                corners=(31, 31, 4, 4), fill=dusk)
rise = bar.height.linear([(21, 16), (33, 320)], fill="freeze")
rise.set_key(frame=33, value=180)
```

The earlier width call still works. When the same rectangle has both
tracks, a negative height identifies the owner, property and frame.
Retry on the same handle. The [handoff test](../../../sdk/python/parity/test_parity.py)
requires every other byte to survive. Check frames 20 and 48 of the
film. Only the latter should show the revision.

In [Pop](../../../sdk/python/examples/pop.py), increase the number of
sparkles without moving the can. A script could distribute path copies
itself. It would have to choose distances, handle the two ends, carry
random variation with each moving copy and repeat those choices after a
curve edit. A single stroke already carries this relationship in NCF.

```python
ink = trail.stroke(art.CREAM, width=35, end=0)
stars = ink.brush("./spark.svg", type="scatter", spacing=48,
                  seed=18, size_variation=.62)
ink.end.linear([(18, 0), (42, 1)], fill="freeze")
stars.phase.linear([(0, -120), (120, 240)])
```

At 95 units between marks, the same frame shows fewer stars. The
change from 95 to 48 alters just the spacing attribute in the saved
shot. Frames 0 and 82 match with either spacing. Frame 48 differs.
The film and thumbnail both place the same shot. An earlier cover
wrapped a direct timeline drawing in an extra sequence. That added
one compositing step and changed 89 of 1,166,400 pixels on the test
machine. Equal placement depth gave identical frames without a tolerance.

## Interface decisions

The following comparisons apply the [six questions](design.md#six-decisions-for-every-proposal).
Keep each operation in the private build while the named revision and
independent checks survive. Reopen the design if an ordinary author
must recreate the whole drawing, edit XML or reach into a private handle
to make the stated revision.

| Job and fallback | Smallest useful operation and owner | Name, use and neighboring calls |
| --- | --- | --- |
| Grow a bar or cut a crescent. A path outline would lose dimensions or operands. | P01 owns the local primitive and P02 its keys. NCF determines registration, corner inheritance, winding and Boolean order. | Keep `rect` and add `height` beside `width`. Use `at` for placement, `anchor` and `offset` for the contour. Apply `transform` to the result. Add operand shapes to `boolean` and check arity at freeze. |
| Change a wave or a polygon. A stack of precomputed pictures loses the editable contour. | Keep the path's authored SVG spelling and ordered point lists. The reader evaluates interpolated geometry. | `path.d` and `polygon.points` name the existing values. Reject incompatible linear edits. Allow a held switch. Preserve earlier `polyline` and vertex use. |
| Move one highlight on a can. Stripes or several duplicate shapes force the author to keep outlines synchronized. | P01 owns each application of a reusable paint. The renderer fits local images and samples ordered stops. | Keep `fill="white"`. Accept a paint or ordered stack in the same place. Edit `body.paints[1]` or its stops. A layer edit stays on that use. An image file replacement reaches every reference. |
| Draw a reveal, then reuse the stroke as a row of marks. A path stamp helper would duplicate native fitting and sampling. | One brush on the stroke. Python validates local combinations. NCF assigns the width profile to the stroke, and spacing, slice and phase to the brush. Nothing loads SVG or PNG ink. | Keep `stroke(...)` and call `brush(...)` on its result. Type takes hold keys. To switch into scatter supply spacing up front and omit the profile. Keep trim and width on the original stroke. |
| Frost glass or lift a label. A shifted duplicate silhouette cannot sample earlier layers. | P10 separates backdrop, geometry shadow and ordered source filters. Nothing owns their rendering and isolation. | `backdrop_blur` reads what is behind. `box_shadow` belongs to a rectangle. `blur`, `inner_shadow` and `drop_shadow` act in call order and return independent handles. Repeated shadows must stay addressable. |

One fresh author used only the installed description, signatures and
help to draw a jellyfish with five ribbon strokes, a path change, a
blink and a moving stop. The first construction passed the reader.
An offset of 1.4 at frame 20 identified `stop.offset`, the frame and
the allowed interval. The failed edit preserved the frozen bytes. A
retry at 0.78 succeeded. The guide now supplies a copyable SVG tip.
The existing stroke keyword `color` accepts a stack, which surprised
that author. Keep its spelling for compatibility and revisit it with
more independent scripts. One trial gives limited naming evidence.

## What to generate

The first repeated cost was recording the same finite set in the format,
a Python annotation and a validator. [Generate the selected literal types](../../../sdk/python/parity/choices.py)
from **resolved owner and field** pairs. Shape and group share their
blend choices. A sequence has a narrower set despite the same WebIDL
type. A divergence in a shared alias stops generation. Type hints and
validation read the same Python values. A clean wheel includes those
types and `py.typed`. Node and the format checkout stay on the contributor
side.

A small typed descriptor covers repeated scalar geometry properties.
A single generic setter would also have to know when a corner inherits,
when a contour can wrap, when a type change needs spacing, where a
profile lives and when an edit must leave a previous track intact.
Keep those decisions and the public signatures explicit. The
[coverage procedure](../../../sdk/python/parity/README.md) separates
refreshing named choices from reviewing new structural evidence.

## Evidence and limits

| Structural observations | Before | This trial |
| --- | ---: | ---: |
| Level 1 elements | 22/50 | 36/50 |
| Child relationships | 40/141 | 74/141 |
| Fields | 71/226 | 140/226 |
| Named choices | 16/70 | 51/70 |
| Animation targets | 33/151 | 110/151 |
| Morph targets | 0/109 | 0/109 |
| Level 2 fields, choices and targets | 0/10, 0/6, 0/10 | 10/10, 6/6, 10/10 |

Every field, named choice and keyable property on the 20
[graphics elements in scope](../../../sdk/python/parity/test_parity.py)
has an example. Automatic output counts. Image fit and gradient units
have only one defined value each, so their held tracks exercise
serialization alone. Keep independent comparisons even for a full row.

- The installed wheel passed 230 checks on each of Python 3.11 through
  3.15 on macOS. These included 128 SDK tests, 21 parity tests and 34
  native film tests. A first run on 3.11 hid an invalid paint behind
  an XML sequence error. Validating the full stack before attaching it
  preserved the diagnostic. The portable workflow now exercises that
  interpreter. Pyright checked the SDK, the 18 guide programs and the
  graphics consumers. The four example projects reproduced byte for
  byte from a clean offline installation.
- [Ten native comparisons](../../../sdk/python/parity/test_pictures.py)
  exercise registration, gradient and solid layers, JPEG placement,
  backdrop and source isolation, a held brush switch, seeded scatter,
  tonal width profiles, a closed lap and progressive tip reveal. The
  authoring calls and the format inputs are independent. Both pass
  through the same Nothing renderer. Matching samples establish equivalence
  on these cases only.
- Nothing accepts the [diamond](../../../sdk/python/parity/graphics.py)
  document at check time and rejects the ramp at render time.
  Use inside or outside alignment only on one simple closed contour.
  A compound outline with outside alignment also passed the reader
  and failed at render. Asset references need the original files beside
  the saved drawing. Standalone `nothing.render` has no resource root.
- Time units, interpolation options, text metrics and inherited span
  properties, attachment controls, clipping and direct masks remain
  work for M6C. Group and sequence backdrop blur depend on an explicit
  mask. M6D covers rigs, morphs, mesh deformation and their relationships.
  Keep existing-file revision, evaluation and host behavior separate
  from coverage of new drawings.
