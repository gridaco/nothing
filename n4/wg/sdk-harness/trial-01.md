# Trial 01 · A drawing and a clock

**Stage 5 · Local trial contract, 15 December 2026**

[Recommendation](boundary.md) · [J05 pointer](jobs.md#j05-keep-a-pointer-moving-and-a-pin-still)
· [J03 wave](jobs.md#j03-draw-one-instant-of-a-moving-wave)
· [Results](#what-ran) · [Run the examples](../../../sdk/python/examples/README.md)

## Decision for this trial

Adopt the following behaviors for an unpublished development wheel of
`libnothing` (`import nothing`). They are the promises the trial tests.
Public stability, a general scene model and the choice of native transport
remain open. The existing `n4` package and its files stay independent.

| Owner | Commitment | What would falsify it |
| --- | --- | --- |
| Python author | Build and revise a local drawing, then capture an immutable NCF result. | A later edit changes the retained result, or construction needs an engine, active document or file write. |
| NCF | Carry editable keys, parentage and the pin's independent placement. | A recipient needs the Python recipe to move the edge and preserve the relationship. |
| Source | Accept a batch on a declared local clock, call ordinary Python with exact seconds, return results in requested order. | A cold cover needs the lead-in, a bad index runs part of the batch, or repeated requests lose their positions. |
| N4 | Evaluate the authored revision through a strict native render. | A frame silently disappears, needs a substitute, or shows an earlier revision. |
| Film owner | Choose what to save, where it goes and when to replace it. | Requesting pictures implicitly edits the open film or commits the author's work. |

Arbitrary Python runs only when called by the author. Source results may
come from outside NCF. This trial covers independent samples. It grants
no automatic cross-request reuse, execution on open, simulation replay,
lossless source patching or authority over an active edit.

## Comparison fixed before the runs

Build and install the wheel in a fresh environment. Keep its source tree
off the import path. Give two independent coding agents the public
interfaces and identical job briefs. Reverse both the interface order
and the starting job. Have them predict the effect of the edit and the
first requested sample before running. Log failed attempts, revisions,
dependencies and any private access. These are internal engineering
trials. They cannot measure user preference.

Compare local handles with a separate immutable control over the same
NCF and runtime. Give both the same clock. Verify the actual output of
each author. A passing picture alone earns no preference. Prefer the
smaller interface if the second edit, retained revision and handoff
remain equally clear. Keep the control separate from the installable API.

1. **Change the edge.** Save the two revisions. At frames 8, 14 and 20
   the original pointer reaches 120, 150 and 180. The replacement reaches
   120, 170 and 220. The pin stays at 120. Read backward and repeat.
   Reopen the original independently of Python, change the last key
   through the editor, exercise undo and redo, and compare with the
   second revision after reopening.
2. **Ask for a cover.** The first request is 36. Verify 16 dots and
   y = 60 on the first dot. Ask for 36, 0, 12, 36, check the fifth dot
   at zero and change the formula. Validate the whole loop at 24 fps.
   A request for 48 is outside the two seconds. Check the last picture
   and the transition to zero.
3. **Challenge the boundary.** Try an invalid edit, a partially invalid
   batch, a missing evaluator, and a non-drawing source. Record what
   was retained and which failures reached user code.

The other [jobs and their gaps](routes.md) remain separate tests. In
particular, the draft character handoff, placed motion read and concurrent
replacement need evidence beyond the two simple drawings.

## What ran

We fixed the [comparison](#comparison-fixed-before-the-runs) before
implementing the first private `libnothing 0.0.0.dev1` wheel. We tested
the installed wheel outside the checkout. A second build under the same
version corrected callback error handling and replayed all 28 drawings
byte for byte. The existing editor package did not participate. The
[current sampling tests](../../../sdk/python/tests/test_source.py)
check how a callback failure stops a batch.

### Two authors and two ways to describe a drawing

Each coding agent received a private folder, the same brief and public
signatures. We removed the worked gauge from the package introduction
and supplied the call shapes. Neither author needed the implementation.
One started with handles and the pointer. The other started with values
and the wave. Both carried the first result through a later change.

The control offered frozen Python dataclasses for pages, rectangles and
circles. A width track was a tuple of pairs. A value edit replaced the
rectangle and then its parent page. The control emitted NCF with
ElementTree and trusted correctly typed inputs. Both routes used the
installed `nothing.Source`. The comparison tests a second edit and
inspection. The control lacks the package's input validation.

| Observation | Handles | Immutable control |
| --- | --- | --- |
| Change the final width | Keep the width track returned by a helper. Replace one key. | Rebuild the tuple of keys and replace the rectangle in the page. |
| Inspect generated dots | Keep the computed coordinates in the recipe or inspect the emitted NCF. | Read the circle coordinates on the page. |
| Retain the first answer | Capture it before editing. | Keep the original value. |
| Reopen after the author exits | Both authors passed the editor and picture checks. | Both authors passed the same checks. |

Neither reported a failed authoring run. One predicted that the two
writers might emit identical bytes. They placed geometry with different
combinations of shape translation and geometry offset. The five revised
pointer samples and five wave samples were pixel-identical across all
four deliveries at their corresponding times. That agreement applies
to the tested drawings. It would be unsafe to assume the two encodings
remain interchangeable after an arbitrary parent transform.

Both agents preferred handles for changing a key and values for the
computed dots. One flagged the two meanings of “freeze.” Capturing a
revision and holding a track's final value are independent. The
[guide](../../../sdk/python/examples/README.md) now calls this out.
The trials used coding agents and related briefs. There was no human
usability or time-to-completion study.

### What a recipient could change

In a fresh environment without the package, put each original in a
24-frame project. The [native editor](../../spec/editor-session.md)
inspected the occurrence, set the box's width to 180 at frame 20,
undid and redid the edit, autosaved and reopened in a new process.
Only the final width value changed. Undo restored the original bytes.
Both the editor's geometry and the rendered pictures gave the following
positions, including the hold beyond the final key.

| Revision | Frame 8 | Frame 14 | Frame 20 | Frame 23 | Back to 8 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original and undo | 120 | 150 | 180 | 180 | 120 |
| Edited, redo and reopen | 120 | 170 | 220 | 220 | 120 |
| Pin throughout | 120 | 120 | 120 | 120 | 120 |

The [committed handoff test](../../../sdk/python/examples/test_native.py)
compares the two-shot film against separate renders of the two Python
revisions. A separate full-movie check initially misread frame 9. The
red pin obscures the pointer's left edge there. Measuring the exposed
right edge minus the known radius recovered the expected x = 125.

### What ran on a seek

The wave's callback saw 3/2, 0, 1/2 and 3/2 seconds in that order.
The first dot reached 60, 100, 140 and 60. Halving amplitude moved
the next cover to 80 and left the previous one intact. A fresh cover
built just 16 circles. The example explicitly retains the cover when
writing the 48 separate stills. A repeated source request alone calls
the recipe again.

Both example films exported with strict N4 rendering at 320 × 200,
24 fps and 48 frames each. All 96 decoded movie timestamps matched
the intended grid. The native frame bytes matched each export's
encoder-input digest. The 48 wave pictures were distinct. All 768
decoded dot positions were within 0.28 pixels of the formula. Frame
47 placed the first dot at approximately 95 and frame zero at 100.

As a separate check, [the plate adapter](../../../sdk/python/examples/plates.py)
took ten recorded reference PNGs from the [earlier Blender trial](sources.md#s13).
It produced the same bytes for all 12 forward frames and seven mixed
seeks as the previously recorded N4 cuts. Withholding picture 1006
failed a second open. Overwriting 1003 at the same path left the first
take unchanged because the adapter had read all ten files. This is
explicit retention by the example. It demonstrates neither automatic
invalidation nor concurrent acceptance of a new version.

### Failure and packaging checks

An invalid edit leaves the previous drawing intact. A batch containing
an out-of-range frame fails before the first callback. A missing native
executable raises a launch error and cannot invalidate the NCF bytes.
Review found one callback failure that lost its identity. A generator
expression turned an exhausted supplier's `StopIteration` into a
`RuntimeError`. A [regression test](../../../sdk/python/tests/test_source.py)
now checks that the original exception reaches the caller.

We built a source distribution and wheel offline with uv 0.9.26. All
21 package tests passed on installed Python 3.11, 3.12, 3.13 and 3.15
environments. Two consumer tests and two native tests passed together
on Python 3.13. Native runs used the release CLI from the
[matched build](evidence.md#six-requests-four-paths) on macOS 26.6,
Apple M4 Pro and Metal. They exercised the headless editor. No windowed
UI or runtime binding comparison was performed.

## Decision after the trial

**Keep one working drawing, a fixed handoff and a separate exact clock.**
Use ordinary Python values for the calculations authors want to inspect.
Use handles when one helper needs to change what another made. A second
public scene hierarchy would duplicate construction and validation
without improving either delivery.

Keep the import name and the tested semantics for the next trial. Leave
the spelling of `freeze`, the breadth of track editing and the installed
runtime open. The batch CLI is sufficient for the tested handoffs. The
48 still files make the cost of a procedural movie visible. The most
useful next comparison is an editor requesting a revised range while
an accepted version stays playable, as in
[J15](jobs.md#j15-finish-a-film-while-a-replacement-is-in-flight).
That is where a retained worker, invalidation policy or binding could
earn its cost.
