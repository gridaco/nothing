# What should libnothing own?

**Stage 4 recommendation · 15 December 2026 · For review**

[Five alternatives](round-01/README.md) · [All 17 jobs](routes.md) ·
[Experiments and measurements](evidence.md) · [Study plan](study.md)

**Let a Python function make a scene. Let the film ask a source for time.**
The function can use an ordinary, mutable drawing that belongs to that
call. Hand its result to someone else as a fixed revision. The film owns
placement, trimming and which revision is on air. A source can participate
without ever making a drawing.

This is the design I would take into a trial. All the Python below is
illustrative. The package name is `libnothing`. No API, file extension,
runtime transport or change to the existing editor package is ratified.

## Start with a function

The editor wants the cover before seeing the loop. There is no project,
active document, playback cursor or registration ceremony.

```python
from fractions import Fraction
from math import sin, tau
import nothing as n

def wave(t):
    page = n.Scene(320, 200)
    for i in range(16):
        y = 100 + 40 * sin(tau * (i / 16 + t / 2))
        page.circle(r=5, at=(10 + 20*i, y), fill="white")
    return page.freeze()

cover = wave(Fraction(36, 24))
with n.runtime() as rt:
    png = rt.render(cover, frame=0).png()
```

The function sees exact local seconds. It produces a **still** at 1½ s,
so the renderer reads frame zero of that still. Only 16 dots are built.
Ask for 36, 0, 12, 36 and the first dot visits 60, 100, 140, 60. To
deliver the loop, sample 48 instants at 24 fps and keep the half-open
interval [0, 2) seconds. The editor can retime those pictures. To change
the equation the author runs their program again.

