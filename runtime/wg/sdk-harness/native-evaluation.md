# Two angles from the same drawing

**M10C · 17 December 2026 · Private libnothing 0.9.9.dev20**
· [Run Night Line](../../../sdk/python/experiments/swing_pair/README.md)
· [Brief](comparison-briefs.md#two-readings-from-one-drawing)
· [Earlier single cut](runtime.md#the-cold-cut)

**Keep the narrow native measurement in trial.** Python can tell us
*when* each strap is sampled. The shared NCF evaluator can tell us
*how far it has swung*, including a strap hidden behind the other
drawing. One prepared source answered both uses. Preserve each
occurrence in the reply even when their source times coincide.

In [Night Line](../../../sdk/python/experiments/swing_pair/night_line.py)
the left strap has almost settled when the right one swings out.
The second shot removes the jolt before both cuts. Both hang straight.
The film bakes the measured numbers onto new artwork and slows the
action for review. The measurements and pixel comparisons below use
the original clocks.

## What an outside author could recover

An independent coding agent on the same Mac predicted all six source
frames for requests 0, 7, 0 before receiving the drawing. Its first
import used the distribution name. Installed metadata led to `nothing`.
Its timeline matched [both indexes](../../../sdk/python/experiments/swing_pair/cases.py)
byte for byte. The agent used the public wheel and `nothing inspect`.

```python
from nothing.timeline import Timeline

film = Timeline(200, 100, fps=24)
left = film.place("swing.nothing", start=0, duration=25, source_start=24)
right = film.place("swing.nothing", track="V2", start=0, duration=25, source_start=4)
times = [use.source_time(0).value for use in (left, right)]  # 1 s and 1/6 s
```

The withheld change set the support's initial x to 24, matching every
later key. The agent predicted both bobs would rest. The installed
controls reported no actions or parameters. Inspection still found
both uses, including `V1:swing.nothing@0`, but returned the same
structure for both edits. A frame option was rejected. `Source.request`
would require the author to supply the evaluator. The agent correctly
left both readings unknown. Both handles rejected frame 25. The invalid
batch 0, 25, 0 invoked no Python callback.

## Which angle

Both placements span [0,25) at 24 fps. The
[original support](../../../ncf/conformance/springs/01-step.nothing)
moves right at source frame 1. The current x is 24 for every requested
frame of both cuts. Read `bob.rotate` in **clockwise degrees relative
to the parent, after the spring**. The authored rotation is zero.

| Film frame in request order | V1 source | V1 after spring | V2 source | V2 after spring |
| --- | --- | ---: | --- | ---: |
| 0 | 24 at 1 s | +2.290115° | 4 at 1/6 s | −4.345983° |
| 7 | 31 at 31/24 s | −1.229165° | 11 at 11/24 s | +6.358937° |
| 0 again | 24 at 1 s | +2.290115° | 4 at 1/6 s | −4.345983° |
| 24 | 48 at 2 s | +0.159728° | 28 at 7/6 s | −0.024450° |

Changing only frame zero to 24 gave 0° throughout. Changing it to 48
reversed every turn. Swapping the trims exchanged the readings. When
both trims were 4, the readings matched and retained separate addresses.
V1 at film frame 0 and V2 at 20 also share one source instant.

The unrotated support hides a possible stage error. A second control
rotated the parent +30° and the bob −30°. At V1's cut, the written
local angle was −30°, the evaluated local angle was −27.709885° and
the two rotations together gave +2.290115°. The requested answer is
the middle one. Keep this distinction in [P08](../ring-1.md#p08).

## What the evaluator reused

The [reader](../../../sdk/python/experiments/swing_pair/main.rs) captures
the index and drawing once from a stable two-file directory. It tags
the batch with a digest of both inputs. Each reading preserves the
project frame, occurrence, exact source instant and both stages.
A retained [motion sample](../../../ncf/shared/motion/README.md#reuse-during-sampling)
can share the accumulated spring states because both rows use the
same drawing, clock and host inputs. This comparison has no per-use
overrides or nested time maps.

For both revisions the [independent calculation](../../../sdk/python/experiments/swing_pair/verify.py)
advanced the [specified recurrence](../../../ncf/spec/springs.md)
at 240 steps per second. It checked the nine published angles and all
49 uninterrupted source frames to within 0.000001°. All 25 film frames in
each direction and the scrambled requests below matched fresh native
readings exactly. The swapped trims and opposite impulse passed the
same checks.

[Counting calls](../../../sdk/python/experiments/swing_pair/measure.py)
to `spring::advance` in a disposable build produced the following
counts on **each** revision. The independent counter control made
250 calls. Each prefix started in a fresh process. The three modes
returned byte-identical answers.

| Requested film frames | One sample for both | One per placement | Fresh per reading |
| --- | ---: | ---: | ---: |
| 0 | 240 | 280 | 280 |
| 0, 7 | 310 | 420 | 700 |
| 0, 7, 0 | 310 | 420 | 980 |
| 0, 7, 0, 24, 4, 1, 20, 0 | 480 | 760 | 3,360 |
| 0 through 24 | 480 | 760 | 13,000 |

After the first visit to source 48, the remaining four requests
needed no further integration. Seeking still reads values and returns
both answers. These counts say nothing about elapsed time, memory,
paint work or persistence across captures.

## When to discard a result

- **New bytes at the same path.** [Two live readers](../../../sdk/python/experiments/swing_pair/tests.rs)
  kept their own answers across replacement. The original reader could
  still visit a previously unseen frame after the revision. A failed
  parse left it usable. Changing just the index changed the capture
  identity too. Hosts decide which revision to display. The private
  digest identifies content within this trial. It cannot arbitrate
  edits, concurrent file writes or an A → B → A approval sequence.
- **Unavailable history.** A [collapsed transform](../../../ncf/conformance/springs/14-sample-refusals.nothing)
  at step 20 made the later reading fail even though the transform
  had recovered. A source reset at frame 3 restored both readings.
  Moving only V2's head to 2 then failed on V2 at source 2, step 20.
  The reader reported the occurrence, source time and upstream failure
  and returned no partial pair. A missing bone also failed explicitly.
- **Different pictures.** [Strict Metal renders](../../../sdk/python/experiments/swing_pair/pictures.py)
  checked 286 frames on Apple silicon. Isolating each layer matched
  its uninterrupted RGBA frames. Removing the impulse changed 231 pixels
  at the cut on V1 and 356 on V2. The full composite matched opaque V2.
  In three editor sessions, 54 renders matched the expected 64 pixels
  per render across step → malformed → rest → step. Of those, 33 reused
  a composite. A hit at parked frame 0 after reload already held the
  **new** picture. Previously visited frames 24 and 1 missed on each
  new revision. Malformed input preserved the old warm 0 and unseen 20.
  This self-contained drawing does not exercise the [linked movie
  failure](producer-handoff.md#after-a-rejected-reload).

## Six decisions

| Question | M10C recommendation |
| --- | --- |
| Without it | Use placement times and render isolated rows for a visual check. Exact turns still require native motion access. The recurrence is specific to this fixture. |
| Ship it | Keep [D30](domain-ledger.md#d30) in trial. A second production needing numeric rig output should identify its target and stage. If a rendered check suffices, leave the probe private. |
| Owner | Python chooses the edit and consumes numbers. The native evaluator owns history and solved values. The host accepts a revision. |
| Name | The recipient asked for the bob's signed local rotation relative to its support. “Rotation” alone also describes the written key or the final world angle. Keep the stage explicit. |
| Use | Ask in film order with the occurrence and one capture. Preserve duplicates, exact times, units and failures. A cache hit alone cannot prove a result current. |
| Neighbours | Keep authored sampling, solved motion and rendered pixels distinct. Reuse existing motion state. No evidence here requires a new Python simulation, general query language, transport, saved checkpoint or persistent cache. |

For M11, try two instances with different effective performance inputs
at the same source instant before generalizing sharing. Keep each
result tied to its occurrence even when the underlying evaluation can
be shared.
