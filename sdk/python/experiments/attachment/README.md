# Rebind two painted points after a handoff

**Internal experiment · 15 December 2026 · [RFC #200](https://github.com/gridaco/nothing/issues/200).**
Use a common group or warp for motion the artwork shares. Use an explicit
SDK rebind when artists can redraw either surface independently. Keep
Level 1 unchanged. The experiment found no need for a live constraint.

The reader recognizes `urn:nothing:mesh-point:1`. For a saved binding
from an earlier trial, [convert a copy](../../../../runtime/format/migrations/ncf.md#private-scene-extensions)
before calling `bindings` or `rebind`.

A ticket has a hole over a harbor. Panning the map moves both together.
Folding the paper moves the harbor within its triangle. Flexing the ticket
moves the hole within a different triangle. A shared group leaves the two
points 55.57 local units apart. Copying just the harbor's displacement
still misses by 14.42. The author needs to specify **two** image points.

## Try it

Use a checkout containing the [Level 1 still-image reader](../../../../ncf/spec/still-images.md).
The numerical experiment uses the standard library and Nothing. The picture
comparison also uses the standalone preview, Pillow and Metal. From `runtime/`
on Apple Silicon macOS, after the [native setup](../../../../runtime/README.md#run-the-first-film)
and [preview setup](../../../../ncf/tools/ncf-preview/README.md#first-build),
choose a fresh output directory.

```sh
cargo build --locked --release --bin nothing --no-default-features
(cd ../ncf && cargo build --locked --release -p ncf-preview)
export PYTHONPATH="$PWD/../sdk/python/src:$PWD/../sdk/python"
export NOTHING_BIN="$PWD/target/release/nothing"
export NCF_PREVIEW_BIN="$PWD/../ncf/target/release/ncf-preview"
python3 -B -m unittest discover -s ../sdk/python/experiments/attachment -v
trial=../sdk/python/experiments/attachment
out=target/attachment-review
python3 -B "$trial/handoff.py" "$out"
# With Pillow 10.4 or later in the active Python environment
python3 -B "$trial/pictures.py" "$out"
```

Open `contact.png` and `preview.png` in the output directory. Each reader
uses its own hand-authored references. The unscaled frames, Nothing receipts,
`pictures.json`, `contact.json` and the per-scene registration and repair
diffs are alongside them. The two public inputs are the [triangle](triangle.py)
with the [existing 20 × 20 texture](../../../../ncf/conformance/painted-meshes/half.png)
and the [map and ticket](map_case.py) with original CC0 SVG artwork.
Both scripts include their reference drawings and hand-calculated targets.

## The experiment's API

Use a copy of the triangle's `start.nothing` and `half.png`. The following
example selects the two points in **original image pixels**.

```python
from nothing.editor import Project
from experiments.attachment._attachment import bind

scene = Project.open("start.nothing").scene("start.nothing")
preview = bind(scene, ("fabric", (3, 6)), ("charm", (1, 1)))
print(preview.diff())
preview.save(scene)
```

In a text editor, change the fabric's **lean target** from
`0,0 12,0 0,12` to `0,0 12,0 -3,8`. Leave the texture points alone.
Give the file and texture to another process.

```python
from nothing.editor import Project
from experiments.attachment._attachment import bindings, rebind

scene = Project.open("start.nothing").scene("start.nothing")
print(bindings(scene))
preview = rebind(scene, follower="charm")
print(preview.diff())
preview.save(scene)
unchanged = rebind(scene).save(scene)
assert unchanged is False
```

The [full handoff](handoff.py) also edits a key and adds a comment, moves
the vertex again, and repeats the no-op check. The first repair changes
these two values and the generated output checksum. The original
`morph-target` on the mesh stays exactly as the artist edited it.

```diff
-      <morph-target morph="lean" translate-x="0" translate-y="0"/>
+      <morph-target morph="lean" translate-x="-1.5" translate-y="-2"/>
```

## What the tool owns

- [Geometry](_pin_math.py) locates a unique triangle on each
  texture. Its barycentric weights stay fixed as the vertices move. Add
  each mesh's static `x,y` placement to its rest pin. The wrapper's base
  translation is host rest minus follower rest plus the chosen offset.
  For each control its **absolute** target is that base plus host
  displacement minus follower displacement. Count a translation already
  shared with the host once. Common parent motion cancels. This follows
  [mesh evaluation](../../../../ncf/spec/painted-meshes.md#evaluating-the-mesh)
  and [additive shape keys](../../../../ncf/spec/shape-keys.md#evaluating).
- [Registration](_attachment.py) wraps the follower in an
  [open group](../../../../ncf/spec/draw-order.md#scopes-and-members)
  at its original drawing position. To move a shadow with it, select an
  existing sibling group via `content="pin"` containing the follower and
  shadow. The wrapper has no opacity, clipping, order or timing. The
  artist keeps the content group's static nudge and independent controls.
  `offset=(dx, dy)` adds an explicit gap in parent units. Mesh placement
  itself is an input to contact and will be compensated on rebind.
- Namespaced attributes remember both IDs and pixel coordinates, content,
  offset, space, a signature of texture paths, texture points, triangles
  and shared group motion, and a checksum of selection and owned output.
  These detect accidental conflicts. They cannot authenticate edits or
  detect repainting an image at the same path. Reselect if the feature
  moves within the bitmap. Stripping metadata preserves playback and
  removes the ability to rebind. No external database or generator is read.
- [Source editing](_source.py) inserts the wrapper around the
  original bytes. On rebind it replaces only changed quoted values.
  Preview validates the complete candidate. Saving uses
  [Scene.write](../../src/nothing/editor.py) for validation, revision checks
  and atomic replacement. Save independent pending edits before previewing.
  An unchanged repair writes nothing.

## Boundaries

Use sibling meshes or a host beside a group directly containing the
follower. The trial supports static placement and additive points targets
at weight one. Fixed fitting controls require no reserved name. A shared
warp requires an explicit `before_warp=True` selection. This promises
contact in the input space of the warp only. An arbitrary nonlinear warp
maps the three vertices before the reader interpolates the painted point.
It can separate two previously coincident pins. Verify the mapped triangles
separately, as in the shared translation region in the handoff study.

| Change | Expected response |
| --- | --- |
| Redraw a target on either mesh, change key timing or add a note | Recompute from current drawings and preserve the artist's source |
| Pick outside a mesh, on two triangles, or on a degenerate texture mesh | Reject the pick and identify the mesh |
| Lose an owner, strip metadata, change texture topology or the set of controls | Stop and have the author review the selection. This trial has no automatic migration |
| Edit generated values, move a bound group to a different space, or add an unsupported transform | Stop without overwriting the change |
| Change the file or editor draft after preview | Discard the stale proposal, reopen and preview again |

Separate skins and warps, orientation, animated placement, in-betweens
and automatic re-selection are outside this experiment. It does not
prove every possible deformed triangle stays visible. Revisit the format
only with a concrete need for live evaluation and a reproducible failure
of the strongest ordinary encoding.

## Evidence

The [independent checker](contact.py) uses hand-derived vertex weights and
reads the saved artwork and translations. It has no SDK import. The run
used Python 3.12 for authoring, Pillow 10.4 for comparisons and the native
release binaries on Apple silicon. Geometry tolerance was 10⁻⁹
local units. Pixel comparisons required exact RGBA for both public cases.

| Test | Stale gap | After repair | After second edit and repair |
| --- | ---: | ---: | ---: |
| Triangle, 11 frames and 5 control values | 2.5 | 0 | 0 |
| Map, 21 frames and 25 fold/lift combinations | 55.569776 | 0 | 0 |

- **Triangle.** The weights are ¼, ¼, ½. At frames 0, 5 and 10 the
  required translations are (0, 0), (−0.75, −1) and (−1.5, −2).
  The second edit requires (+1, −1) at full lean.
- **Map.** The new fold contributes (−40, +16). The eyelet displacement
  contributes (−8, +12) to the correction. The second edit changes only
  the fold contribution to (−24, +8).
- **Independent receiving agent.** Given only the registered map scene
  and two textures, the agent identified both pins, chose a different
  crease, reshaped the ticket, advanced the lift onset from frame 10 to 7,
  added a comment and changed line wrapping. Its predicted translations
  (−23, +17) and (−8.5, +9.5) matched exactly. Only those pairs and the
  checksum changed. [Regression tests](test_attachment.py)
- **Pictures.** Seven versions × (6 triangle requests + 8 map requests)
  gave 98 samples per reader. The shared group matched the stale attachment.
  Both repairs matched their respective references. Removing metadata left
  pixels unchanged. The Nothing batch repeated and reversed seeks. The preview
  ran separate requests in the same order. Peak stale differences were
  9 triangle pixels and 13,839 map pixels in Nothing, 15 and 13,837 in preview.
- **Additional character check.** On a private copy of the [original
  handoff](https://github.com/gridaco/nothing/issues/200), the new helper
  preserved the slider, shadow and independent swing edit. The peak local
  error fell from 1.805555 at frame 156 over 240 frames and 2.407407 over
  64 additional poses to below 10⁻⁶ in both sets. Against the independently
  adjusted mesh reference, 42 strict Nothing requests across three versions
  produced exact agreement after repair. Fifteen standalone diagnostic
  requests across three versions gave at most 1/255 difference in a channel
  and seven changed pixels per repaired frame. These additional samples
  are outside the redistributable reproduction.