This is the part of [p5 and Manim](../research/video-editor/scripted-graphics-precedents.md#drawing-commands-targets-and-computed-values)
worth keeping for a first sketch. Ordinary Python can draw in a loop,
call another library, or compute two distant properties from one value.
Counting calls to advance a simulation requires a different seek strategy.

## Keep a relationship when it matters

Here the author wants one drawing with editable motion. Give the author
local objects so a helper can return the very property another helper
will change. Keep measurements and deliveries as values.

```python
import nothing as n

def gauge(page):
    box = page.rect(at=(40, 100), anchor=(0, .5), width=80, height=40,
                    fill="#009988FF")
    width = box.width.linear([(8, 80), (20, 140)], fill="freeze")
    box.circle(r=8, uv=(1, .5), fill="white")
    return width

page = n.Scene(320, 200, fps=24)
width = gauge(page)
pin = (40 + 80, 100)                    # Known edge at frame 8
page.circle(r=3, at=pin, fill="red")
first = page.freeze()
width.set_key(frame=20, value=180)
second = page.freeze()
payload = second.ncf()
```

The child follows the right edge. The pin copies a coordinate once.
The two byte strings obtainable from `first` and `second` remain different
even if the author edits the width again. `ncf()` produces authored data.
The caller chooses where to put it. A recipient can edit the keys with
Python absent.

The [pointer experiment](evidence.md#same-pictures-different-edit) makes
the distinction visible. Copying the pointer's motion matched **all 21
frames**. After changing only the box, the copy still reached 150 while
the attachment reached 170 at frame 14. Moving the copy outside the box
also changed compositing. Never choose parenting from matching positions.

### What the author can rely on

- **A handle belongs to one working drawing.** Returning it from a helper
  preserves that identity. Calling the helper again builds another item.
  Reject an expired handle or use in a different drawing. Reuse a function
  for independent copies. Name a shared source explicitly for two uses.
- **Freezing captures authored state.** Copy input lists on assignment.
  Later mutations cannot change an earlier result. Freezing runs no
  arbitrary callbacks and writes no files. External resource references
  still need their bytes pinned for reproducible evaluation or delivery.
- **A portable relationship must have a representation.** A child on a
  box uses [NCF attachment](../../../ncf/spec/attached-drawables.md), with
  its inherited transform, order, mask and opacity. In
  [Route Card](../../examples/route-card/route.nothing), the trim and arrow
  have matching keys. They remain two editable tracks. If a recipe needs
  one shared control, author a supported control explicitly or keep the
  relationship in Python. Report any requested link the export cannot
  carry. Let the author choose independent keys or pictures deliberately.
- **A measurement has a context.** For a point the author cannot compute
  locally, ask the evaluator about a pinned revision, the particular use,
  its clock and the coordinate space. Return a copied answer. The same
  part can have [two different positions in one frame](evidence.md#one-source-two-answers).

The [Blender trial](../research/video-editor/scene-authoring-models.md#blender-through-four-operations)
earns its place here. Shared data, the object that places it and an
evaluated value are different things. A Python program should be able to
make that distinction without joining the user's active editor. This
also leaves room for GSAP-style timing helpers and a Manim-style recorder
to compile down to keys or pictures. Neither requires a global event loop.

## Give the film one way to ask for time

The editor can place a source before the result exists. Keep the cut
when a producer changes. Use the same meaning of time whether the result
comes from a function, a subprocess, a prepared movie or a directory
of Blender frames. A local adapter for the wave could be this small.

```python
loop = n.Source(duration=Fraction(2), fps=24, sample=wave)
answers = loop.request(frames=[36, 0, 12, 36])
```

Here `frames` are on the **source** grid. The adapter calls the function
with seconds and returns answers in requested order, including repeats.
For a timed NCF drawing, sample the same revision at those times instead
of regenerating it. For an already rendered shot, read the available
interval and its clock from a verified delivery. No Python import is
required in Blender or on the playback machine.

| Decision | Owner | Observable rule |
| --- | --- | --- |
| Where does this use start? | Film | Resolve the nested placement path and in-point from the film revision. Convert to exact local time before choosing a source sample. A slip changes the mapping. |
| Which samples exist? | Source | Declare available interval, origin, rate or timestamps and output description. Specify the selection rule. Reject uncovered requests and unsupported precision. |
| How is time reached? | Producer | Compute independently, replay from a valid checkpoint, or deliver a range. A sequential producer can prepare a whole take. A cold seek includes any required history before the cut. |
| Which answer came back? | Adapter | Match requests to local sample times and revision. Check coverage, size, media profile and declared inputs. A failure identifies the missing item. A partial range cannot replace a complete one. |
| Can work be reused? | Producer and host | Identify the recipe, tool, dependencies by content, settings, seed and requested output. Index generated samples by source time or covered range. Include prior history for stateful work. Keep the output digest separately. |
| Which answer enters the film? | Film owner | Check the still-current request, expected revision and coverage of every affected use together when accepting. Keep the previous result on cancellation or conflict. Retain the accepted inputs and media for repeat delivery. |

**Example with two clocks.** In [J14](jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render)
film frames 2 and 6 both ask for 2/24 s. The second cut begins at 6
with an in-point of 2. The 30 fps sequence holds picture
`1001 + floor(30 × 2/24) = 1003` there. A [single prepared take](evidence.md#can-a-prepared-movie-answer-the-film)
served both. In J15 the same source picture appears at 50 and 54. Only the
second use carries a label. Changing EAST to WEST should produce zero
new Blender launches. A film-frame cache alone misses that reuse.

**What resync means.** On a trim, recompute the required local interval
for each use. Reuse the accepted take wherever it still covers the request.
Ask for missing coverage or report the uncovered interval. On a recipe
or input change, keep playing the last accepted take while preparing a
candidate. Check the candidate against the current cut before switching
all affected uses together. An export requesting the new revision must
never silently use the old one.

**Where code runs.** A caller explicitly runs a trusted recipe or enables
a producer. Opening a received film plays the accepted material. A worker
process alone provides no security guarantee. If a recipe reads an
untracked file or service, allow an explicit captured take and decline
automatic reuse across runs. Start a new request from pinned inputs when
they change. A late result may be valid to inspect and ineligible to
replace the approved shot. Keep the request number out of the content key.

The [current render service](../../spec/render-requests.md) can help sample
a revision. It may lose access to an uncached frame of a replaced movie.
The film owner must retain the old bytes for J15. No existing cache,
project syntax for pending sources or producer approval protocol is assumed.

## Where Python ends

**Later evidence · 16 December.** The [M3 comparison](runtime.md)
resolved the missing numerical read for one trimmed shot in a private
probe. The original recommendation and measurements below predate it.

**Start with standalone Python construction and optional native evaluation.**
Try one long-lived N4 process for interactive use and one batch invocation
for a known range. Keep that choice behind the same calls.

| Operation | First implementation to try | Cost or limitation |
| --- | --- | --- |
| Import, construct, inspect authored data, emit NCF, walk written timing | Python with no engine startup | Maintain the supported vocabulary against conformance cases. A structural check cannot certify playback. |
| Render, evaluate motion, measure a placed item, validate a delivery | A compatible Rust evaluator operating on a revision, with batched questions and owned answers | Ship or locate a native runtime and negotiate capabilities. A missing capability should identify the operation that needs it. The numerical read is still missing. |
| Handle many pixels | Keep encoding near the renderer. Offer explicit buffer readback when Python needs pixels. | Six 1080p RGBA answers move 49,766,400 bytes before extra copies. Revisit an in-process binding if transfers dominate a real workload. |
| Revise received work | Read exact source and propose a located change against a revision. Use a separate writer with authority to apply it. | Requires preserved syntax, validation and conflict handling. A builder cannot safely recreate comments or another person's edits. |

In the [matched run](evidence.md#six-requests-four-paths), six 1080p
requests took a median 662 ms with separate CLI launches, 193 ms in one
CLI batch and 128 ms through a freshly started worker. A raw batch took
116 ms. This supports batching. It cannot establish the advantage of a
Rust extension over a worker. A full Python evaluator would also have to
match the engine's history, text, media and rendering semantics. Keep one
authority for these answers.

## What would make us choose differently?

| Smaller or competing design | Strongest case | Why keep or change the recommendation |
| --- | --- | --- |
| Plain Python emitting XML plus finished movies | Credible for every picture-only job. Even J05 can keep its relationship in the recipe. | Keep it as a control. It leaves every author to implement track, attachment and source-address rules. No r1 job by itself requires live Python callbacks across processes. Defer that transport. |
| Immutable values throughout | Three construction styles produced [identical authored bytes](evidence.md#same-edit-different-python). Values make branching and undo easy. | Local handles let a helper target an earlier item without rebuilding its parents. That is an ergonomic prediction. Prefer values if new authors make fewer identity mistakes with them on the same second edit. |
| Record a performance as the primary API | Good for overlapping cues and simulations. | A cover can cost 16 dots or 768. Recording a path also omits unvisited poses. Keep a recorder in a library until authors repeatedly need scheduling the primitives cannot express. |
| Join a running editor by default | An unsaved pose, its picture and a guarded edit may have to agree during a drag. | None of the briefs requires that shared live state. Add an explicit session if that workflow defeats pinned requests. A warm evaluator needs no access to open tabs. |
| Bind the entire Rust model | Immediate numeric queries, fewer copies and shared validation could outweigh packaging costs. | First compare a narrow batch or buffer binding at identical fidelity. An expensive readback gives no reason to move every shape constructor into Rust. |

## First trial to ratify

1. **Start with J05 and J03.** Give two authors handles and immutable
   values over the same evaluator. Have each predict the next edit, keep
   the first result, reopen the drawing, then request a cold cover. Switch
   designs and vary the task order. Record mistaken predictions, steps to
   recover and private operations. Prefer the smaller interface on a tie.
2. **Test the handoff on both sides.** Give a second artist only the J10
   drawing and media. Require detection of an absent part on the map too.
   Separately let a Blender producer deliver J14, then run J15 with late
   B, cancellation and a repeat of A. Record actual work. If whole takes
   suffice, keep the live producer protocol out of the first release.
3. **Challenge the runtime choice with J12.** Require the angle and picture
   from one placed revision and the changed-history control. Compare clean
   installation, first answer, repeated numerical reads and large buffers
   through a worker and a narrow binding. If parity fails, repair the
   sample semantics first. Choose the binding only for a demonstrated
   workload or installation advantage.

These are proposed ratification tests. The [job audit](routes.md) records
which promises would still be premature. Programmable paint remains a
[separate rendering decision](../rfcs/0016-programmable-rendering.md).
An outside producer can supply pictures today without resolving how
user-authored paint participates inside a native shape.
