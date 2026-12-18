# Film and animation in libnothing

**M5 · Review set 02 · 17 December 2026 · [Timing](#timing-trial) · [Paths and strokes](#paths-and-strokes) · [Camera and framing](#camera-and-framing) · [Transitions and shot composition](#transitions-and-shot-composition) · [Text choreography](#text-choreography) · [Kinetic typography](#kinetic-typography) · [Character performance](#character-performance) · [Traditional animation](#traditional-animation-and-exposures) · [Compositing](#compositing-and-mattes) · [Procedural variation](#stable-procedural-variation)**

For the current decisions across both productions, see
[M5J · Film toolkit reconciliation](film-toolkit.md). The trial records
below retain their original wheel versions and limits.

The ten families below organize the previous film and animation review.
They overlap the [broader browsing families](domains.md#how-to-choose-a-promotion).
Use the names to find work an author wants to do. Grouping the jobs
this way leaves Python names, imports and shipping decisions open.

Each row gives one revision that could change a design decision. The
contrasts are invented unless an earlier production is linked. The
[register](domain-ledger.md#register) owns evidence and disposition.
An existing native example can supply a control even when a proposed
Python operation has never run.

Study leads are references to compare. Earlier work covers [directing
the same shot](direction/README.md) and [spacing versus duration](../research/video-editor/operation-precedents.md#spacing-versus-duration).
For the remaining briefs, defer names, call shapes and changes to
neighboring APIs until someone attempts the ordinary route.

## Ten families

| Family | First job and distinguishing revision | Where to look first | Study leads |
| --- | --- | --- | --- |
| Animation choreography | Start two actions together. Make the shorter one longer than its partner. The next cue must follow the new finish while the cut stays put. | [D31](domain-ledger.md#d31) · Compare explicit times with a reusable schedule. [Relative offsets](domain-ledger.md#d27) already solve a common shift. | GSAP, Motion Canvas, JAnim |
| Easing and motion dynamics | Redirect a sliding card mid-flight. Check position and velocity at the turn and on a cold seek. | [D32](domain-ledger.md#d32) · Compare an analytic Python function with a sampled [ease](domain-ledger.md#d29). A native simulation owns its own history. | Motion, GSAP |
| Paths and stroke animation | Reroute a delivery arrow. Its tip must follow the growing line around a new bend. Compare fixed travel distance with fixed progress. | [D20](domain-ledger.md#d20) · [Route Card](../../examples/route-card/route.nothing) supplies a native control. Separate missing Python access to trim and attachment from pairing their keys. | SVG, GSAP |
| Camera and framing | Cut from a wide shot to a close-up one beat later. Keep the actor moving, both views on time and a caption fixed on screen. | [D37](domain-ledger.md#d37) · Compare a group transform with [named views](../../../ncf/conformance/README.md#camera-cuts). Reserve true focus and motion blur for an evaluator check. | Manim, Blender |
| Transitions and shot composition | Replace a hard cut with a centered dissolve. Shorten one take until there is too little unused footage. Identify the missing frames. | [D33](domain-ledger.md#d33) · First check coverage using [placements](../ring-1.md#p06). Pixel blending, picture-in-picture and judgment of a match cut have distinct tests. | Motion Canvas, Remotion |
| Text choreography | Change a word, delay its arrival and keep the whole line's exit. Check a mixed-script name and a revised subtitle page separately. | [D05](domain-ledger.md#d05) · Compare [editable spans](five-edits.md#text-choreography-and-captions), [measurement](domain-ledger.md#d25) and [caption breaks](domain-ledger.md#d22). | After Effects text animators |
| Character performance | Delay only the second wave in a received performance. Keep the march, the first wave and the reusable action intact. | [D34](domain-ledger.md#d34) · Use [Wren](../../examples/wren/README.md#delay-the-second-wave) as the native control. Compare an ordinary source edit with an operation on a selected play. | Rive, Live2D |
| Traditional animation and exposures | Hold the drawings for 2, 3 and 1 frames while the background moves every frame. Extend the middle hold and cut inside it. | [D35](domain-ledger.md#d35) · Compare an exposure sheet with explicit frame selection and [on twos](domain-ledger.md#d02). Try line boil, texture boil and gate weave on separate clocks. | Toon Boom, OpenToonz |
| Compositing and mattes | One moving window reveals two independently placed pictures. Replace one picture without copying the window. | [D23](domain-ledger.md#d23) · Compare a nested mask with a shared input. Grain dissolves, displacement, backdrop refraction and joined glass edges belong in the [rendering study](../rfcs/0016-programmable-rendering.md). | After Effects, Fusion |
| Procedural animation and variation | Add a piece of confetti at the start of a list. Keep every existing piece on its original trajectory, even after a backward seek. | [D36](domain-ledger.md#d36) · Compare a shared random stream with stable IDs and per-item seeds in a producer. | p5.js, Houdini |

## Perfect toast

**D31 r1 · Constructed brief · [Run the shorts](../../../sdk/python/examples/README.md#choreograph-a-short)**
At 24 fps, a toaster rattles as a slice pops up. When both settle,
“Perfect.” fades in. Cut to “Burnt.” Use only type and simple shapes.
Keep a four-second film, two editable drawings and one fixed cut.

The [earlier click](five-edits.md#relative-timing-and-easing) moved 343
keys with a single offset. That is a strong control. Here the author
must change **which action finishes last**. The follow-up depends on that
answer. The exit and the cut have independent deadlines.

### Check the revision

Use first-shot local frames. The toast rises for 12 frames. The rattle
starts with it. The word takes eight frames to fade in and must stay
fully readable for at least four frames before the group fades out
from 60 to 68. The first shot occupies [0, 72) and the punchline [72, 96).
The punchline starts at its own local zero. A pause delays only the word.

| Requested edit | Pop frame | Rattle duration | Pause | Fade starts | Fully visible | Result before exit |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| First cut | 12 | 6 | 0 | 24 | 32 | 28 frames |
| Move the pop | 24 | 6 | 0 | 36 | 44 | 16 frames |
| Make the rattle finish last | 24 | 18 | 0 | 42 | 50 | 10 frames |
| Let the joke breathe | 24 | 18 | 4 | 46 | 54 | 6 frames |
| Last legal pop | 26 | 18 | 4 | 48 | 56 | 4 frames |
| One frame too late | 27 | 18 | 4 | 49 | 57 | Refuse, short by one frame |

### The control

Start with this ordinary calculation. Use the same [documented tracks](../../../sdk/python/README.md#move-a-group-and-keep-the-caption-fixed)
and drawing code for each attempt. Validate before mutating a draft.

```python
def title_frames(pop, rattle_frames, pause):
    settled = max(pop + 12, pop + rattle_frames)
    start = settled + pause
    full = start + 8
    short = full + 4 - 60
    if short > 0:
        raise ValueError(f"Perfect needs {short} more frame(s) before the exit")
    return start, full
```

Use a child for the entrance and a parent for the shared exit. One
opacity track per property is the current [P02](../ring-1.md#p02) rule.
Check the fade boundaries, 59/60, 67/68 and 71/72 against the table,
then request the same pictures out of order. Reopen a successful cut
without the script. Refusal must preserve the last accepted drawing
and timeline. Every revision must keep the punchline drawing identical.

### Six decisions before implementation

| Decision | Starting position and reversal test |
| --- | --- |
| Without it | Use the calculation above. Let a second author revise it before showing a proposed helper. Record any missed cue or repeated hand repair. |
| Ship | Start with a worked example. A second independently motivated production must expose a recurring cost before shared support. A missed deadline alone may justify only a check. |
| Layer | Try timing arithmetic in ordinary Python. If preparing the right times is easy but applying them safely fails, isolate that failure against P02. Keep the edit and the cut with the film. |
| Name | Compare what authors predict from “together”, “after” and “sequence”. Ask whether “after” follows the last item listed or the last to finish. Test confusion with a sequence of shots. |
| Ergonomics | Sketch named start and end times versus grouping actions in story order. Ask an author to find the first readable frame, move only the pop and explain the one-frame refusal using the installed surface. |
| Redesign | Replay the [click](five-edits.md#relative-timing-and-easing) and [interrupted fade](compatibility.md#why-the-recipes-stay-experimental). Compare a helper with revising track construction or removing a redundant recipe. Require a migration example if existing calls change. |

Keep a worked example if ordinary values are equally useful. A second
reason to coordinate actions warrants a library comparison.

## Timing trial

**M5A · 16 December 2026 · Private build `0.9.9.dev2` · [D31](domain-ledger.md#d31)**

For one follow-up, use the [calculation above](#the-control). A second
coding agent checked it and a version that names the intervals. The
two alternatives differ in how the author finds the start.

```python
from typing import NamedTuple

class Span(NamedTuple):
    start: int
    end: int

def named(pop, rattle_frames, pause):
    rise = Span(pop, pop + 12)
    rattle = Span(pop, pop + rattle_frames)
    start = max(rise.end, rattle.end) + pause
    title = Span(start, start + 8)
    if title.end + 4 > 60:
        raise ValueError(f"short by {title.end + 4 - 60} frame(s)")
    return {"rise": rise, "rattle": rattle, "title": title}
```

Naming the spans helps when the artist also needs their endpoints for
the motion. The third version computes the same endpoints from the
order of the actions. It checks the reading time before building a scene.

```python
from nothing.timing import beat, parallel, sequence, wait

jump = parallel(beat("rise", 12), beat("rattle", 18))
times = sequence(jump, wait(4), beat("title", 8), wait(4)).at(24, by=60)
start, full = times["title"]  # 46, 54
```

### What ran

The [private build](compatibility.md#what-an-author-can-depend-on)
passed 36 unit, six example, three distribution and six native tests
per interpreter on Python 3.11 through 3.15. The scripts from the
source archive ran against the installed wheel outside the checkout.

* **[Perfect toast](../../../sdk/python/examples/toast.py).** All three
  versions matched the six rows. Applying the same drawing code gave
  byte-identical opening drawings for each legal take. N4 on Apple M4
  Pro with Metal and Georgia passed strict rendering of 110 ordered
  requests and 70 seeks. Each seek returned the same PNG. The title
  crop had nine distinct states across its eight-frame fade, held
  through 60 and cleared at 68. The cut and punchline stayed identical.
  The late edit failed before creating a folder or changing an accepted
  one. The [consumer tests](../../../sdk/python/examples/test_recipes.py)
  and [native checks](../../../sdk/python/examples/test_native.py) retain a
  repeatable subset.
* **[Postcard](../../../sdk/python/examples/postcard.py).** Three seeds
  bounce for 24 frames each. The middle one's start moves from 6 to 20.
  All three flowers bloom at 44 instead of 36. Frame 40 changes while
  0 and 95 match. Here a branch contains its own wait. The plain
  alternative is `max(24, delay + 24, 12 + 24)`. It repeats the timing
  calculations needed to draw each bounce.
* **[Twist](../../../sdk/python/examples/twist.py).** Twelve staggered
  quarter turns finish at 49. The stack turns back once. Frames 0 and
  71 match exactly. An ordinary list of pairs and a maximum over its
  ends also work, with no need to name the tiles.
* **[A misplaced pause](../../../sdk/python/tests/test_timing.py).** Try
  a 12-frame lift followed by six frames of settling alongside a
  20-frame shake. With start 24, then four frames of rest, eight for
  the title and four for reading, the correct finish is 60. Moving the
  settle after the join gives 66. Both expressions are valid. The
  deadline exposes the mistake. Only the author knows which was intended.

### Six decisions after the trial

| Question | Decision |
| --- | --- |
| Without it | Use offsets for a common shift and a maximum for one join. The controls missed no cue. Prefer named spans when the drawing needs both endpoints. |
| Ship | Keep [the optional module](../../../sdk/python/src/nothing/timing.py) in the private trial. These are constructed briefs from one study. Withdraw the helper if a separate production revises a nested action as easily with pairs and a maximum. No public promotion. |
| Layer | A Python library computes local frames. Tracks, placements and rendering stay with their existing owners. The plan never enters NCF. Change the script and regenerate to move dependent keys together. |
| Name | A fresh coding agent searched for “parallel”, “after both”, “delay”, “hold” and “validate”. Keep `parallel` and `sequence` under `nothing.timing` for the trial. `wait` reserves time. `hold` already means stepped interpolation. Confusion with a shot sequence remains untested with artists. |
| Ergonomics | With only the installed guide and help, the agent adapted the pattern to a shutter and bell. It predicted a fully visible sign at 44, then 54, then 56 and the one-frame refusal at 27. The guide now shows the exit and deadline. This tested adapting a close example. Repeated motifs still require unique names. |
| Redesign | The four earlier click checks still passed. Rebuilding the interrupted sign fade gave the same NCF as M4B. Keep direct tracks, `during` and the existing cut. A single title can use one four-key track. A shared exit can use a parent. No caller migration or new primitive. |

The [installed guide](../../../sdk/python/README.md#follow-the-last-action-to-finish)
and examples cover the optional import. To remove the experiment from
Perfect toast, pass the result of `named` to `opening` and remove the
unused timing import. Existing saved projects need no change.

## Paths and strokes

**M5B · 16 December 2026 · Private build `0.9.9.dev3` · [D20](domain-ledger.md#d20)**

**Delivery r1.** Send a courier from the bakery to the house. Close
the north bridge. The new route must carry the arrow, moving stripe and
two bridge markers. Deliver once at the original time and once at the
original speed. The recipient should be able to change the route in the
saved drawing without running the script.
[Run the examples](../../../sdk/python/examples/README.md#draw-a-route-write-a-note-loop-a-comet)

### Distance or progress

The [earlier control](tools-authoring.md#draw-on) shared two sets of
keys in a sketch. [Route Card](../../examples/route-card/route.nothing)
does this in NCF. A consumer of the previous wheel could handwrite that
file or compute positions in Python. Baking positions leaves the
recipient with an extra set of coordinates to repair.

For an independent native control, draw an open line through (0, 0),
(120, 0), (120, 160). Reveal it over 24 frames. Extend the last point
to (120, 240). At frame 18, 75% of 280 is 210 units and 75% of 360 is
270 units. The arrow moves from (120, 90) to (120, 150). Multiplying
**both** endpoints by 280/360 keeps the earlier distance, leaving some
route untraveled at 24. Scaling just the stripe left the arrow 60 units
ahead. All four files passed native validation. These are legal
independent animations.

In [the film](../../../sdk/python/examples/delivery.py), both takes must
reach the house. Delay the last key when preserving speed. The arrow
faces the tangent. The bridge markers stay at vertices, independent of
how far the courier has traveled. Travel starts at 8.

| Edit | Local units | Units per frame | Nose at frame 38 | Arrival |
| --- | ---: | ---: | --- | ---: |
| North bridge | 1200 | 20 | (640, 160) | 68 |
| South bridge at the same progress | 1440 | 24 | (640, 520) | 68 |
| South bridge at the same speed | 1440 | 20 | (520, 520) | 80 |

The film sums straight segment lengths in local space. That calculation
would be wrong for Bézier control points. N4 measures the rendered
contour for [trim](../../../ncf/spec/contour-trim.md#directed-contour-and-distance)
and [attachment](../../../ncf/spec/attached-drawables.md#locators).
The SDK exposes no path measurement service.

### What survived the edit

* **Delivery.** Editing just `points` on the saved polyline via the
  native editor produced the same bytes as the second take. The
  timeline stayed intact. The [native tests](../../../sdk/python/examples/test_native.py)
  compare the reopened frames with the Python drawing out of order.
  A separate test uses a flag that extends forward so it cannot hide
  a short stroke. It compares the visible part and orientation against
  independently placed geometry. Width and color interpolate on the
  selected stroke while the casing stays fixed.
* **[Hello](../../../sdk/python/examples/hello.py).** A pencil follows a
  cubic path at a constant writing angle. It lifts after the last key.
  Moving that key from 72 to 62 moves the underline from 76 to 66.
  The start and finish pictures agree, the middle changes. The existing
  [timing trial](#timing-trial) reserves room for the underline.
* **[Orbit](../../../sdk/python/examples/orbit.py).** A closed path holds
  six strokes of different widths and lengths. Negative trim starts
  put the tail across the seam from the first frame. The timeline
  ends before frame 72. Sampling the standalone drawing there matches
  frame 0 exactly.

### A corner exposed a renderer bug

Draw a line 53 units to the right and 47 down. Run both tracks from
0 to 1 over 100 frames. At frame 53 the stripe reached the bend while
the flag still pointed right. Rounding the fraction to single precision
before multiplying by the contour length put the flag just short of the
turn. The [N4 resolver](../../engine/src/render/ncf/attach.rs) now wraps
closed paths and multiplies by length before rounding the distance.
The [raster tests](../../engine/src/render/ncf.rs) check the nearest
distinct distance before the turn, the turn itself and a position just
before a closed seam after 1,048,576 laps. Both tests failed on the
previous code. The fix requires rebuilding N4.

The release CLI on macOS with Metal turned the flag down at bends at
50%, 53% and 60%. A fresh install of the private wheel reproduced the
six editable projects byte for byte. All six strict exports matched the
original RGBA hashes on the same build and machine. Each Python version
from 3.11 through 3.15 passed 65 SDK checks, including ten native tests.
The N4 checks passed with 77 format tests, 132 editor tests and 67
renderer tests in `render::ncf::tests`.

### Six decisions for contours

| Question | Decision |
| --- | --- |
| Without it | Native markup already keeps the geometry editable. Python had no equivalent authoring calls. Independent position keys lose the dependency at handoff. |
| Ship | Keep [the contour operations](../../../sdk/python/README.md#follow-a-contour-experimental) experimental. Two explicit calls with one set of keys matched a local `draw_on` wrapper byte for byte at two durations, before and after a reroute. Omit the wrapper. |
| Layer | Drawing creates geometry and paint, the evaluator measures and orients them, and the film chooses a speed or a deadline. This exercises [P01–P03](../ring-1.md#p01). |
| Name | A fresh coding agent looked for stroke trim, follow path and loop duration. It found `stroke` and `attach` through the wheel guide. Try the same vocabulary with an artist before settling it. |
| Ergonomics | The agent made a running track and turned the stripe into a trailing eighth lap. Retiming 48 to 36 frames required rebuilding the keys and cut. `set_key` edits a value at an existing address. This was a constructed task using the installed interface. |
| Redesign | Preserve independent tracks. A two-call helper left the first write on a draft when the second property already had a track. Build on a fresh draft and freeze on success. Reopen pairing if artists need one saved retiming control across several dependents. |

## Camera and framing

**M5C · 16 December 2026 · Private build `0.9.9.dev4` · [D37](domain-ledger.md#d37) · [D38](domain-ledger.md#d38)**

**Wide to close r1.** Follow a van along the coast. Cut to the puppy
in the window, then back to the road. Delay the first cut by half a
second. Keep the van, both moving views and “Are we there yet?” on time.
An editor receiving the drawing should be able to make the same change.
[Run the three films and their revisions](../../../sdk/python/examples/README.md#cut-to-a-close-up-pick-a-subject-follow-a-fish)

### How far do groups get us?

In [the train comparison](direction/README.md#2-move-a-train-carry-a-badge-and-push-in)
a group can push in while its sibling stays fixed. To test an actual
cut, use a 480 × 96 viewport and a 24 fps scene. At scene frame *t* the
actor is at x = 120 + 4t. The two views are centered at 240 + 2t and
432 − 2t. With unit zoom the screen position is 240 + actor − center.
Start in the first view and cut to the second at 24, then try 36.

The control used the previous wheel for groups and a hand-authored
[NCF selector](../../../ncf/spec/spatial.md#cameras) for the reference.
An outer scene held the reference badge. Render at 48 fps from scene
frame 0 through 60, including both ends. Compare all RGBA values at
121 instants per take, with a stationary badge at x = 30.

| Construction | Work to delay the cut | Samples matching the reference over both takes |
| --- | --- | ---: |
| One linear pan, adjacent keys at cut − 1 and cut | Change the two keys and both values | 240/242 |
| Continuous pan plus a held jump on a child | Recalculate three keys on two tracks | 242/242 |
| Two pans, switch group opacity | Change both visibility keys and maintain two copies of the actor | 242/242 |
| Two named views on one world | Move one held selector key | 242/242 |

Every approach passed at whole frames. At 23½ the first view should
still put the actor at 167. A linear jump put it at 119. At 35½ the
delayed take gave 167 instead of 191. An exact group construction is
possible. Named views keep the same answer while preserving two
independently editable pans. The [native consumer checks](../../../sdk/python/examples/test_native.py)
also sample a cut on half frames, a return to wide and a rolled view
whose subject began outside the viewport.

### What the edits changed

| Short | Change | Different 24 fps frames in a 96-frame film |
| --- | --- | --- |
| [Coast](../../../sdk/python/examples/coast.py) | Cut at 48 instead of 36, return at 78 | 36–47 |
| [Shelf](../../../sdk/python/examples/shelf.py) | Push toward the mouse and magnify by 3.45 instead of framing the cat at 2.55 | 9–95 |
| [Reef](../../../sdk/python/examples/reef.py) | Remove the roll and keep both pan tracks and zoom | 13–67 |

Changing one selector address in the reopened drive produced the exact
files of the later take. The camera and actor tracks stayed intact.
The caption lives in its own scene on V2. The 362 × 50 region containing
the lettering matched the standalone card on all 52 visible frames of
each take. A sibling **inside** the drive would see the drive's camera.

The van and window camera use the same list of positions. Once saved
they are separate tracks. Changing the van alone leaves the camera on
its old path. The two other films need no cuts. Both show how much a
single view can change without touching the artwork.

### Six decisions for framing

| Question | Decision |
| --- | --- |
| Without it | Group transforms remain useful for moving one layer. The recut justified exposing the existing native selector. |
| Ship | Keep [named 2D cameras and cuts](../../../sdk/python/README.md#cut-between-moving-views-experimental) experimental. The trials needed no new file syntax or evaluator changes. |
| Layer | [P01 and P02](../ring-1.md#p02) cover views and scalar tracks. The held selector changes one scene's view. The timeline still owns placement and caption composition. |
| Name | `scene.camera` declares a view. `scene.cut(to=window, at=36)` switches to a handle in that scene. Document the difference from trimming a clip. |
| Ergonomics | A coding agent using the installed guide cut to a moving ball at 22, then at 28. It predicted the six changed frames and the return at 48. The original attempt sampled past the last key. The guide now explains why freezing a value cannot extend standalone preview duration. |
| Redesign | Keep target choice, lead room and acceleration local. Reopen tracking if an independent edit to the subject must move the saved view. Test a framing helper when changing aspect ratio requires repeated corrections to subject bounds or margins. |

All six strict exports reproduced from the extracted kit on the same
Apple M4 Pro with Metal. Each Python version from 3.11 to 3.15 passed
79 SDK checks including 14 native tests. N4 passed 77 format, 132
editor and 67 renderer tests. The trial addresses 2D framing. Optical
focus, motion blur and artist usability remain untested here.

## Transitions and shot composition

**M5D · 16 December 2026 · Private build `0.9.9.dev5` · [D33](domain-ledger.md#d33) · [D39](domain-ledger.md#d39)**

[Camp](../../../sdk/python/examples/camp.py) has one instruction for the
editor. Let the day turn to night over half a second, keeping the fire
moving and the cut on the same beat. Both shots occupy 48 frames in
the edit. Keep the next scene at frame 96.

The [OpenTimelineIO range examples](https://opentimelineio.readthedocs.io/en/latest/tutorials/time-ranges.html)
distinguish the available material, trim and visible range including
transition handles. In [Remotion’s TransitionSeries](https://www.remotion.dev/docs/transitions/transitionseries)
an overlap reduces the combined duration of the sequences. Both models
can express the picture. Here the author has already picked the cut,
so the trial borrows material from outside the trims.

### Keep the cut fixed

| 24 fps version | Day in the film | Night in the film | First night source frame | Length |
| --- | --- | --- | ---: | ---: |
| Hard cut | `[0,48)` | `[48,96)` | 6 | 96 |
| 12-frame dissolve | `[0,54)` | `[42,96)` | 0 | 96 |
| 10-frame dissolve | `[0,53)` | `[43,96)` | 1 | 96 |

At film frame *f*, day always reads *f* and night always reads *f − 42*
when visible. An author using ordinary [sequences](../../../ncf/spec/sequences.md)
can calculate both ranges, the new in-point in seconds and both opacity keys.
The [experimental edit](../../../sdk/python/README.md#layer-editable-shots-experimental)
keeps the original placements and takes the length in frames.

With 53 available frames of day, the first extension needs six and has
five. The trial reports `outgoing day short by 1 frame` before touching
either placement. The shorter dissolve fits. `frames=0` restores the cut.
The [failure checks](../../../sdk/python/tests/test_edit.py) include an
incoming shortage and two transitions competing for a short middle shot.
Source length is an author declaration. A drawing's last key alone
cannot tell us which frames the director will accept.

### Why one picture stays opaque

An independent hand-authored control used 160 × 90 scenes, each with
a 16 × 12 marker moving two pixels per frame in opposite directions.
At 48 samples per second, all 192 pictures per take matched the expected
blend of the separately rendered sources for both 6- and 12-frame ramps.
These checks cover encoded RGB on the tested renderer.

At 50% opacity, fading **both** shots over black gives the incoming
picture half the weight, the outgoing picture a quarter and black the
remaining quarter. For backgrounds (240, 48, 24) and (24, 96, 240) this
gave (72, 60, 126). Keeping day opaque under night gave the intended
(132, 72, 132). The [native example tests](../../../sdk/python/examples/test_native.py)
check the moving markers and backgrounds at 47½ and 48 and repeat the
midpoint after seeking back.

The shortcut therefore requires an even length, matching full canvases,
explicit opaque backgrounds, untouched placement properties and two
consecutive layers meeting at the cut. An artist can still animate
the drawings inside the shots. For transparent or moving layers, place
them directly and choose the opacity tracks for that composition.

### Reuse one source in two layouts

[Run three comparisons](../../../sdk/python/examples/README.md#dissolve-swap-callers-and-match-a-cut).
Each row compares all 96 frames of two strict renders.

| Short | One change | Different frames, inclusive |
| --- | --- | --- |
| [Camp](../../../sdk/python/examples/camp.py) | Replace the 12-frame dissolve with a hard cut | 43–53 |
| [Call](../../../sdk/python/examples/call.py) | Swap the fox and bunny at frame 60 instead of 48 | 48–59 |
| [Pool](../../../sdk/python/examples/pool.py) | Slide the pool in over the doughnut instead of cutting between the rings | 37–59 |

At frame 42 night is invisible. At frame 36 the sliding pool is still
outside the frame. Both edits leave their first overlap sample unchanged.
The director lined up the two rings. Whether the cut reads as a match
after reframing remains an open judgment.

For Call, render two controls with the fox big for all 96 frames in one
and small for all 96 in the other. Both speakers always start at zero.
Compare each swap against the corresponding split of those controls.
All 192 pictures matched. Opening `fox.nothing` directly and changing
its backdrop once updated frames 15 and 76 in the full and inset views.
`main.nothing` stayed byte-identical. The timeline lists the parent.
Edit a nested drawing by opening the child separately.

### Six decisions for shot composition

| Question | Decision |
| --- | --- |
| Without it | Timeline rows suffice for adjacent cuts. Hand-authored sequences also work for overlays. A recut requires coordinating source windows, coverage and opacity. |
| Ship | Trial [`nothing.edit`](../../../sdk/python/README.md#layer-editable-shots-experimental) internally for timed drawings at a common frame rate. Keep the slide, inset layout and match cut in examples. |
| Layer | [P06](../ring-1.md#p06) maps time. [P02](../ring-1.md#p02) supplies placement tracks. The editorial library checks spare frames. N4 paints the result using existing NCF semantics. |
| Name | `Shot` names reusable material. `Composition.place` returns one use. `dissolve` takes two uses because each cut has its own available handles. `scene.cut` still switches cameras within one drawing. |
| Ergonomics | A coding agent using the installed guide made a 72-frame film with an eight-frame dissolve at 32. Only frames 29–35 changed. With three incoming spare frames, refusal preserved both the hard cut and a previously tried six-frame ramp. Method help now states the half-length rule. |
| Redesign | Keeping the timeline separate cost the reader an extra step. Revisit a shared writer if a second project needs the same agreement on tracks, markers and duration. Revisit blending when partially transparent moving shots must preserve coverage. |

The extracted kit rebuilt all six projects byte for byte. The six
strict exports reproduced their frame hashes on Apple M4 Pro with Metal.
Python 3.11 through 3.15 each passed 94 SDK checks including 17 native
tests. N4 passed 77 format, 132 editor and 67 renderer tests.
The trial covers picture editing with frozen drawings. It leaves
mixed rates, imported movies and audio transitions open.

## Text choreography

**M5E · 16 December 2026 · Private build `0.9.9.dev6` · [D05](domain-ledger.md#d05) · [D22](domain-ledger.md#d22) · [D40](domain-ledger.md#d40) · [D41](domain-ledger.md#d41)**

Should a hidden word reserve space? In a greeting it helps to see the
first word in its final position while the second fades in. On a train
title, the whole line should recenter each time the station changes.
In a caption, a pause can leave two words visible with neither lit.
[Try the three edits](../../../sdk/python/examples/README.md#animate-a-greeting-change-a-stop-and-time-a-caption).

[After Effects](https://helpx.adobe.com/after-effects/desktop/animating-text/text-animation/animating-text.html)
distinguishes changing source text from selecting characters for
animation. Here the writer supplies the exact copy and spans.
[Remotion's caption pages](https://www.remotion.dev/docs/captions/create-tiktok-style-captions)
group tokens using a time window. In this trial an editor explicitly
chooses which occurrence of a repeated word starts a page.

### Delay an entrance

In [J04](jobs.md#j04-delay-one-beat-of-an-editable-title), change
FIELD NOTES to FIELD GUIDE and move only the second fade from 6–14
to 8–16. The previous and current wheels produced identical files
for each version. Patching just the literal word and the two frame
addresses in the first file also yielded the revised bytes.

| Peak alpha in a word, out of 255 | FIELD | NOTES | GUIDE |
| --- | ---: | ---: | ---: |
| 10 | 255 | 128 | 64 |
| 43 | 128 | 128 | 128 |
| 46 | 0 | 0 | 0 |

A separate author using the previous wheel faded two repeated words
and a mixed-script name with a short loop. [Good morning!](../../../sdk/python/examples/morning.py)
uses the same approach and a group exit at 76. The second word gets
16 frames to grow and settle. The existing timing tool accepts a start
at 60 and rejects 61 before any file is written. These cases leave
little work for a dedicated title scheduler.

### Change copy in place

Hold type size fixed to isolate the change. Both constructions below
use the same centered 72-unit line in Apple SD Gothic Neo.

```python
stops = [(0, "서울  Seoul"), (32, "대전  Daejeon"), (64, "부산  Busan")]

# Previous wheel, one complete label per interval.
for (start, name), end in zip(stops, (32, 64, 96)):
    during(scene, start=start, end=end).text(name, **style)

# Trial, one label with three editable keys.
stop = scene.text("", **style)
stop.value.hold(stops, fill="freeze")
```

Take each route separately and repeat via 대구 Daegu. Each pair
matched at all 134 samples from frame 0 through 64 in half-frame steps
and five repeated seeks. At a constant size the timed groups suffice.
One value track keeps the design in one place and gives the recipient
one address for a copy change. In [Night Express](../../../sdk/python/examples/express.py)
the size track continues through all three names. Patching the second
key in N4 produced the exact bytes of the alternate Python take.

[The native test](../../../sdk/python/examples/test_native.py) also changes
only the number in “Gate 8 open”. The old copy at 11½ and the new
copy at 12 matched independently centered plain lines. A new coding
agent used the installed guide to change $24 to $105 on a ticket.
The number kept its own size pulse. An initial single-key attempt
failed. The printed guide now shows how to key one persistent change.

### Give one word room

Changing the fill preserves the word's advance. Changing its size
asks the reader to shape and position the line again. Test inheritance
by taking the line from 30 to 54 over 24 frames. Override one word
with size keys (8, 38), (12, 62), (16, 46). The word returned to the
unmodified line at 16 and matched it at 20 and 24, including a seek
back to 16. Freezing 46 would have lost that relationship.

In an independent control, three fades on “한서아 SEOA HAN” left all
settled words unchanged at each of 13 frames. The installed Apple SD
Gothic Neo regular face matched the same face isolated in a manifest.
Splitting “AV” into two spans retained kerning. Two shapes positioned
using isolated advances changed 1,637 pixels. In Helvetica, splitting
“fi” between two fill owners passed project validation and failed
strict rendering because the glyph crossed that boundary. Keep whole
words together and check a rendered frame. This trial provides no
general glyph selection or measurement operation.

### Keep the second wait

[Don’t blink!](../../../sdk/python/examples/blink.py) uses four timed words
and two explicit breaks. Remove the break before the second “Wait…”.
During frames 16–21 the joined page stays visible without a highlight.
The separate pages leave a blank. In both versions the second highlight
starts at 22 and “blink!” grows as the cat closes its eyes at 67.
The previous-wheel control found that flattening a transcript still
passes if a valid break names the wrong occurrence. Check page
membership as well as [all four cue intervals](../../../sdk/python/examples/test_recipes.py).

| Original and revision | Different 24 fps frames, inclusive | What stayed the same |
| --- | --- | --- |
| Morning → sunshine, 16 frames later | 1–87 | Shared exit and illustration. Centering accounts for the new width before the word appears. |
| Daejeon → Daegu | 32–63 | First and final stops, type motion and train |
| Separate waits → one page | 0–36 | Both highlight intervals, warning, cat and bee |

### Six decisions for text

| Question | Decision |
| --- | --- |
| Without it | Timed groups can swap complete labels. Repeating a prefix and suffix across labels complicates edits. Separate shapes also risk losing shaping across boundaries. |
| Ship | Trial [held copy and animated size](../../../sdk/python/README.md#change-a-word-in-place-experimental) on text and spans. Retain the existing caption recipes. Keep emphasis, entrance and pause choices local. |
| Layer | [P02](../ring-1.md#p02) supplies the tracks. [NCF text](../../../ncf/spec/text.md) defines ownership and inheritance. N4 lays out the sampled result. |
| Name | `value.hold` changes the literal string. `size.linear` and `size.hold` take absolute font sizes. `fill` on the span controls ink. The track's `fill="freeze"` controls the last key. |
| Ergonomics | Use a single leaf for replacement. Once the line holds spans, key the changing span. A group owns the shared exit. Use two keys for a permanent switch and keep separators in the supplied copy. |
| Redesign | Preserve the existing property rules. Revisit single-key switches across all discrete properties if authors repeatedly miss the opening key. Revisit selectors when an actual job needs a shaped range that authors cannot choose themselves. |

All 576 strict frames were compared in pairs. Each project rebuilt
byte for byte from the extracted kit and reproduced its export hashes
on Apple M4 Pro with Metal. Python 3.11 through 3.15 each passed 107
checks including 20 native cases. N4 passed 77 format, 132 editor,
67 renderer and two additional text tests. Host fonts and scripted
captions limit the evidence to these inputs. No speech alignment,
automatic pagination or cross-platform font match was tested.

### RALLY

**M5E follow-up · 16 December 2026 · Same private build.**
[RALLY](../../../sdk/python/experiments/rally/README.md) is a fictional
club opening. The previous shorts use text to greet, label and caption.
Here the letters take the impact, rotate and rebound. Review the
12-second spot twice, once at 1920 × 1080 and once at 1080 × 1920.

| Action | Construction | What needed art direction |
| --- | --- | --- |
| READY? | Give individual capitals a common baseline and compress them as the ball lands. | Positions for this word and the two extra lines in portrait |
| SERVE | Use a short canvas as a moving strip and [place the same shot](#reuse-one-source-in-two-layouts) with several in-points. | Timing of each strip and the number of repetitions |
| SPIN | Lay out four capitals along a circular arc, then turn whole rings in opposite directions. | Optical spacing, rotation and clear space around the center |
| SMASH | Offset repeated impressions of the same word as it springs back. | The shape and timing of the trail |
| RALLY | Clear the surrounding rows to leave the mark. Held copy and size keys reveal the opening line. | The two lockups have different spacing. Both finish on the same cue. |

**Change SERVE to DRIVE.** The source drawing is one strip tall.
Moving its text vertically with hold keys presents successive crops.
Each placement selects a crop through its in-point and moves on the
parent clock. A single source edit changed all 12 horizontal strips in
the wide shot at 168. In portrait, six strips repeat three times.
All 18 changed. Frames 0, 119, 240, 495, 602 and 719 matched before
and after. Seeking back to 168 repeated the same picture in both edits.

**What the SDK still leaves to the author.** These capitals have
hand-tuned advances. The independent letters do not preserve shaping
for arbitrary copy. A change of language or typeface would require
another layout pass. For the next trial, replace a word on the wheel
without touching the letter positions. Compare supplying positions
from the project with asking the reader for shaped runs.
Keep this composition as an [example](../../../sdk/python/experiments/rally/rally.py).
The evidence supports no new text preset or general glyph selector.

The installed wheel rebuilt both projects byte for byte on Apple M4
Pro. Each strict Metal export delivered 720 frames and 576,000 stereo
sample frames of effects at 48 kHz. The orientation-specific cover
references the same title seen at 630. The vertical cover was exact.
In the wide cover 42 edge pixels differed by one 8-bit channel step
around the right paddle. The sequence adds a compositing boundary.

## Kinetic typography

**M5E.2 · 16 December 2026 · Private build `0.9.9.dev7` · [D25](domain-ledger.md#d25) · [D42](domain-ledger.md#d42) · [D43](domain-ledger.md#d43)**

**Rename the market.** [BLOOM](../../../sdk/python/examples/bloom.py)
opens flowers inside the two O's. Change the name to BLOSSOM. The
flowers must follow their letters, the moving stamp must still fit three
copies and the announcement between them must stay intact.
[Run both edits](../../../sdk/python/examples/README.md#move-type-along-a-curve).

### Measure a headline

[RALLY](#rally) paid for optical spacing in its own source.
For a static word, one `scene.text` is still the best control. For
independent motion, the previous wheel could put each capital at the
center of an equal slot. We fitted the pitch to the ink width of the
original title using the first and last letters' side bearings, then
centered the replacement with that pitch. These are resting widths
in pixels with Helvetica Neue 900 at size 180.

| Rename | Fixed pitch | New word in slots | Whole line | Measured pieces |
| --- | ---: | ---: | ---: | ---: |
| SPIN → SWIRL | 81⅔ | 412 | 465 | 465 |
| BLOOM → BLOSSOM | 101 | 710 | 701 | 701 |

The last O and M touched on the second slot layout. The whole line
left 11 clear columns. The [earlier editor probe](five-edits.md#text-measurement)
can read an advance with spaces. Width alone cannot recover positions
or tell an author whether the two letters in a ligature can come apart.

The optional [N4 query](../../cli/README.md#measure-one-line-experimental)
shapes one line and checks each piece on its own. The [native tests](../../engine/src/render/ncf/text/measure.rs)
compare glyphs, scales and positions with the painter and reject a
contextual substitution. Both Python groupings matched the whole
line's dark pixels in 11 samples at a gray threshold of 128, including
`AV`, `fi`, a combining accent and leading and trailing spaces. Raster
edges can differ. SWIRL had 290 differing gray values before thresholding.
Neither pixel identity nor layout across machines follows from these checks.

### Select the pieces

```python
from nothing.typography import measure

line = measure("BLOSSOM", font="Georgia", size=180, weight=700)
letters = line.draw(scene, at=(960, 640), anchor="middle", fill="white")
for letter in letters:
    if letter.text == "O":
        letter.group.scale_y.linear([(0, 1), (8, .4), (18, 1)])
```

The opening uses each O's measured center. The final subtitle uses
`by="word"` so MARKET springs up six frames after FLOWER. Each
nonspace stretch becomes one movable group. Spaces still occupy their
measured width. An existing group already handles a manually set line.

[After Effects selectors](https://helpx.adobe.com/after-effects/desktop/animating-text/text-animation/animating-text.html)
separate the target from the animation. [GSAP SplitText](https://gsap.com/docs/v3/Plugins/SplitText/)
offers groups an author can iterate. Here Python filters or slices a
tuple. The reader decides which source bytes form a drawable cluster.
Keep the M5E [copy and size tracks](#change-copy-in-place) for a line
that must reflow after an edit inside the saved scene.

### Rename the record

[Vinyl](../../../sdk/python/examples/vinyl.py) is the smaller test. In
both SPIN and SWIRL the arc runs from −⅛ to +⅛ of a lap. The name
crosses the seam at noon, reaches the right at frame 12 and returns
to the exact opening image at 48. Following the midpoint idea from
[SVG text on a path](https://www.w3.org/TR/SVG2/text.html#TextPathElement),
each group attaches at the center of its measured advance. NCF supplies
the [contour point and tangent](../../../ncf/spec/attached-drawables.md).
The chosen interval distributes the centers. Letter size stays with
the author. BLOOM narrows the stamp letters to keep their serifs apart.

### Six decisions for kinetic typography

| Question | Result |
| --- | --- |
| Without it | Keep one text node for an intact word. Hand-tune individual positions for a fixed mark. A copy change then needs another spacing pass. |
| Ship | Keep [measure, draw and follow](../../../sdk/python/README.md#move-the-letters-experimental) experimental. Withdraw the split for any face that fails the native comparison. |
| Layer | N4 owns shaping and reports advances. Python constructs groups or attaches them to existing contours. The film owns the spring, fit and flower positions. A second reader independently chose Measurement and Evaluator, Construction and Library, Attachment and Library. |
| Name | A fresh coding agent first looked for `text.on_path(circle)`. The installed guide led it to `measure(...).follow(...)`. The guide already used this rename, so unaided discovery remains open. |
| Ergonomics | The agent kept the arc and timing on the first attempt. Drawing the circle took four cubic segments. In BLOOM a constant baseline offset took two identical keys. Check both costs in another production. |
| Redesign | Keep the four core exports and the file format. A new spelling or face requires measuring again. Live reflow of movable parts, mixed fonts, other scripts and line breaking remain open. |

Both 480-frame timelines passed strict Metal review on Apple M4 Pro.
Frames 131 through 280 matched across edits, including the full
138-frame middle shot. Both covers reference 420. Each differed by one
channel step at 25 pixels through the additional sequence. Rebuilding
from the extracted kit reproduced both projects and export hashes.
Python 3.11 through 3.15 each passed 120 checks, including 23 native
cases. N4 passed 77 format, 132 editor, 67 renderer and four text tests.

## Character performance

**M5F · 16 December 2026 · Private build `0.9.9.dev8` · [D34](domain-ledger.md#d34) · [D44](domain-ledger.md#d44) · [D45](domain-ledger.md#d45)**

[Miso in the photo booth](../../../sdk/python/examples/README.md#catch-a-blink)
has a fixed shutter at frame 70. Miso blinks twice. Move the second
blink by six frames to change the photograph. Keep the first blink,
the paw, the moving clouds and the sound in place.

| Edit | Where to make it | What persists |
| --- | --- | --- |
| Make both blinks more expressive | Change an ear key on the action track | One property key in the drawing |
| Postpone just the second blink | `second.start += 6` before freezing | One play in the drawing, visible in every use |
| Let only the right cat blink late both times | `right.delay("blink", frames=6)` | One performance on that placement in the parent |
| Revise a drawing received from someone else | Resolve the action and check the expected starts before a native patch | Only the selected start in the current file |

### Select the second wave

The control used [Wren](../../examples/wren/README.md#delay-the-second-wave)
and the installed dev7 editor. Changing the unique `184f` play to
`190f` in a copy works. A fixed child address `[0, 1]` works too,
until another valid action with the same starts precedes the wave.
The same address then changes the idle action. The result passes
validation and all 18 sampled pictures match the unedited film.

An exact check of the whole wave declaration works for known bytes.
[The local recipe](../../../sdk/python/examples/retime.py) instead looks
up the current child address by action name and the two expected
frame starts in source order. It refuses a changed schedule or another
time spelling. It cannot identify a replacement that reuses both
the name and the starts. Leave revision checking and writing with
`n4.Project`. On dev8, the recipe reproduced the intended dev7 edits
byte for byte on both inputs. The timeline still says “Second wave
begins” at 184. Moving that marker would require a separate decision.

Across the nine control projects the first wave matched at 94.
At 210 the selected edit changed 6,395 pixels around the hand. Every
sample matched below the waist from row 750 onward. The pictures
agreed again at 262 and 287. All ten tracks kept their original keys.
In Miso the saved edit produced the same bytes as rebuilding the retake.

### Play a shared gesture

In [booth.py](../../../sdk/python/examples/booth.py) a nod, two ear turns,
eye height and two visibility tracks share one 12-frame action.
The quick play starts at 18 and runs at double speed. The second
starts at 66 or 72. Like a [Rive timeline](https://rive.app/docs/editor/animate-mode/timeline),
the gesture groups keyed properties with playback settings. The actual
clock, priority and release rules come from [NCF actions](../../../ncf/spec/performances.md#actions).

The dev7 Python control sampled each track at every authored frame of
each play, including the return pose. It wrote 120 ordinary keys.
Both 132-frame films matched the new versions within one channel step
on the 24 fps grid. The dev8 source keeps 26 local keys and two starts.
The [guide](../../../sdk/python/README.md#play-a-gesture-twice-experimental)
also worked on a traveling ball with one vertical track. All 17 native
requests matched expanded keys, including repeat and backward requests.

The retake changed one `begin` in `miso.nothing`. The two films first
differed at 67, matched during the flash at 71–73 and differed through
the print from 74 to 131. The cover and the 61 one-frame placements
of the print all reference the shutter sample. The two covers differed
from direct renders at one and two pixels respectively. The print holds
on the authored grid only. Between ticks each placement runs at normal
speed. Keep this workaround in the film pending an [exposure study](domain-ledger.md#d35).

### Direct one copy

In [twins.py](../../../sdk/python/examples/twins.py) both copies use
one source. A [saved performance](../../../ncf/spec/performances.md#saved-performances)
on the right delays both blinks. Against zero delay the left half
matched across all 96 frames and the right changed on 27. The
placement keeps its original end, so a late gesture can be cut off.

A fresh coding agent used the installed guide to direct two moving
robots. Both peaked at 10 and 30. With the right copy delayed, its
peaks moved to 16 and 36. Moving the second play by four more frames
gave 10 and 34 on the left, 16 and 40 on the right. All 336 base
positions in the three renders retained the same sway.

### Pass the wave through a crowd

**M5F follow-up · 16 December 2026 · Same private wheel.**
[Lucky cats](../../../sdk/python/examples/README.md#direct-fifteen-lucky-cats)
asks whether a delay on a copy can move just its middle wave.
One drawing function produces six coats. Fifteen placements per
section share those sources and vary three gestures independently.
At 40 the top left cat starts. The last seat joins at 68. At 100
everyone starts together. The alternative take synchronizes the
middle cue too.

The [director](../../../sdk/python/examples/lucky.py) splits each seat
at 40 and 96, keeping the in-point equal to the start. Applying the
wave delay to the middle placement also shifts Miso’s earlier solo
on that source clock. The first cut of the film exposed the end of
that solo again. Playing the solo from frame 4 at 6/5 speed releases
it by 24. Even with Miso’s 16-frame delay it releases by the cut at
40. Keep this constraint visible when trying other schedules.

The strict Metal renders differed only at frames 41 through 91.
Frame 110 matched the cover exactly. Extending the picture by one
sample for inspection reproduced frame zero at 168. The delivered
loop ends at 167. The example leaves a practical question for
[D45](domain-ledger.md#d45). Can one placement direct a single play
without having to check neighboring plays after every timing change?

### Six decisions for character performance

| Question | Result |
| --- | --- |
| Without it | Expanded keys work on a fixed grid. A regenerated drawing has to carry the schedule in Python. For a received file a guarded source patch suffices. |
| Ship | Trial reusable actions for group tracks and delays on a placed copy. Keep the two-play selector local. A library of expressions, rigs, fades and state machines remains outside this trial. |
| Layer | Python writes the existing NCF declarations. A second reviewer classified play scheduling as Placement with shared track bindings and the copy delay as Timing. They chose Library and Project for the construction and directing choices. The register assigns Format to both persisted promises because another reader must reproduce them. |
| Name | Keep the NCF words `action` and `play`. The reader found “gesture” in the starter and the placement delay in the installed guide. Prior exposure to N4 terminology limits this discovery result. |
| Ergonomics | A play handle identifies one start. A placement names the action on its frozen source. The robot author rebuilt the shot and composition after editing a frozen source. Try a longer edit before deciding whether replacement needs support. |
| Redesign | Ordinary property tracks, the four core exports, the editor and native evaluation stay intact. Each group property still accepts one track. A second independent performance on the same property would reopen that limit. |

**Later evidence.** [M6C](timing-composition.md#interface-decisions)
added explicit overlapping contributions. [One blink](film-toolkit.md#one-blink)
uses them to direct a single reply. A second approach preserves one
gesture by giving each play its own placement window.

The extracted kit rebuilt all three projects and reproduced their
export hashes on Apple M4 Pro with Metal. Python 3.11 through 3.15
each passed 132 checks, including 26 native cases. N4 passed 77 format,
132 editor, 67 renderer and four text tests. The authoring trial and
pixel checks leave artist usability open.

## Traditional animation and exposures

**M5G · D35 r1 · [Ride the night train](../../../sdk/python/examples/README.md#ride-the-night-train) · [Sheet guide](../../../sdk/python/README.md#hold-drawings-through-a-cut-experimental)**

Miso tries to keep both eyes open on the train home. Hold the yawn
another half second. The close-up, the moving city and the landing
on the pillow must stay on time.

The [OpenToonz Xsheet](https://opentoonz.readthedocs.io/en/latest/working_in_xsheet.html)
gives each layer a column against a common frame count. Harmony
distinguishes [changing exposure from duplicating artwork](https://docs.toonboom.com/help/harmony-27/premium/reference/menu/view/xsheet-view-menu.html).
Try one column at a time. Give the project the choice of which
other holds to shorten. Keep each drawing available for reuse.

### A stack of drawings

[Mochi’s hop](../../../sdk/python/examples/README.md#time-a-rabbit-hop)
isolates the timing decision. The artist supplies every intermediate
outline. Each of 24 transparent cels has one position on the page.
The camera and field stay still. At 24 fps, showing every drawing
once takes one second. Holding each for two frames takes two seconds.
A third cut spends six frames looking up and one on the first stretch.
It lasts the same two seconds.

The [native test](../../../sdk/python/examples/test_native.py) uses the
24 distinct frames on ones as its reference. Every one of the 96
frames across the other two cuts matched the corresponding reference.
Moving three frames from the first pose to the crouch made it begin at
10 while the launch stayed at 15. The SDK needs no interpolation,
anatomy or drawing duplication for this edit. A plain loop can place
the whole stack once. The sheet also answers which drawing is showing
at any frame and how much of it survives a trim.

### Cut into a hold

For three static drawings a running cursor and three placements
already work. In the previous wheel, durations of 2, 3, 1 and then
2, 5, 1 matched explicit frame lists on all 12 and 16 samples at
48 fps. The backdrop changed at film frame 4 while B stayed on
screen. Starting the list over at the cut put A back on screen.

```python
# Before. One lookup is cheap to write. Placing the tail this way
# creates five sequences and loses the authored hold boundaries.
cels = [a] * 2 + [b] * 5 + [c]
for frame, cel in enumerate(cels[3:]):
    film.place(cel, start=frame, duration=1)

# After. Keep the tail of B as one placement and C as the next.
from nothing.exposure import Sheet

sheet = Sheet([(a, 2), (b, 5), (c, 1)])
assert sheet.at(3) is b
for frame, duration, cel in sheet.spans(start=3):
    film.place(cel, start=frame - 3, duration=duration)
```

These are alternatives on a fresh film. The sheet keeps integer
starts in its own coordinates. A new film subtracts its in-point.
The [train](../../../sdk/python/examples/sleeper.py) instead cuts three
views on one continuous clock. It passes the view start as
`source_start` for the city and uses each clipped start directly
for the drawings. The camera move does not restart the scene.

| At 24 fps | Original | Longer yawn |
| --- | --- | --- |
| First blink from 16 | Lower, blink, lower for 2, 3, 1 | Same |
| Yawn starts at 64 | 8 frames | 20 frames |
| Cut at 67 | 5 frames left | 17 frames left |
| Drooping eyes | 17 frames from 81 | 5 frames from 93 |
| Pillow contact | 103 | 103 |

Both builds reused all 23 cat cels, 18 steam cels, three chalk
drawings and the window. Only `main.nothing` changed. Every native
frame was compared. Only 72 through 92 differed. The covers matched
142. At 48 fps the face crop (520,485)–(1040,827) held across the
half steps tested near the cut and changed at sample 144 or 168.
The bay crop (1470,570)–(1890,880) changed at every consecutive
sample tested there. The chalk contours and flecks cycle together
on threes in the film.

### Who starts a new pair

The steam holds through the odd cuts at 67 and 101. One drawing
covers 66 and 67. For a fresh drawing at the cut, start a new
sheet on the incoming shot. A ten-frame control on the prior wheel
compared two five-frame sources over a marker moving 12 pixels
per frame.

| Pairing rule | Visible source addresses |
| --- | --- |
| Pair each shot | A0 A0 A2 A2 A4 B0 B0 B2 B2 B4 |
| Pair the whole edit | A0 A0 A2 A2 A4 A4 B1 B1 B3 B3 |
| Slip B by one after forming pairs | B0 B2 B2 B4 B4 |
| Form pairs after slipping B by one | B1 B1 B3 B3 B5 |

The visible cut moved one frame when the whole edit was paired.
Reordered seeks and decoded exports agreed on marker positions.
The producer ran ten times for ten requests and seven for seven
scrambled requests, including repeats. An invalid batch made no
calls. Reopening saved cels needed no producer. For a regular
source, `frame // 2 * 2` on the chosen clock is enough.

### Separate the ink from the registration

A second control varied the outline of a vector E on twos and
three ink specks on threes. A group offset moved both with a
registration cross every frame. Three calls to `Sheet.at(frame)`
selected the values before constructing a static drawing.

In twelve frames, measuring relative to the cross gave outline
changes at 2, 4, 6, 8, 10 and ink changes at 3, 6, 9. The cross
moved on every step. Holding each schedule fixed in turn left
the other two unchanged. All four films reproduced the sequential
PNGs on a fresh request for 7, 0, 11, 6, 5, 7. This used integer
offsets and authored cels. Leave continuous gate motion and
procedural generation to separate tests.

### What stays still

The [photo booth](../../../sdk/python/examples/README.md#catch-a-blink)
repeats a one-frame placement of a moving scene at source frame 70.
Inside the print, frames 110 and 111 matched at 24 fps. At 48 fps
samples 220 and 222 still matched, but 15,614 pixels changed from
220 to 221 in the rectangle (240,240)–(820,720). The placement plays
forward between resets. Freezing a scene preserves its animation.

A captured PNG in a hand-authored NCF image fill held steady while
the desk kept moving. Scaling and rotating the capture changed
12,151 pixels against the vector print at 220. A retake needs a
new capture. The producer owns that choice. A live reference held
at one exact instant on every sampling grid would need an explicit
format and evaluator contract. Leave that question open.

### Six decisions for exposures

| Question | Result |
| --- | --- |
| Without it | Use a list for a tiny lookup or a cursor for a single placement pass. Clipping several layers at different cuts repeats the intersection arithmetic. |
| Ship | Trial `Sheet` in private `0.9.9.dev9`. It keeps distinct holds, supports random access and clips a run without expanding every frame. Keep the artwork, redraws and time trade local. |
| Layer | A pure Python library selects cels. The project chooses the clock. Existing shots and placements own duration checks and saved playback. |
| Name | Try `nothing.exposure.Sheet` for one layer. The installed starter leads from holding drawings to the tool. A second author initially looked for a sequence. |
| Ergonomics | That coding agent guessed pairs, then tried `.hold()` and slicing. After reading the guide they rebuilt the sheet, subtracted the trim and slipped the moving plate. Show both clocks in the example. |
| Redesign | Keep the four core exports, composition, editor and evaluator intact. Revisit rebasing if another independent cut lands on the wrong clock. Keep sampling, capturing and caching separate. |

The second author made signal flags over a moving cloud. The five
trimmed frames matched retake frames 3–7 byte for byte. The cloud
moved seven pixels each frame and seeking 4, 0, 4 reproduced the
same pictures. The installed example closely matched the assignment,
so this was guided discovery.

The [consumer checks](../../../sdk/python/examples/test_recipes.py) and
[native checks](../../../sdk/python/examples/test_native.py) run against
the installed wheel. Each Python from 3.11 through 3.15 passed 145
checks including 28 native cases. The extracted kit rebuilt both
projects identically and reproduced both export hashes on Apple M4
Pro with Metal. The N4 format and editor suites passed 77 and 132
checks respectively.

## Compositing and mattes

**M5H · 16 December 2026 · Private build `0.9.9.dev10`.** A request
for “one moving matte” led to three different edits. Try the
[two examples](../../../sdk/python/examples/README.md#peek-through-a-keyhole)
and the [installed guide](../../../sdk/python/README.md#mask-a-stack-of-shots-experimental).

### Cover the stack once

In [Star Tide r1](../../../sdk/python/examples/keyhole.py), replace the
night sky while the whale leaps through a moving keyhole. A single
flattened painting would lose the two in-points. Masking each picture
separately changes the overlap. The [manual XML route](tools-authoring.md#track-matte)
worked on the previous build. It required taking the right sequences
out of the paint order, grouping them and inserting a mask at the
right depth. The cover below and brass glints above stay outside.

```python
view = film.masked(KEYHOLE, at=(640, 448))
art.cycle(view.mask.x, 640, 104, phase=-.65)
view.place(sky, start=0, duration=144, source_start=12, at=(16, 0))
view.place(ocean, start=0, duration=144, at=(-12, 0))
```

The group takes one place in paint order. Each shot and the opening
can move independently. Replacing `sky.nothing` reproduced the dawn
take. The sky changed on all 144 frames. No pixels changed from row
674 down. Holding the opening still changed only `main.nothing`.

Check the overlap on a transparent scene. A timeline over black
obscures the alpha reading. With opaque blue over opaque red and a
white mask of alpha 128, the sample at (60, 26) on frame 4 gave these
straight RGBA bytes.

| Operation | Result | Consequence |
| --- | --- | --- |
| Assemble the two shots, then mask | (0, 0, 255, 128) | The top picture covers the bottom one completely inside the group. |
| Mask each shot separately | (85, 0, 169, 192) | Red leaks through. The overlap is about three quarters opaque. |

This follows the group model in [CSS Masking](https://www.w3.org/TR/css-masking-1/#the-mask-image)
and the existing [NCF mask rule](../../../ncf/spec/graphics.md#mask-on-a-shape).
On black, white and `#80808080` paint, geometry yielded coverage
255, 255, 255. Alpha yielded 255, 255, 128. Luminance yielded
0, 255, 64. The SDK matched all six nine-frame XML controls and
15 color probes. The [native regression](../../../sdk/python/examples/test_native.py)
keeps the overlap comparison against the top picture alone.

### Share the matte artwork

In [Airmail r1](../../../sdk/python/examples/stamps.py), change the size
and spacing of the perforations on two stamps in one edit. Punch the
left one 16 frames earlier. A single mask over both pictures would
have to contain the offsets and both sets of holes.

```python
die = Shot("punch", punch(12), frames=160)
left = film.matte(die, mode="luminance", start=0, duration=144,
                  at=(120, 160), source_start=16)
right = film.matte(die, mode="luminance", start=0, duration=144,
                   at=(840, 160), source_start=0)
```

Each group accepts its own shots. Both refer to one `punch.nothing`.
Switching to 18 dots changed only that file. At frame 13 only the left
edge changed. At 66 both stamps changed. Switching to alpha changed
only `main.nothing`. Opaque black dots now extend the outline where
luminance had cut holes. Seeking back to the first frame removed both
effects. The postmark stayed above both groups.

The format already carries this relationship. An unpainted rectangle
inside each mask hosts a [sequence attachment](../../../ncf/spec/attached-drawables.md#order-and-compositing).
The sequence references the shot and contributes the rendered picture
to coverage. Geometry would ignore the attachment. Each use gets
its own [clock](../ring-1.md#p06), transform and opacity. A separate
test placed the masks on frames [2, 7) and [3, 7) with in-points 1
and 3. Outside each interval the corresponding picture disappeared.
Moving the drawing eight pixels in one file changed both reveals.
An unmasked stripe between them retained its position in paint order.

### Where a placed layer still differs

[After Effects track mattes](https://helpx.adobe.com/after-effects/using/track-mattes-and-traveling-mattes.html)
can point several consumers at one layer. Here moving `left.mask`
leaves the right placement alone. Referencing the same file gives
both consumers the same artwork. It grants neither a live link to
the other placement nor access to an arbitrary sibling's pixels.
NCF [clips](../../../ncf/spec/clips.md) can follow named meshes on the
same timeline under their specific alpha rule. An arbitrary moving
group supplying luminance would need scope, time and cycle rules.
Keep that question with [D23](domain-ledger.md#d23).

### Six decisions for masks

| Question | Result |
| --- | --- |
| Without it | A hand-authored wrapper works. The author takes responsibility for paint order, grouping and the sequence host. Copying a mask can change pixels or leave a stale second drawing. |
| Ship | Trial [group masks](domain-ledger.md#d46) and [shared sources](domain-ledger.md#d47) internally. Each solved a different revision with the existing file format. |
| Layer | `nothing.edit` constructs the group and validates placement. [P10](../ring-1.md#p10) owns coverage. The project draws the keyhole and times the punches. |
| Name | Try `masked(path)` for the closed outline and `matte(shot, ...)` for a timed source. Keep `luminance` consistent with NCF. Test whether authors can choose the two entry points without guidance. |
| Ergonomics | Both return a stack with `place`, `dissolve` and a `mask` handle. An independent coding agent expected `layer.mask(...)` and `luma`. They found the shot route in the installed guide. |
| Redesign | Reuse the placement checks and isolate dissolves within their stack. Keep the four core exports. No new primitive, file feature, shader hook or editor operation was needed. |

The second author used a shared brush reveal with a four-frame
offset and an intervening registration mark. Revising the stroke
changed only the brush file. Switching to luminance changed only the
edit. The mark stayed intact across 45 strict samples. Five folder
renders matched the corresponding scene samples. Luminance is a
continuous weight. An arbitrary brightness threshold remains untested.

The installed wheel passed 159 checks including 32 native cases on
each Python from 3.11 through 3.15. An offline install from the
extracted kit recreated all five folders byte for byte and reproduced
the five 144-frame RGBA hashes on Apple M4 Pro with Metal. The N4 format
and editor suites passed 77 and 132 checks respectively.

## Stable procedural variation

**M5I · 17 December 2026 · Private build `0.9.9.dev18` · [D36](domain-ledger.md#d36)**

Keep the decisions the director likes. Give each new choice a name
that survives the next edit. Choose paint order separately.

### Open Me!

A puppy pops out of a parcel. Add a foil heart at the front of the
input list. Keep all 56 pieces of confetti flying as before, even when
the viewer scrubs back from the last frame.

[Run the birthday card](../../../sdk/python/examples/README.md#add-a-foil-heart).
The [producer](../../../sdk/python/examples/surprise.py) assigns each piece
a permanent number. For a fresh shot the significant line is

```python
plans[ticket] = throw(Random(f"{seed}/{ticket}"))
```

The number travels with the paper through insertions and cuts. Using
the current list index would renumber the cast. Reject duplicates before
a dictionary can silently replace one. The drawing pass puts the heart
on top, samples each path every two frames and writes ordinary NCF keys.
N4 interpolates between them. Seeking never consumes another random draw.

| Change at seed 55 | Existing flights changed out of 56 |
| --- | ---: |
| Prepend a heart to a single stream | 56 |
| Switch that approved stream to per-piece seeds | 56 |
| Retain the approved draws and sample the heart alone | 0 |
| Start with numbered pieces, then prepend the heart | 0 |

For an existing take, replay the old recipe in the approved order while
it is still available. Keep those values and extend the plan.

```python
from surprise import HEART, film, flights

approved = flights(shared=True)
revised = approved | flights((HEART,))
files = film(revised, sound=True)
```

A seed repeats a sequence, as in [p5.js randomSeed](https://p5js.org/reference/p5/randomSeed/).
Houdini's [Attribute Randomize](https://www.sidefx.com/docs/houdini/nodes/sop/attribrandomize.html)
can use a seed attribute to preserve assignments when element numbers
change. Neither approach specifies which decisions should vary together.
Inserting one extra `rng.random()` before each numbered throw changed
45 of 56 flights. Separate the choices that need independent direction.
Archive the resolved plan or the delivered files for a locked take.
[Python's reproducibility notes](https://docs.python.org/3/library/random.html#notes-on-reproducibility)
limit what a seed can guarantee across versions.

[Source tests](../../../sdk/python/examples/test_recipes.py) reverse the
input, remove the added group and compare the remaining drawing. Reversal
alone produced identical files. [Native tests](../../../sdk/python/examples/test_native.py)
reopen the film and revisit frame 48. In the five-project review, the
editor reported transforms and visibility for every original piece at
frames 48, 62, 45, 50, 48, 46, 42 and 62. All 2,240 queries agreed with
the distinctions above. Each project also supplied 96 strict pictures
and six repeated seeks. Both successful insertions changed only frames
31–79. The shared stream changed 65 frames between 25 and 91.

The one-frame cover starts two seconds into the same shot. It matched
frame 48 of a full-length sequence with the same nesting. Compared with
the direct timeline render, 31 pixels differed by up to 8 levels per
channel. The cause remains open. Use the same composition structure for
exact picture comparisons.

### A ripple under the train

A second coding agent added one reflection to the final lake crossing
in [Stellar Parallax](coordinated-motion.md). The first edit prepended
a label to a loop that ignored its index. The picture looked plausible.
Both the station and the lake gained a mark at the **end**. Matching by
the new labels would have reassigned all 24 trajectories in each shot.

The revision associated the approved 24 draws with fixed names in their
original order, sampled a gold glint separately and painted it behind the
others in the lake alone. Reversing the inputs preserved the shot.
Retinting `lake-20` changed just its color. Removing the glint restored
the original shot bytes. The other 56 project files stayed identical.

Twelve strict requests covered two lake instants, the station, the fade
and repeated and reopened frames. The lake changed by 372 pixels at
3909 and 370 at 3936. Both controls matched. This was a sampled retake.

### Lights Out

An independent coding agent made a four-second film about fifteen
apartments going to bed. After the first cut, the author received a new brief. Give 3B
a false start. Change its tint separately. Protect the ordinary switch
and every neighbor. The author keyed each choice by what an editor might change.

```python
start = random.Random(f"{take}/3B/flash/start").randint(1, frame - 5)
colors = random.Random(f"{tint}/3B/flash/tint").choice(FLASH_COLORS)
```

The first attempt added a second light. Even after it reached zero
opacity, 10 pixels differed at frame 13 and 35 in neighboring 3A at
frame 52. The cause remains open. Holding colors on the existing glass
gradient avoided the extra group and contained the flash.

Across 296 strict requests, the first take differed only inside 3B on
frames 4–6. Retinting left timing intact. Reversing inputs restored the
same drawing. On take two the flash moved to 9–11. The first pair covered
all 96 frames. Each additional comparison covered 16 distinct frames.

### Six decisions for variation

| Question | Result |
| --- | --- |
| Without it | Ordinary Python binds choices to stable names and writes resolved keys. A single shared seed is sufficient for a rerun of an unchanged script. |
| Ship | Keep the [birthday example](../../../sdk/python/examples/surprise.py). A common random helper would still leave authors responsible for identity, paint order and preserving an earlier take. |
| Layer | The [Ring 4](rings.md) producer chooses what can vary. The SDK authors editable properties. N4 samples them. No new primitive earned a place. |
| Name | Keep `flights`, `take` and `tint` in their films. A global `seed` gives no indication of which earlier choices will change. |
| Ergonomics | Use per-piece plans for a new burst. Extend a saved plan for a revision. Split timing from color only when the brief calls for independent changes. |
| Redesign | Leave the existing animation calls alone. Reopen if independent producers need to exchange persistent identities or carry choices across a change of generator. |

The private wheel stayed byte-identical. On CPython 3.11–3.15 the 40
recipe checks passed and reversed input rebuilt the same birthday files
including sound. On Python 3.13 the 241 package checks, three distribution
checks and 44 native examples passed. A clean offline install reproduced
the birthday export and the comparison video byte for byte on the same
Apple M4 Pro with Metal. The other authors were coding agents. Artist
handoff remains open.

## Where to go next

The [project trial](project-time.md) paired project authoring and time
mapping after the [production retake](stellar-parallax.md).
The [delivery trial](delivery.md) puts the same external take in two cuts.
The [coordination trial](coordinated-motion.md) uses a measured route
for the star and a paper plane, with different timing in each film.
[PIP!](pip.md) adds an unrelated campaign and a withheld revision.

[M5J](film-toolkit.md#six-decisions) records the six decisions and
[removal costs](film-toolkit.md#removing-the-helpers). It also tests
[redirecting the card](film-toolkit.md#a-moving-card) from the original
briefs. The [milestones](milestones.md#next-decisions) track the next review.

The [artist handoff](compatibility.md#why-the-recipes-stay-experimental)
and the [two-placement inspection](runtime.md#installation-and-scope)
remain separate checks. A second pass by a coding agent cannot establish
artist usability.
