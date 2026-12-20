# Two performances of one drawing

**[Level 1](../../../spec/performances.md#saved-performances).** A `performance`
child records how one copy of a shared character should move. Strict
readers predating this addition reject the child.

## Shot and source

At frame 68 in the [pair](arcade-pair.nothing), the left Arcade closes
her eyes and the right Arcade looks toward her. Both placements read
[the same portrait](../arcade.nothing) at exactly 68/24 seconds. To open
the left eyes, change just `1@68f` to `0@68f` on that placement. Neither
the underlying drawing nor any of its keys changes.

```xml
<sequence href="../arcade.nothing" begin="0f" dur="96f" source-start="0s">
  <performance inputs="blink=0@65f,1@68f,0@71f"/>
</sequence>
```

- A sequence referencing a `.nothing` scene accepts at most one direct
  `performance` child. The child is empty and requires a nonempty
  `inputs` attribute. Reject other unqualified attributes on the child.
  A placement alone leaves host metadata in the enclosing scene opaque.
  Each whitespace-separated parameter assignment follows the
  [recorded input grammar](../../../spec/parameters.md#the-host). A single
  value holds throughout. A track interpolates linearly and holds both
  endpoints outside the recorded interval. Overriding a whole channel
  means that preserving a previous blink requires including it in the take.
- Resolve a parameter ID against the immediate source. Require a bounded
  keyed morph. Reject duplicate, missing and spring-written controls,
  nonfinite values and unordered times. Check even a control currently
  replaced by a host. The placement identifies the error. N4 opens
  references on load. The preview resolves them when active.
- Sample the source's own clock and authored frame rate, including history
  before the in-point. A global host assignment wins for that ID, followed
  by the saved performance, then authored keys. Interpolate before clamping.
  Base binds the authored pose. A saved input stops at this reference.
  An unscoped host input retains its existing behavior across matching
  referenced parameters.
- A shot can itself be placed in another scene. [Nested](nested.nothing)
  uses that technique to replay [the pair](pair.nothing) after a cut.
  This shares the performance and its chosen source. A separate reusable
  take applicable to *different* drawings remains untested. The
  [action-delay case](../../../conformance/performances/02-pair.nothing)
  adds a six-frame delay to the right actor's step while both markers
  keep moving together.
- The SVG preview contains only the sampled picture. Keep the scene files
  to edit the controls or change timing. No new timeline index fields
  participate in this operation.

## Migrate the earlier trial

The earlier trial used `perform:inputs` on a sequence with the namespace
`urn:nothing:trial:performance`. Both pre-trial readers accepted those
scenes and silently played the source keys. Level 1 treats the
old attribute as opaque, regardless of prefix. Only convert files known
to use that namespace for this experiment.

From the repository root, list affected files, then apply the rewrite.

```sh
python3 ncf/rfcs/rig-primitives/performers/migrate.py shot.nothing
python3 ncf/rfcs/rig-primitives/performers/migrate.py --write shot.nothing
```

The [migration](migrate.py) moves each assignment list into a new child.
It keeps the namespace declaration, other attributes, comments and
relative references. A collision with an existing child stops the batch
before writing. A second pass leaves the files unchanged. Review the
diff and render the shot to check the referenced parameters and delays.

With the preview and N4 format reader at `8bfb682c`, the migrated pair
failed at `<performance>` under `<sequence>`. The diagnostic identifies
the unsupported element before either reader can use fallback motion.

## Independent checks

The small [actor](actor.nothing) moves an upper mark 24 units per cue.
The lower mark moves one unit per degree of spring swing. Two colored
squares show the parts selected by the cue.

At frame zero of the 48 fps pair both 24 fps sources are at frame 1.
The first cue jumped at simulation step 10. The second was 1 all along.
The upper marks both center at local x = 32. The lower ones center at
28 + 28.6478898 and 28. At frame 2 the first displacement is 19.4687037.
[Derivation of the impulse](../../../conformance/physics/01-step.expect)

At the first switch a four-step fade gives blue 0.25 opacity and caps red
at 0.8. Against white expect `#BFBFFF` and `#FF3333`. The held side has
solid blue and no red. In the nested shot these samples occur at frames
1 and 2. Frames 0 and 3 are white. The parent assignment to the matching
name `cue` must leave both grandchildren unchanged.

The [trial](trial.py) runs these checks on both painters, changes evaluation
order, tries an unbound copy and global overrides, and checks six invalid
assignments and nine structural errors. It also verifies both bounds and
that `cue=-2@0f,2@2f` gives zero at frame 1 before clamping.
On the full portrait the standalone preview reproduced each
independent control render pixel for pixel. Compared to the original,
9,693 pixels changed for the blink and 4,703 for gaze. N4's CPU painter
matched 84 two-by-two probe blocks per half against its own independent
renders. Changing one bun's horizontal origin from 132 to 148 moved it on
both copies. An ordinary two-part pose, earrings or bare ears, removed
both earrings on the right copy only.

## Arcade review shot

The [review generator](review.py) starts with the same portrait. The
source's `blink` originally closed both eyes. Split each affected mesh's
triangles at the gap between eyes and route the screen-right triangles
to a second parameter, `wink`. Both parameters inherit the original
blink keys. A fill clipped by the two bun meshes switches from transparent
to a coral tint at frame 48. The existing hair textures remain unchanged.

The 96-frame shot places this revised source twice at the same time.
Both copies blink at 38. At 68 the left copy winks and the right copy
looks over. Two probes per copy saw both buns switch from violet to
coral between 47 and 48. At 68 each half matched its standalone preview
pixel for pixel with `--set wink=1` or `--set look=-1` respectively.
Of 280 N4 CPU blocks per copy, the left matched exactly and the right
differed by at most one channel level. Against the undirected source,
the sampled wink changed only one eye and gaze changed both.

From `ncf/`, generate the review input files for the [native render](../review/native.sh).
The second command also regenerates the shot and checks it with both
readers. It assumes a release build of the native example.

```sh
python3 -B rfcs/rig-primitives/performers/review.py target/ratification/performers
python3 -B rfcs/rig-primitives/performers/trial.py --review --out target/ratification/performers --native ../runtime/target/release/examples/rig_cases
```

## Wren in-point control

[Wren with two in-points](wren-offset.nothing) is a control for the
[acting study](../acting/). At frame 206 one shot samples 206 and the
other 200. This also changes frame 26 into 20 for the second foot plant.
An in-point alone cannot delay just an arm while the rest of a scene keeps
its timing. Across those two frames N4 matched all 266 sampled
blocks per half against the corresponding separate renders.

Each preview comparison uses one half of a 1440 × 1080 pair and a
separately rendered 720 × 1080 source at the same source time. Count
any changed RGBA pixel. Peak is the largest absolute change in any
8-bit channel.

| Shot | Side | Source | Changed at `8bfb682c` | Peak | Changed in trial | Peak |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 26 | Left | 26 | 996 | 8 | 41 | 8 |
| 26 | Right | 20 | 1,983 | 12 | 261 | 9 |
| 206 | Left | 206 | 1,368 | 10 | 344 | 10 |
| 206 | Right | 200 | 1,165 | 6 | 26 | 6 |

The archived preview kept extra vector paint
outside each placed backdrop's viewport. The [current preview](../../../tools/ncf-preview/src/render/backdrop.rs)
retains it when a source filter can bring it back into view. In these
four trial samples, the entire standalone SVG occurs byte for byte in
the paired SVG. That locates the remaining difference in the final
rasterization of the enclosing SVG, after pose and source sampling.

The preview also changed how it isolates groups to prevent a shoe crop.
For the unmodified standalone Wren, comparing the archived and trial
renders at source frames 26, 20, 206 and 200 changed 211, 172, 191 and
224 pixels respectively. Peaks were 9, 1, 1 and 1. At each difference
the archived control has at least one RGB channel spanning 24 or more
levels in a five-by-five neighborhood.

The difference overlays mark contours, eyelids, shirt stripes and shoe
edges. For each changed trial pixel, at least one RGB channel spans
15 or more values in its five-by-five neighborhood in the independent
render. No visible change in pose, clipping or which parts overlap was
apparent in these samples. This comparison bounds the four samples
only.

## Reproduce

Prepare the [shared fixtures](../../../tools/ncf-preview/README.md#first-build)
and [native dependencies](../../../../runtime/docs/tests.md#character-and-rig-motion).
Use Python 3.9 or later and FFmpeg. Start in the repository root.

```sh
(cd ncf && cargo build --release --locked -p ncf-preview)
(cd runtime && cargo build --locked -p nothing-engine --no-default-features --example rig_cases)
python3 ncf/rfcs/rig-primitives/performers/trial.py
```

The script saves the Arcade frames in `ncf/target/performers/`. Use
`--small` to skip Arcade and `--offsets` to repeat the Wren in-point
comparison. Inspect `overlay-26.png` and `overlay-206.png` in that
directory. Green marks expand each RGB difference by two pixels for
visibility. The numerical check uses the original pixels. With
`--old-preview`, the same command repeats the archived measurements
and creates overlays prefixed with `old-`. Files prefixed with
`source-overlay-` compare the two standalone builds. For a Metal run rebuild the
native example with `--features skia-gpu` and pass `--metal`.

To repeat the compatibility check, pass `--old-preview PATH` and
`--old-validator PATH`. The latter takes one path and returns the result
of `n4_format::ncf::NcfDocument::open(path)?.validate()`. The check
requires both readers to accept the old attributes and reject the new
child. The migration checks also run without archived binaries.
