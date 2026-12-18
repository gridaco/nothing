# The first two scripts

**Historical design exercise.** The [new study](sdk-harness/study.md)
retains the experimental observations here. All API choices are open.

**Design review and local experiments, 15 December 2026.** These results
inform [scripted sources](rfcs/0015-scripted-sources.md) and
[programmable rendering](rfcs/0016-programmable-rendering.md). The
[precedent survey](research/video-editor/scripted-graphics-precedents.md)
links to the upstream systems. The sketches below illustrate the proposed
experience. Only the explicitly marked current operations exist today.

## Recommendation

**Develop the Python SDK next.** Use a script-owned graph to build a
scene and a revision-scoped document API to repair one. Make a linked
source publish a normal scene or movie that the editor can play with
the producing tool closed.

| Criterion | Authoring and linked shots | Rendering and shaders |
| --- | --- | --- |
| First useful change | An artist can create a rig, hand it off and keep editing. A director can replace a placeholder without recutting. | An artist can author a finish inside the scene's paint order. |
| Evidence already available | Two grid subjects, an existing patcher and the timed media trial below | Private WGSL effects, existing NCF blend and filter cases and a proposed painter migration |
| Main uncertainty | What remains editable after regeneration and how to detect conflicts | Keeping coverage, coordinates, colors and cost correct as work crosses the painter boundary |
| Cost of a wrong commitment | A public API that loses edits or duplicates the timing model | A saved shader contract that depends on today's renderer or changes old pictures |

Split the extension milestone in [RFC 0005](rfcs/0005-video-editor-v1.md).
The source half can stand on its own. Define the shader test pictures
in parallel. Start the renderer migration earlier if an isolated owner
cannot reach a user filter at acceptable cost, or if the next production
needs live procedural paint inside editable shapes. A generator that
renders the whole shot cannot deliver that edit.

## Sketch A — build and hand off

**Illustrative Python, unimplemented.** The target distribution is
`libnothing`, imported as `nothing`. The script author works with
ordinary object references. A local cue animates a number. A second
property follows it. A component builds two independent drawings.

```python
import nothing

def eye(scene, key, x, blink):
    lid = scene.ellipse(key=key, center=(x, 60), radii=(12, 8))
    lid.scale_y = 1 - 0.95 * blink
    return lid

scene = nothing.Scene(size=(240, 120), fps=24)
blink = scene.control("blink", default=0, bounds=(0, 1))
left = eye(scene, "left", 80, blink)
right = eye(scene, "right", 160, blink)
right.rotate = 6
scene.cue("beat", frame=12)
scene.tween(blink, at="beat", frames=2, start=0, end=1)
scene.tween(blink, at="beat+2f", frames=3, start=1, end=0)
draft = scene.to_ncf(editable=True)
```

The two lids should have different editable owners. At frame 14 they
share a blink of 1 and a vertical scale of 0.05. Only the right lid
rotates. In the motion draft this affine relationship can be expressed
by animating one morph weight with a scale target on each owner. The
serializer can preserve the relationship exactly. Python's function,
variable names and cue syntax need no runtime representation. A more
general callback may require sampled keys or media. The author chooses
whether to accept that loss.

This combines the object references of Manim, computed properties of
Motion Canvas and local sequencing of GSAP. A drawing function in the
style of p5.js can equally well construct a fresh scene from an exact sample.
Do not derive film time from calls to that function. Two seeks can ask
for the same frame twice, or the host can satisfy both from cache.

### What should a property read return?

The [Blender experiment and comparative study](research/video-editor/scene-authoring-models.md)
suggest a sharper test than choosing between a mutable and an immutable
API. A label moves and changes width. One connector should follow its
right edge. A pin should stay where that edge was at frame 8. The label,
connector and pin share scene coordinates. In proposed Python these two
assignments should look different.

```python
edge = label.anchor("right", space=scene)
connector.end = edge
pin.center = scene.sample(frame=8).point(edge)
```

The first assignment retains the relationship. The second captures a
point. At frame 8 the two positions coincide. At frame 20 only the
connector should have moved. Scrubbing back to frame 8 must leave the
draft unchanged. This is a test of the authoring model. Where native
NCF cannot preserve a live relationship, the export must say so.

Then insert a second label before the first. A keyed adjustment should
follow its owner through the reorder. Hide that owner for a frame and
bring it back. Its adjustment should survive. Removing the owner from
the recipe altogether should surface an unresolved adjustment. This
separates the dependency graph, current picture and set of editable owners.

### What failed on the second edit

