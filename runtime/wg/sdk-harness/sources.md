# Where the jobs came from

[Review set 01](README.md) · [Jobs](jobs.md) · [Collection doctrine](doctrine.md)

Collected 15 December 2026. Local references use Nothing at `a2757198`
unless a different revision is given. The motion studies use the draft
[PR #197](https://github.com/gridaco/nothing/pull/197) at `b82a0af3`.
Paths specific to that draft are identified in text. No draft feature
is presumed present on main.

External links document workflows and reported difficulties. All new
numbers, copy and scenes in the jobs are our test material unless credited
below. The collection redistributes no outside assets. Several notes may
describe the same work. Shared origins are called out explicitly.

## S01

**A labeled plot · tutorial and invented contrast.**
[Matplotlib's grouped bars](https://matplotlib.org/stable/gallery/lines_bars_and_markers/barchart.html)
show how a researcher can label computed quantities with an existing
plotting tool. J01 and J02 simplify the data and change who receives the
result. The required NCF handoff is our question. Both jobs draw on one
example. Neither establishes a need for a chart library.

## S02

**Periodic drawing · tutorial.**
The [p5.js sine and cosine sketch](https://p5js.org/examples/Angles-And-Motion-Sine-Cosine/)
links a point moving around a circle with periodic graphs. J03 turns that
exercise into a cover request and a timed loop. The dot count, phase and
scrambled requests are invented. The numbers can be checked at quarter
turns without writing a drawing program.

## S03

**Revise the second entrance · internal brief and precedent.**
The [kinetic headline recipe](../research/video-editor/production-recipes.md#a-kinetic-headline)
asks whether designers can change timing and spelling independently.
[GSAP's timeline guide](https://gsap.com/docs/v3/GSAP/Timeline/) shows
overlap and relative placement. J04 supplies exact test copy, endpoints
and a revision. These sources describe ways of working. They give no
measurement of how often a producer requests that edit.

## S04

**Follow versus measure · tutorials and internal trial.**
[Manim's pointer and label](https://docs.manim.community/en/stable/reference/manim.mobject.value_tracker.ValueTracker.html)
demonstrate a chain of updates. [Pict's rebuild model](https://docs.racket-lang.org/rhombus-pict/rebuild.html)
explains what a retained dependency can preserve. [Tide Table](../../examples/tide-table/README.md)
has an editable waterline, readout and drifting buoy. J05 isolates two
different uses of one position. The box and stamped pin are our own test.

## S05

**Shared paint · existing film and reproduced edit.**
[Route Card](../../examples/route-card/README.md) supplies the film and
both uses. Read the [timeline](../../examples/route-card/composition.timeline)
and [route](../../examples/route-card/route.nothing) together. At film frames
30 and 60 both placements are 22/24 seconds into the drawing. The second
one starts at 52 with an in-point of 14 film frames.

In a temporary copy, the current Python authoring tool with a local
release CLI rejected a stale color save after another writer moved the
point. Reopening preserved the moved point, changed only the upper paint
and left the timeline unchanged. Repeating the color edit made no diff.
The [authoring tests](../../../sdk/python/parity/test_authoring.py) also cover
comments, byte preservation and competing writers. This checks source
changes. It gives no new rendered comparison or evidence of how an artist
would find the paint.

## S06

**Independent use · invented variation of S05.**
[Hinge Study](../../examples/hinge-study/README.md) places one part twice
with separate timing and transforms. That is weaker than the independence
J07 asks for. J07 changes the scope of the edit and tests the separation
with a subsequent geometry change. J06 and J07 count as one origin.

## S07

**Repeated deliveries · outside request.**
In a [2023 Adobe Community question](https://community.adobe.com/questions-529/looking-to-export-multiple-videos-where-one-line-of-text-changes-via-a-csv-file-52053)
a producer wanted around a hundred video exports from a spreadsheet,
changing one line without a manual change for each row. This is one
request. We did not verify the suggested remedies. J08 adds identical
names, a duplicate delivery ID and a corrected delivery to find mistakes
that a successful first batch could hide.

## S08

**A local adjustment · constructed case from two precedents.**
[D3's data join](https://d3js.org/d3-selection/joining) explains why matching
by position can change a target after reordering. [After Effects Essential
Properties](https://helpx.adobe.com/after-effects/desktop/motion-graphics/essential-properties/essential-properties.html)
shows local changes to shared work. We combined these with the earlier
badge sketch. Neither source reports a station designer losing an edit.
The hide, reset and removal branches are deliberate tests of that risk.

## S09

**Two-axis drawings · request and recorded handoff.**
[Issue #198](https://github.com/gridaco/nothing/issues/198) supplies the
turn, independent blink, corner displacement and folding-map comparison.
[Live2D's facial movement lesson](https://docs.live2d.com/en/cubism-editor-tutorials/xy/)
shows the artistic task. In the draft, `ncf/rfcs/parameter-grids/study.md`
records an agent receiving only the exported scene and media. The receiver
kept a note and a separate change to the fringe or shadow.

The [recorded replay](../scripted-sources-study.md#what-failed-on-the-second-edit)
found that regenerating from earlier inputs lost both changes. A patch to
the received file retained them. The two subjects exercise transfer within
one study. They provide no estimate of human editing time. At the midpoint
of each positive interval the changed corner has weight ¼. Run that check
before inserting the extra column. J10 concerns 2D drawings throughout.

## S10

**Reattach after a redraw · internal issue and numerical reduction.**
[Issue #200](https://github.com/gridaco/nothing/issues/200) describes a
zipper and a separated token. It reports a local repair in shared coordinates.
We have not repeated that production study. In its small triangle the
contact weights are ¼, ¼ and ½. Moving only the last vertex by (−3, −4)
therefore moves the contact by (−1.5, −2) at full lean. The calculation
does not establish how to recover two attachments after an arbitrary redraw.

## S11

**Inspect a spring · draft reference and added cut.**
See the draft's `ncf/spec/springs.md`, “A bob that lags”, and
`ncf/conformance/springs/01-step.nothing`. The bob starts settled with
zero rotation. Frequency is 2 Hz, damping 0.2, reach 48. Its parent steps
from x = 0 to 24 at frame 1. Clockwise angles are positive.

An independent calculation using the draft's 240 steps per second gave
28.64789°, −4.34598° and 2.29012° at frames 1, 4 and 24. The stationary
comparison stayed at zero. J12 adds the trimmed placement and a request
for the angle. The calculation checks the reference values only. Access
to an inspector from Python remains an open question.

## S12

**Inspect nested uses · existing film and derived answer.**
[Mist Cuts](../../examples/mist-cuts/README.md) suggests two frames to
compare. J13 asks for all of them. We enumerated the picture rows of the
[master](../../examples/mist-cuts/composition.timeline),
[Passage](../../examples/mist-cuts/passage/composition.timeline) and
[Inserts](../../examples/mist-cuts/passage/inserts/composition.timeline)
on their common 24 fps clock using the [in-point rule](../../../timeline/spec/README.md#in-point).

Inside Passage, frame 36 of the drawing appears at child frames 24 and
78. The first use includes both. The second originally starts at 36 and
excludes 24. Slipping it to 24 includes both. The direct master use adds
one more occurrence in either case. This is a check of source exposure by
timing. It does not establish visibility through arbitrary masks or occlusion.

## S13

**External shot · project brief and reproduced media trial.**
The [v1 proposal](../rfcs/0005-video-editor-v1.md) calls for externally
produced shots. In the [Blender trial](../scripted-sources-study.md#current-operation-tested)
ten pictures were encoded into one 30 fps movie. Nothing matched all 12 direct
references in cut order and seven out-of-order requests with Blender closed.
The reference was the same movie sampled directly. This established time
mapping for that input. J14 adds an incomplete delivery. The earlier trial
did not exercise those missing numbered inputs or prove cache reuse.

## S14

**Mixed clocks · outside problem report.**
The author of [Remotion #10070](https://github.com/remotion-dev/remotion/issues/10070)
reduced a suspected cut problem to differing frame choices for a fractional
source offset and reported normalizing the input in their application.
That is evidence for checking exact source pictures. J14 uses integral
film-frame trims and a different source rate, so it does not reproduce that
report or prescribe the reporter's rounding rule.

## S15

**Replacement during production · invented workflow.**
[Signal Atlas](../../examples/signal-atlas/README.md) demonstrates a reprise
and an independent overlay. [Gaffer's cache investigation](https://blog.gafferhq.org/gaffer-0-58-0-were-going-on-a-bug-hunt/)
describes stale data from incomplete dependencies. The [host protocol](../../spec/host-protocol.md)
already distinguishes arriving pictures by generation. The J15 production
combines these concerns with S13. No one has demonstrated this complete
workflow here. The external producer's work record and retained versions
are essential evidence. Identical pictures alone cannot establish reuse.
