# Film toolkit reconciliation

**M5J · 17 December 2026 · Internal decision on `libnothing 0.9.9.dev18`**

Keep the four starting points, `Scene`, `Drawing`, `Source` and `render`.
**What does the next author need to change after Python is gone?**
A view switch should survive in the drawing. A deadline can disappear
once the script has checked it. The director gets to choose which can
lands last.

- **Keep** access to saved properties, views, attachments, actions and
  masks. Keep optional checked operations small. None earns public
  promotion in this review.
- **Combine the guidance** for scheduling, drawing and cutting around
  the same edit. Keep their clocks and return values distinct.
- **Teach by example.** Move [regular pairs](domain-ledger.md#d02)
  and [stagger](domain-ledger.md#d11) from Trial to Local. Move
  [spring redirection](domain-ledger.md#d32) from Investigate to Local.
  Drop these proposals from the shared shortlist. Existing callers
  and files stay intact.
- **Test font resolution first.** [The printed label](#the-printed-label)
  needs the fonts of the entry being delivered. Compare native shaping
  before placement with the width the editor can inspect today.

[Production comparison](#two-productions) · [Six decisions](#six-decisions)
· [Retakes](#pear-lands-last) · [Checks and limits](#checks-and-limits)
· [Milestones](milestones.md#next-decisions)

## Two productions

The columns describe the supplied [Stellar Parallax](coordinated-motion.md)
and [PIP!](pip.md) studios. **Retake** marks work added for this review
in copies. A similar-looking shot provides no evidence for an operation
the author never needed. Each production counts once under the
[reuse test](domains.md#separate-reuse-ownership-and-release).

| Brief | Stellar Parallax | PIP! |
| --- | --- | --- |
| [A · Timing](film-animation.md#timing-trial) | The ruler has five explicit contacts. Moving the fourth preserves its neighbors. | The shot list carries contacts, sounds and markers. **Retake** made Pear last. Direct times and a plan agreed, a regular stagger failed. |
| [B · Contours](film-animation.md#paths-and-strokes) | A growing trace and its light share measured vertex progress. **Retake** replaced that measurement with ordinary sums. | Rays need stroke trim alone. A mandatory travelling tip would get in the way. |
| [C · Framing](film-animation.md#camera-and-framing) | The film bakes the eye separation into 2D offsets. The spatial relationship is lost. | The portrait cut restages the performance. **Retake** measured the change in title and can positions. Neither film depends on a saved 2D view switch. |
| [D · Shots](film-animation.md#transitions-and-shot-composition) | Overlapping drawings and a running glass layer. **Retake** cuts through five sources. | Hard cuts and nested swipes. The booked bumper and retail display have different trims. Neither film asks for a centered dissolve. |
| [E · Copy](film-animation.md#text-choreography) | Fifty timed lines with spans and underlines. **Retake** enters mid-line. Word timings are unavailable. | A label changes for selected cuts. The change concerns shared artwork across cuts, without a timed word substitution. |
| [E.2 · Moving type](film-animation.md#kinetic-typography) | Complete lines and authored emphasis suffice. No independently moving clusters. | The installed query refused the project alias. **Retake** found an installed name that succeeds with the wrong width for this project. |
| [F · Performance](film-animation.md#character-performance) | The eyes play a directed sequence of poses. No independently delayed copy. | Two layouts share Cherry's acting through the script. The earlier performance still plays in the bumper. No received play was selected. |
| [G · Exposures](film-animation.md#traditional-animation-and-exposures) | **Retake** clipped holds matched caption membership. The running source retained the fade. | The cover chooses an instant. That tells us nothing about a changing sheet of cels. |
| [H · Mattes](film-animation.md#compositing-and-mattes) | The eye uses a direct geometry mask. No shared timed matte needed. | Painted overlays and nested drawings suffice. No mask reuse requirement. |
| [I · Variation](film-animation.md#stable-procedural-variation) | The earlier reflection edit separated which mark to vary from paint order. | **Retake** moved one contact. Using its new frame as the seed redrew every droplet in its spray. |
| [Dynamics](#a-moving-card) | Authored curves, no spring redirected in flight. | Keyed impacts and rebounds, no live spring. Tested the remaining [original brief](film-animation.md#ten-families) separately. |

Of the optional film helpers below, only `vertex_progress` appeared in
these two production builders. The ruler rehearsal, review controls and
new retakes are separate. Both films depend extensively on direct authoring,
project rows and delivery. Absence in two films cannot disprove a job
such as animating an exposure sheet.

## Six decisions

Each row answers the [six questions](design.md#six-decisions-for-every-proposal)
in order. What would the author do without it? Should we keep it, and
who owns it? What would they call it, and how do they revise it? What
else should change? **Keep** preserves private access to a saved
capability. **Trial** retains an optional comparison. **Local** leaves a
recipe with the author. **Defer** names the missing evidence or authority.
[Dependency rings](rings.md) apply separately. A Python check around a
native feature does not own its evaluation.

### Timing and motion

| Job | Best ordinary route and cost | Decision and owner | Name and edit | Neighbor or reason to reopen |
| --- | --- | --- | --- | --- |
| [A · Join](domain-ledger.md#d31) | Named pairs and `max` suffice for Pear and Toast. Nesting repeats endpoint arithmetic. | Trial a checked Python plan for nested dependencies. | `timing.parallel` takes the last finish. `sequence` orders spans. `wait` reserves time. Inspect `.at(0, by=61)` before writing. | Leave offsets as [addition](domain-ledger.md#d27). Drop the plan if plain spans handle another nested revision and its deadline as clearly. |
| [A · Stagger](domain-ledger.md#d11) | A gap and an index for a uniform run, named contacts for exceptions. Changing one gap also shifts later arrivals. | Local to the film. | Use `contacts[name]` and one fixed exit. Preserve all unaffected starts. | Skip a separate scheduler. Reopen for independent insertion and deletion rules that outgrow explicit cues. |
| [Dynamics · Spring](domain-ledger.md#d32) | Carry position and velocity into a second function. Linear keys alone lose the slope. | Local producer. Nothing owns any native simulation history. | Sample `Source` at absolute time, then choose the delivery grid. Specify initial velocity before choosing a curve. | Keep [easing](domain-ledger.md#d29) for an interval. Reopen for a second redirect model with a shared continuity and error requirement. |
| [B · Reveal](domain-ledger.md#d20) | Handwritten NCF can retain the contour. Independent XY keys lose the relationship after a reroute. | Keep NCF trim and attachment. Local pairing. | One progress list drives `stroke.end` and `tip.along` after `path.attach()`. Change arrival for constant speed. | Drop `draw_on`. Two writes can leave a half-edited draft. Freeze a fresh draft on success. Reopen for one saved control that retimes both. |
| [B · Reach a bend](domain-ledger.md#d49) | Normalize cumulative segment lengths. Finding a point by coordinate loses a second visit. | Trial a pure Python polyline measure. | Index `vertex_progress(points)` by visit, then assign the cues. Recalculate after changing the route. | Keep timing separate. A moving curve needs agreement with the native evaluator before extending this measure. |

### Framing and editing

| Job | Best ordinary route and cost | Decision and owner | Name and edit | Neighbor or reason to reopen |
| --- | --- | --- | --- | --- |
| [C · Switch view](domain-ledger.md#d37) | A pan plus a held group jump matched 242/242 samples but required recalculating three keys. A linear jump missed two half frames. | Keep the NCF view selector. | `scene.camera` declares each view. Move one `scene.cut(to=window, at=36)` key. Put a fixed caption outside the camera scene. | Teach “switch view” beside `cut`. Use project placement for a shot change. |
| [C · Frame a subject](domain-ledger.md#d38) | Author center and zoom, or stage two layouts. A crop loses the new relationship between headline and can. | Local direction. Spatial projection is a separate [saved relationship](stellar-parallax.md#what-the-reader-could-miss). | Name the subject in the film. Check both compositions at the same source time. | Defer [tracking](domain-ledger.md#d28) until a moved subject must drive a saved camera. No automatic portrait preset. |
| [D · Place and dissolve](domain-ledger.md#d33) | Adjacent rows suffice for cuts. Direct sequences require extending both handles, checking neighbors and keying one opacity. | Trial `nothing.edit` for equal-rate drawings and a centered, even-length dissolve over opaque pictures. | `Shot` names source material. `Composition.place` returns a use. `dissolve` takes two uses. A short handle leaves the previous edit intact. | Keep [project rows](project-time.md) separate. Test coverage on moving transparency before promising a general blend. |
| [D · Inset, slide, match](domain-ledger.md#d39) | Place the same source twice with offsets. Move the boundary and preserve both in-points. A match cut also calls for judgment. | Local layout and direction. | Key the returned placement. Name the speaker or motif in the script. | Reuse placement checks. Reopen a transition only for an independently repeated revision that loses synchronization. |

### Text and performance

| Job | Best ordinary route and cost | Decision and owner | Name and edit | Neighbor or reason to reopen |
| --- | --- | --- | --- | --- |
| [E · Entrance and exit](domain-ledger.md#d05) | Four opacity keys for one title, a parent for a shared exit. Two `during` groups duplicate the child and leave a stale fade. | Local choreography. Keep [one visibility interval](domain-ledger.md#d26) under investigation. | `during` gates a child on the scene clock. Move its entrance alone. For two appearances, key one parent. | Skip a title preset. Reopen if independently revised windows repeatedly break the child clock. |
| [E · Replace copy](domain-ledger.md#d40) and [size](domain-ledger.md#d41) | Swapping full labels duplicates their static copy. Separate shapes can change shaping. | Keep NCF text and span tracks. Nothing lays out the sampled text. | `value.hold` takes the opening and replacement keys. Key the leaf that owns the copy. Let `size.linear` release to the parent size. | Keep [property rules](timing-composition.md) consistent. Revisit one-key switches across discrete properties if authors miss the opening key. |
| [E · Subtitle pages](domain-ledger.md#d22) | Slice a known script and key span fill. Inserting another “Wait” breaks a positional cut. For timed lines, intersect the given intervals. | Trial checked word IDs in Python. Local line breaks, spelling, spaces and emphasis. | `pages(words, break_before=...)` locates IDs. `cue` colors a span. Neither invents word times. | Keep those decisions independent. Drop automatic pagination from this scope. Reopen for real line-fit or multilingual revision failures. |
| [E.2 · Measure](domain-ledger.md#d25) | Render a placed line and inspect its local bounds. Requires building and resolving a placement. Bounds cannot recover clusters. | Trial isolated `typography.measure`. Nothing owns font selection and shaping. | Name the font, weight and size. Remeasure after a rename. A successful installed lookup can still mislead. | Test [entry-bound measurement](#the-printed-label) before more layout APIs. Preserve isolated use. |
| [E.2 · Select](domain-ledger.md#d42) and [follow](domain-ledger.md#d43) | One text node suffices for intact copy. Fixed slots made the O and M touch on rename. The intact line left 11 clear columns. | Trial Python construction and native attachment using verified runs. Keep RALLY's optical spacing local. | `line.draw` returns movable pieces. `line.follow` fits a contour and tangent. Remeasure and rebuild after a change. | Refuse unsafe splits. Keep intact writing for unverified shaping. Reopen live reflow when a handoff requires it. |
| [F · Reuse acting](domain-ledger.md#d44) | Expanded keys work on a fixed grid. Editing a gesture then means finding every copy or rerunning Python. | Keep saved NCF actions and plays. | `action` owns local tracks. Move a `play` to change one start on the source. Inspect every use before editing shared art. | Keep the march separate. Leave casting, expressions and crowd waves in the film. |
| [F · Direct one copy](domain-ledger.md#d45) | For [one blink](#one-blink), six placements preserve 26 shared keys. Two placements with separate actions require 52. | Keep the saved action delay. [Received-play edits](domain-ledger.md#d34) stay local. | `placement.delay("blink", frames=6)` shifts **all** its plays on that copy. Choose one play per window or give `reply` its own tracks. | Defer a selector. Reopen when one named occurrence must survive source reordering and share the original editable gesture without Python. |

### Holds, masks and variation

| Job | Best ordinary route and cost | Decision and owner | Name and edit | Neighbor or reason to reopen |
| --- | --- | --- | --- | --- |
| [G · Hold cels](domain-ledger.md#d35) | A cursor and interval intersections suffice for one pass. Repeat the arithmetic at every trim. | Trial a Python `exposure.Sheet` per layer. | `at` looks up a cel. `spans` clips runs in sheet coordinates. Subtract the trim once to place them. | Keep drawings, camera and sheet clocks independent. Use a cursor for a single pass. |
| [G · On twos](domain-ledger.md#d02) and [freeze](domain-ledger.md#d15) | Validate the batch, then pair the subject clock with `frame // 2 * 2`. Pairing the entire film delays the cut. A capture must be redone after a revision. | Local sampling and capture. A live hold at every rate needs saved evaluation semantics. | Label the clock and the instant. `freeze()` preserves animation. Repeating a moving frame changed 15,614 pixels at the half step. | Use a sheet for unequal holds. Reopen pairing for shared slip rules. Keep boil, weave and redraw decisions with the artist. |
| [H · Mask a stack](domain-ledger.md#d46) | Attach the outline to the parent group. Applying it per picture turned alpha 128 into 192 on overlap. | Keep NCF group masks. Trial checked stacking in Python. Nothing evaluates coverage. | `masked(path)` returns a stack. Replace the contents under one moving outline. | Combine placement and dissolve checks within the stack. Retain direct `group.mask` for a single drawing. |
| [H · Share a matte](domain-ledger.md#d47) | Attach a sequence to a mask carrier on each group. Supply its extent, mode and two source clocks by hand. | Trial checked source placement in `nothing.edit`. | `matte(shot, ...)` shares artwork. Slip one use, then change `luminance` to `alpha` without repainting. | Keep [a live link to a placed layer](domain-ledger.md#d23) with the format and evaluator. Reconsider if that layer itself must move both masks. |
| [I · Preserve variation](domain-ledger.md#d36) | Retain resolved choices or the original mapping by stable name. A global seed only repeats an unchanged draw order. | Local producer. | `flights` in the birthday film and the approved spray in PIP! express different choices. Move time without rerolling shape. | Drop a universal random helper. Reopen if generators must exchange identity or decisions through a handoff. |

## Pear lands last

**PIP! retail · Pack shot · 24 fps.** Keep the orange and cherry
contacts, the group pose at local 61 and both short edits. Move Pear
from 28 to 39. It becomes the last to land. Orange at 19 and Cherry
at 37 force the old midpoint of 28 for a regular stagger. The order of
the panels still matters even though the landing order has changed.

```python
contacts = {"Orange": 19, "Pear": 39, "Cherry": 37}
if min(contacts.values()) < 18:
    raise ValueError("Each can needs 18 frames to fall.")
last = max(contacts.values())
if last + 21 >= 61:
    raise ValueError(f"Group pose at 61, short by {last + 22 - 61} frame(s).")
```

Compare the same marks on an [explicit plan](../../../sdk/python/src/nothing/timing.py).
Reserve the 18-frame fall, 21 frames for the bounce and one clear frame.

```python
from nothing.timing import beat, parallel, sequence, wait

drops = parallel(*(sequence(wait(t - 18), beat(name, 18)) for name, t in contacts.items()))
plan = sequence(drops, beat("settle", 21), wait(1)).at(0, by=61)
assert plan["settle"].start == last
```

Both routes agreed on all 22 legal Pear contacts, 18–39. At 28 and 39
the entire 43-file builds matched between methods. Both refused 40
before writing anything. When all contacts are specified, the direct
version makes the deadline and both bounds easy to see.

Three separate checks mattered more than the scheduling choice.

1. **Identity.** The first retake used the new launch time as a seed.
   All 18 droplets changed trajectories. Looking up the approved pattern
   by fruit restored all 18 when compared after subtracting the 11-frame
   shift. This is the same failure as [the reflection](film-animation.md#a-ripple-under-the-train)
   with a different cause.
2. **Pose.** Passing the deadline still left a different picture at
   master 589 and 598. Keep the final glint and scale on their approved
   timing and finish the turn by local 60. In the complete 96-frame
   shot, only 543–588 changed. The incoming frame, first frame of the
   next shot and last master frame also matched.
3. **Editorial intent.** Only the lineup drawing and the master index
   changed. The last-can marker moved 565 → 567. Pear's sound moved
   556 → 567 on A2. Both other contacts stayed fixed. The reconstructed
   stereo source mix matched outside `[556,584)`. The bumper, display
   and cover kept their files and sampled pictures.

## The lake cut

**Stellar Parallax · [Revised full film](coordinated-motion.md) · 24 fps.**
Request `master.excerpt(start=3666, duration=96)`. The first line is
already 66 frames old. A manual intersection with each placement, adding
the clipped head to its in-point and rebasing the thumb marker, produced
the identical index.

| Excerpt frames | What belongs there |
| --- | --- |
| 0–15 | Last 16 frames of “It left Vega about twenty-five years ago.” |
| 16–32 | Preserve a 17-frame pause. |
| 33–92 | “And it just hit my thumb.” The thumb marker lands at 66. |
| 93–95 | Three frames clear. |

V1, V2, V3, V5 and A3 enter at source frames 18, 594, 18, 3618 and
3618 respectively. All 96 frames and 15 extra requests agreed between
master and excerpt. The train source bytes and in-point matched.
A `Sheet` with explicit blank runs agreed with ordinary half-open
intersections on all 96 line selections. It cannot recover an in-progress
fade from that selection. Restarting the caption source at 3552 passed
input checks and **matched the opening picture**. It failed comparisons
at 15, 16, 33 and 66. Keep continuous layers on their running clocks.

The telescope also rebuilt with ordinary cumulative sums for drifts 88
and 164 at both observation densities. All four drawings matched
`vertex_progress` byte for byte. The reason to keep the small measure is
validated input with a fraction for **each visit**, as in
[By Air](coordinated-motion.md#visit-the-star-twice).

## The printed label

**PIP! · “Double Cherry” · 42 units, weight 900.** Compare the isolated
query to Nothing editor `layerGeometry` for the placed line. At source 30
(master 174, display 18) the local width was 301.938 in both. The
headline-to-label origin offset changed from about (873, 252) to
(204, 643) in composition space. A translation and uniform scale of the
whole scene cannot do that.

| Binding in a separate one-line control | Installed query | Placed local width | Render |
| --- | ---: | ---: | --- |
| Pip Sans → supplied Aileron Black | Refused missing family | 301.938 | Reference |
| Arial → the same supplied face | 289.386 | 301.938 | Same as reference |
| Arial without binding | 289.386 | 289.386 | Different |

A 296-unit slot, chosen **after** measurement to illustrate the error,
would pass the wrong test. It was never a requirement of the spot.

Two adjacent test entries used identical scene bytes requesting Arial.
Binding one to Aileron Black and the other to [Grid Sans](../../fixtures/fonts/README.md#nothing-grid-sans)
gave widths of 301.938 and 291.270. Moving the folder preserved both
widths and both pictures. Removing the supplied font from a copy failed
input checks even with Arial installed. In a left-aligned control,
appending a space widened the Aileron line to **309.330** while leaving
the PNG identical.

**Next comparison for [D25](domain-ledger.md#d25).** The
[placed-layer query](../../spec/editor-session.md) already answers
this width question after placement. To make the same decision before
drawing, compare an explicit entry and line with the temporary-placement
route. Require the same [font resolution](../../../ncf/spec/fonts.md),
advances, spaces, run boundaries and refusals as the native painter.
Retain isolated measurement for use without a project. Local bounds
cannot validate cluster positions. Neither measurement can tell whether
a glove covers the label.

## One blink

Use the [photo booth](film-animation.md#direct-one-copy) artwork in two
72-frame portraits. A 12-frame gesture starts at 20, 28 and 54. Delay
the middle play on the right to 34. Preserve the first recovery, which
is still in progress at 28. Compare every frame to a separately authored
right-hand portrait.

| Right copy | Differences at 24 fps | At 48 fps | What the recipient gets |
| --- | ---: | ---: | --- |
| Leave it alone | 18/72 | 36/144 | The original performance |
| Delay the action | 30/72 | 62/144 | All three plays shift |
| Apply the delay only over `[28,54)` | 6/72 | 12/144 | Part of the first blink repeats |
| Bind the middle play to a separate action | 0/72 | 0/144 | One portrait, two editable gestures |
| Schedule one play per window | 0/72 | 0/144 | One portrait, one gesture, six placements |

**Two placements.** Split the source into `blink` and `reply` with
[explicit overlap](timing-composition.md#interface-decisions). One Python
function supplies both, but the drawing contains twelve tracks and 52
keys. The recipient must edit two gestures to deepen every nod.

**One gesture.** Start with just one play at 20. On each side, place
the portrait over three successive windows. Match each in-point to its
start so the clouds, tilt and paw continue moving. Delay the single
play in each later window. This works here because every new blink
takes over the same properties.

```python
# film is a 720 × 360 Composition. The 72-frame Shot has one blink at 20.
def perform(left, middle):
    def window(start, end):
        return film.place(shot, start=start, source_start=start, duration=end - start,
                          at=(left, 0), scale=(1/3, 1/3))

    window(0, middle)
    window(middle, 54).delay("blink", frames=middle - 20)
    window(54, 72).delay("blink", frames=54 - 20)

perform(0, 28)
perform(360, 34)
```

This matched both the original and revised schedules on both grids.
The retake changed two right-hand placements. The portrait retained
six tracks and 26 keys. Changing **one saved key** deepened every
nod. Both successful routes matched the deeper reference on five
requests at each rate. A recipient who already has three plays in
one drawing would have to restructure it. Choosing a single play
on that unchanged source through one placement remains open.

## A moving card

Redirect a critically damped response six film frames into a move
from 60 toward 420. Carry the position and velocity into a new response
whose turning point falls exactly two frames later. The producer evaluates
the closed form at any requested time, including a cold seek. The
one-sided derivatives agreed at the redirect. At 24 fps the velocity was
30.123 scene units per frame. The straight segments through the exact
positions approached at 31.252 and left at 20.267.

```python
from fractions import Fraction
from math import exp
from nothing import Source

def spring(x, velocity, goal, t):
    slope = velocity + 0.25 * (x - goal)
    decay = exp(-0.25 * t)
    return goal + (x - goal + slope * t) * decay, (velocity - 0.25 * slope * t) * decay

x, velocity = spring(60, 0, 420, 6)
new_goal = x - 4 * velocity

def pose(seconds):
    t = 24 * seconds
    if t < 6:
        return spring(60, 0, 420, t)
    return spring(x, velocity, new_goal, t - 6)

card = Source(duration=Fraction(1), fps=48, sample=pose)
```

We compared native positions to this producer at all 48 instants on
a 48 Hz grid and repeated a seek in a fresh process. The largest error of
linear position keys at film-frame spacing was 2.292 units. Cubic
`Spline` intervals with the two known endpoint slopes reduced it to
0.0094 units or less. This particular move has distinct adjacent
positions. The fit divides by each displacement. It supplies no general
tolerance, history service or continuous velocity guarantee for saved
curves. See [sample ownership](../ring-1.md#p05).

## Removing the helpers

Each control applies the **same edit** on the installed wheel. It keeps
the source art and replaces only the operation under review. Matching
an output says little about which route an artist would find easier.

| Removed for the comparison | Rebuilt with ordinary calls | Result |
| --- | --- | --- |
| [Timing plan](film-animation.md#timing-trial) | Tuples, addition and maximum | Three Toast drawings and four Postcard schedules matched. Each late plan reported one missing frame. |
| [Word, pages, during and cue](film-animation.md#keep-the-second-wait) | A tuple per word, slices, group opacity and span keys | Both caption drawings matched byte for byte. A third “Wait” before the others invalidates a positional break. The ID break stays with the intended word. |
| [Exposure sheet](film-animation.md#cut-into-a-hold) | One running cursor intersected with each requested window | Files matched for three Hop schedules and both train takes. This control assumes trusted input and only implements the placement pass. |
| [Dissolve](film-animation.md#keep-the-cut-fixed) | Direct sequences and an opacity ramp | Canonical XML matched for lengths 0, 10 and 12. Both routes refused 12 with only five spare outgoing frames. |
| [Mask stacks](film-animation.md#cover-the-stack-once) | A group mask with a path, or a rectangle carrying an attached sequence | Keyhole, dawn, still, shared punch, fine punch and alpha matched. Along with the three cuts above, nine strict requests per route for each of nine versions matched, 162 renders including repeats. |

**Discovery change.** Teach “after both finish” with `timing.sequence`
(return named spans after `.at`), “inside this drawing” with
`scene.sequence` (create a nested source), “layer these shots” with
`Composition.place` (return one drawing use), and “edit the film” with
`Timeline.place` (return a project placement). All can share
[time mapping](../ring-1.md#p06). Merging the calls would obscure which
clock changes. Earlier coding agents searched for `text.on_path`,
`.hold()` on a sheet and `luma` on a layer. Treat these as search terms
to try with an artist. This review supplied no new unprompted naming test.

**Migration cost.** Counting direct imports in the example directory,
excluding tests and including support modules, gives 17 files for
`nothing.edit`, six for `nothing.timing`, two each for `nothing.exposure`
and `nothing.typography` and two for `nothing.recipes`. The counts
overlap and include type imports. They identify scripts to revisit.
Adoption requires independent evidence. Removing a helper would also
require guide and test updates. Existing cuts keep their saved rows
and drawings. No caller migration,
version change, new primitive or saved syntax is proposed here.

## Checks and limits

The private dev18 wheel passed 241 package checks, 40 recipe checks,
three distribution checks and 44 native example checks on a Mac
with Apple silicon. The original production controls ran
again. A clean offline install from the extracted review kit reproduced
the 43-file retail and 57-file Parallax baselines and both comparison
movies byte for byte. The four-second lake export carried 192,000 audio
sample frames at 48 kHz. The paused two-up pack comparison is silent.

The [original retail handoff](pip.md#the-handoff) used a second coding
agent. This review used supplied source, the same machine and newly
authored retakes. The targeted native checks above supplement the
original production reviews. They do not repeat every frame of both
masters or establish artist preference, cross-machine equivalence or
public support. The [optional artist handoff](../../../sdk/TODO.md#active)
would use another machine and a fresh withheld revision.