Replayed the source-only handoff in [PR #197](https://github.com/gridaco/nothing/pull/197)
at `b82a0af3` with Python 3.13.11. The experiment for
[#198](https://github.com/gridaco/nothing/issues/198) already contains
a three-by-three head turn and a map with two creases. The head describes
the appearance of turning through 2D drawings. It makes no claim about
recovering a skull or rotating geometry in 3D.

The study inserted a fourth column at ¼. Its second author changed a
fringe point on the head and a shadow point on the map, leaving a comment
in each. The replay uses the recorded edits. It was not a new user test.

| Move that column to ⅓ | Arcade | Folding map |
| --- | --- | --- |
| Reopen ordinary generated NCF with the study's remapped axes | 4 owners, 48 drawings | 3 owners, 36 drawings |
| Patch the index mapping in the received file | 1 number changed, artist edit and note retained | 1 number changed, artist edit and note retained |
| Rebuild from the original recipe with the same column key and drawings | Artist edit and note missing | Artist edit and note missing |
| Apply the recorded artist edit explicitly to that rebuild | Byte-identical to patched file | Byte-identical to patched file |

The last two rows are an additional comparison. The recipe knew which
column moved. It had never seen the second artist's correction. A digest
of the last published source detected both divergences. Checking only
for concurrent writes since opening the file would miss them.

The study also refuses ambiguous or incomplete structures. Its scripts
are prototypes outside the Python package. No new pixel comparison of
the two rigs was run here. The next useful change is to carry this
edit through the SDK and native validation, including the refusal cases.

## Sketch B — supply a shot

**Illustrative Python, unimplemented.** A producer can ignore the scene
builder entirely. This example supplies a constant-rate range in one
job. The adapter maps source times to required files, checks for holes
and preserves the actual presentation intervals when it packages them.

```python
from math import floor

def evaluate(request):
    samples = request.source_times          # exact seconds
    numbers = [1001 + floor(t * 30) for t in samples]
    return render_take(request, required_frames=sorted(set(numbers)))
```

The sample list specifies demand. A range renderer may include extra
frames for handles, simulation or encoding. A sparse request must never
collapse gaps in the source clock. The formula above assumes zero origin
in time, first file 1001 and a constant rate of 30 fps. It does not
select frames from variable-rate media.

### Current operation tested

Blender 5.3 rendered ten silent test pictures numbered 1001–1010.
FFmpeg 9.0.1 encoded 160 × 96 H.264 video at 30 fps. The host was an
Apple M4 Pro on macOS 26.6. The working checkout was `a2757198`.
These tests used existing local N4 binaries without rebuilding them.

The [two placements](rfcs/0015-scripted-sources.md#the-timed-source-contract)
reference a `shot.nothing` containing a single sequence beginning at
zero with duration `1/3s` and source start `0s`. The first take was a
flat-color NCF slate. This test uses the existing alpha's `n4` import.
For the [current package](../../sdk/README.md), change the import to
`from nothing.editor import Project`.

```python
from n4 import Project

shot = Project.open("film").scene("shot.nothing")
shot.set_attribute([0], "href", "takes/C.mp4")
shot.validate()
shot.write()
```

- The native reader refused a missing movie and a movie with an unsupported
  combination of transfer and matrix tags. The slate remained intact.
  An explicitly tagged limited-range BT.709 candidate passed. This checked
  profile admission and timing only. Color fidelity was not measured.
- Only the reference changed. The timeline remained byte-identical.
  Reopening and saving again made no change. A stale writer was refused.
- With Blender closed, the debug CLI rendered ten direct 30 fps reference
  pictures, then the 24 fps cut in order and in a separate seek run on
  Metal. All ten direct PNGs were distinct. The 12 timeline PNGs matched
  direct indices **0, 1, 2, 3, 5, 6, 2, 3, 5, 6, 7, 8** byte for byte.
  Requests **11, 2, 6, 0, 5, 9, 2** all matched their forward counterparts.
  The reference is the same encoded movie sampled directly by N4.

This verifies placement mapping and offline seeking for one movie.
It does not demonstrate a generator cache, interruption recovery, a live
Blender connection, export during refresh or an NCF shader interface.

## Where to draw the Python boundary

On the same machine, using the release CLI and Python 3.13.11, change
32 rectangle widths from 10 to 14. Exclude initial project open and disk
writes. Warm up each method once, then alternate which runs first over
seven pairs. Require identical final source bytes.

| Current operation | Native invocations | Median elapsed |
| --- | ---: | ---: |
| 32 calls to `set_attribute`, then `validate` | 33 | 547.56 ms |
| Construct the complete candidate from known inputs, set `source`, then `validate` | 1 | 17.76 ms |

The second case owns every byte. It cannot replace the first when
editing someone else's scene. The difference includes repeated process
startup, parsing, patching and validation. No binding or persistent
worker was benchmarked. Batch generated output first. For existing
documents, compare a single native batch of source-preserving edits
with a persistent session before committing to a compiled extension.

An offline builder must import without the CLI or POSIX-only dependencies.
The editor studied here imported `fcntl` at module load. The
[checked writer](../../sdk/python/src/nothing/editor.py) now loads it on save. Keep
native evaluation available as a separate capability. A Blender script
can then emit a draft using its own interpreter while N4 performs the
checked project operation in a separate process.

The useful comparison is [where other Python tools put native work](research/video-editor/scripted-graphics-precedents.md#python-and-native-code).
OpenTimelineIO exposes native objects directly. Pydantic gives authors
Python definitions and sends a description to a native validator.
N4 already has two useful descriptions to exchange, scene text and
timed source requests. The first trial needs neither a Python wrapper
for every renderer object nor an interpreter inside the editor.

If a native extension becomes worthwhile, test the smallest boundary
first. A tool applying many source patches could bind the CPU-only
[format reader](../format/README.md). A notebook repeatedly requesting
large pixel buffers might instead need a native render session. Measure
the two workloads separately. Compare end-to-end latency, copied bytes,
installation on a clean machine and diagnostics for the same bad input.
An extension that improves one workload need not be mandatory for the
other.
