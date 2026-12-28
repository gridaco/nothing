# Rigging and morphing in libnothing

**M6D · Internal alpha review · 16 December 2026 · `0.9.9.dev13`**

[Try both films](../../../sdk/python/examples/README.md#turn-a-blink-into-a-wink) ·
[Installed guide](../../../sdk/python/README.md#turn-and-blink-independently-experimental) ·
[Receiving existing rigs](rig-trial.md) · [Audit](../../../sdk/python/parity/README.md)

Keep rig construction, weight tracks and deformation relationships in
[Ring 1](../ring-1.md). The file records which parts move together.
The author decides what a smile looks like. The reader resolves the pose
at an instant, including any motion since the last spring reset.

## The next edit

**Turn a blink into a wink.** [Peach](../../../sdk/python/examples/peach.py)
is a four-second reaction sticker. The first blink closes both eyes.
The second expression squeezes them, widens the smile and raises a heart.
With separate keys on each eye, a retake has to distinguish which keys
belong to which expression. Here the retake drops one eye's relationship
to the second control. Its ordinary blink and both weight tracks survive.

```python
eye.ry.target(blink, 5)
if side == 1 or not wink:
    eye.ry.target(squeeze, 5)
    eye.rx.target(squeeze, 21)
```

The output loses a single target with two attributes. Try a different
height at half turn. A target sets an absolute value on the curve, with
the base at weight zero. Negative weights extrapolate. An early version
of Peach used a negative weight at rest and dropped below its shadow.
A range of zero to one fits the two intended endpoints.

**Land more softly.** In [First Visitor](../../../sdk/python/examples/visit.py),
change the height of one landing. The goal gets three revised keys, at
66, 76 and 96. The [stem, cheek and mouth](../../../sdk/python/examples/_visit_art.py)
respond to the angle of the solved joint. The eyelids switch on their
own cue. This separates two plausible directions, a smaller smile from
a gentler bend and a different time to close the eyes.

```python
plant.ik((root, stem), tip=(540, 420), target=flower, bend="ccw")
bend = plant.morph("bend")
bend.drive_angle(root, stem, [(0, 0), (47, 0), (80, 1)])
mouth.d.target(bend, "M-44 44 Q-3 56 44 44 Q0 143 -44 44Z")
```

A quadratic stem has three weighted points, including the handle. The
first attempt parented the leaves to individual bones. As the curve
bent, the leaves drifted from the stalk. Attaching them to the skinned
contour with `along` and automatic orientation keeps the join intact.
The pupils aim at the visitor. A spring carries the petals past the
flower's first stop. A one-frame cover samples the same shot at frame 74.

## Interface decisions

The [six decisions](design.md#six-decisions-for-every-proposal) apply to
each operation. Keep these controls experimental. Reopen a decision if
an ordinary retake forces an author to edit XML, calculate sampled world
transforms or rebuild an unrelated part of the scene.

| Job and fallback | Smallest useful promise and owner | Call and effect on earlier work |
| --- | --- | --- |
| Time several changes together. Duplicated property tracks drift on a retake. | A group declares a weight. Each affected property owns its absolute target values. The reader adds contributions. | Use `group.morph`, `weight.linear` and `property.target`. Keep `set_key` for timing values and the returned target's `set` for a pose value. A property can have keys or targets. Colors and held values keep their earlier APIs. |
| Bend a path, sleeve or textured grid. Regenerating every point per frame loses the binding. | A skin binds rows of weights to named groups. A warp deforms meshes together. The renderer evaluates the rest pose and current maps. | Use `skin(*bones, weights=...)`, then `rebind` on that binding. Keep `mesh` for triangle connectivity. `warp` counts cells and accepts explicit control points. Shape handles and mesh handles share the binding operation. |
| Reach a prop and follow it. Precomputed angles break when the goal moves. | Named groups supply pivots. The chain owner declares IK. Receivers declare aim or follow. Nothing solves at sample time. | Use `ik((a, b), tip=..., target=..., bend=...)`, `aim` and `follow`. Each returns a keyable `mix`. Existing rotation keys supply the underlying pose. Locators still follow geometry. |
| Keep volume at a sharp bend. Extra hand-timed corrections miss an IK retake. | A morph can read a joint angle or another weight through a curve, or combine inputs by product or minimum. Keep these sources exclusive and acyclic. | `drive_angle`, `drive_weight` and `combine` name what supplies the weight. Use `pose` with linked groups and a fade for drawing replacement. Change the part list or fade without rewriting keys. |
| Settle a moving part. A Python simulation would require identical history on every seek. | Bone springs turn a chain. Morph springs write weights from weighted inputs. Nothing owns the integration and restart rules. | Choose `spring` or `morph_spring` by output. Keep existing property targets on the artwork. Supply scalar or per-link settings and frame or second resets. |
| Direct two copies differently. Copying a drawing forks future artwork fixes. | A bounded morph exposes a parameter. Referenced placements carry independent constant or timed inputs alongside action delays. | Add `parameter` beside `delay`. Checked shots validate names and times. External `.nothing` references defer source-dependent checks to Nothing. Clearing one assignment preserves its neighbors. |

## Evidence

- [Reader comparisons](../../../sdk/python/parity/test_pictures.py) now
  reconstruct 27 format cases from public calls. The ten new cases cover
  in-betweens, a skinned elbow, a corrective after IK, skinning inside a
  warp, both spring outputs, pose fades, combined weights, helpers and a
  placed performance. Independent [file tests](../../../sdk/python/parity/test_parity.py)
  revise one in-between and one mesh binding. An invalid revision preserves
  the earlier bytes. The [film tests](../../../sdk/python/examples/test_native.py)
  compare shuffled seeks and both covers.
- [Wren](../../examples/wren/README.md) received a saved quarter-second
  delay through a placement. Both waves changed at frames 94 and 210.
  Frame 26, the foot plant, stayed identical. The original drawing stayed
  byte-identical. To delay only the second play, edit that play at its
  source. The [earlier studies](../../../sdk/python/experiments/rig/README.md)
  also replayed successfully with Nothing and the standalone previewer. Renaming
  Wren's knee control and its 21 targets preserved 30 requested pictures
  in each reader. Disabling the corrective changed frame 18. The pose grid
  and mesh repair still need the receiving artist's registration evidence.
- A fresh author working from the installed guide and signatures made
  two carp windsocks using SVG textures and independent warp grids. The
  first guesses were `scene.mesh`, `scene.warp` and `scene.parameter`.
  The first two worked. The guide now points to a bounded `group.morph`
  for exposure and `placement.parameter` for direction. A 33-point
  revision of a 34-point stop failed without changing the drawing. Retrying
  with the complete grid worked. A separate runtime inspection exposed
  unresolved type names on rig handles. The signatures now resolve with
  `typing.get_type_hints`. Keep testing these names with fresh authors.
- The installed wheel passed 337 checks on each Python from 3.11 through
  3.15 on macOS. This includes 204 SDK tests, 44 parity tests and 38 native
  film tests. The 30 installed guide programs ran and passed Pyright.
  A clean offline installation reproduced five editable project folders
  and the side-by-side composition byte for byte. All six silent exports
  completed with no diagnostics on Apple silicon.

## What the counts prove

| Resolved inventory | M6C | M6D |
| --- | ---: | ---: |
| Level 1 elements | 38/50 | 50/50 |
| Child relationships | 91/141 | 141/141 |
| Fields | 178/226 | 226/226 |
| Named choices | 63/70 | 70/70 |
| Animation targets | 146/151 | 151/151 |
| Morph targets | 0/109 | 109/109 |
| Level 2 fields, choices and targets | 10/10, 6/6, 10/10 | 10/10, 6/6, 10/10 |

The [ledger](../../../sdk/python/parity/coverage.txt) has a public example
for each of 773 structural rows. The gate now compares observed and
resolved sets directly. It has no rig exceptions. The [rig examples](../../../sdk/python/parity/rig.py)
exercise the operations independently of the producer. Changes to the
format still require a reviewed diff and a corresponding example.

A single attribute can encode several operations. M6C already emitted
`performance.inputs` through an action delay. It lacked saved parameter
values and tracks. The [dedicated tests](../../../sdk/python/tests/test_performance.py)
exercise those alternatives. Automatic fields, grammar combinations,
sample validity, trial spatial features and renderer support need their
own evidence.

## Limits

- Add the endpoint at weight one before adding an in-between. A drive
  or combine is defined once. Rebuild that part of the script to change
  its curve. The SDK authors new drawings. Existing file revisions remain
  with the [editor contract](../ring-1.md#p12).
- The native reader checks resources, external controls, evaluated
  transforms and sample-dependent failures. The [M6C audio limit](timing-composition.md#evidence-and-limits)
  and [graphics limits](graphics.md#evidence-and-limits) still apply.
- The first bee used a nine-stop linear gradient. It passed the reader
  but the local Metal build failed shader validation on a storage pointer
  and crashed. The delivered bee uses curved masked strokes. The renderer
  issue remains open. The trial establishes no general stop-count limit.
- A direct drawing and a nested placement at the same time differed by
  at most one 8-bit channel unit on this device. Comparing the shot and
  its cover through the same placement path gave byte-identical pictures.
