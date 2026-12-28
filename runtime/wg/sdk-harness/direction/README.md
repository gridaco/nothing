# Directing the same shot three ways

**Consumer design study · 15 December 2026.** Two actual animations,
one Python API sketch and one separately authored NCF control. Nothing
here adds an SDK export or changes a ring decision.

**Subsequent implementation.** [Run the installed-wheel version](../../../../sdk/python/experiments/station/README.md).
It uses group tracks and a centered line with spans. The snippets below
preserve the original design proposals for comparison.

Read the [JAnim source](../../research/video-editor/direction/janim_station.py),
[Motion Canvas source](../../research/video-editor/direction/motion-station.tsx)
and [upstream survey with versioned sources](../../research/video-editor/direction/index.md).
The [complete proposed script](#the-whole-script) is below.

## The director's note

> The train is stopping short. Change the sign to EAST QUAY. Give QUAY
> another four frames before it comes in. Keep the exit. Hold East
> together with Harbor in the announcement. Send both takes back to back.

This is one six-second insert inspired by the [station film](../station.md).
The sign and the announcement are independent on purpose. The old
recording would still say “Next stop, East Harbor.” The test is silent
and uses supplied word times. Each take has 144 frames at 24 fps.

**Recommendation.** Give the author a private drawing with handles, a
small set of verbs that put motion on those handles and an explicit place
to cut the results together. The author should be able to answer “what
changes when I move this cue?” by reading the call site. A director can
change four inputs without digging through the code that paints a badge
or maintaining a second clock.

```python
a = station(name="HARBOR", entrance=8,  end_x=400, break_before="d")
b = station(name="QUAY",   entrance=12, end_x=300, break_before="c")
```

## 1. Delay one word and keep the exit

**JAnim.** Arrange a frame-fixed group. At cursor zero, put three
animations on the timeline. Each `prepare` returns the scheduled range
and leaves the cursor in place. At a later cursor the same `at` values
would be relative to that new position.

```python
title = Group(east, port).fix_in_frame()
title.points.arrange(RIGHT, buff=0.22).move_to(2.05 * UP)
self.prepare(FadeIn(east, duration=8/FPS, rate_func=linear))
self.prepare(FadeIn(port, duration=8/FPS, rate_func=linear), at=start/FPS)
self.prepare(FadeOut(title, duration=6/FPS, rate_func=linear), at=40/FPS)
```

**Motion Canvas.** Start each word in a separate thread. In the tested
scene, moving the second entrance shortens its hold by four frames.
This reads well as a performance. The hold arithmetic is the price of
expressing an absolute deadline within each relative sequence.

```ts
function* title(word: Txt, start: number) {
  yield* waitFor(seconds(start));
  yield* word.opacity(1, seconds(8), linear);
  yield* waitFor(seconds(40 - start - 8));
  yield* word.opacity(0, seconds(6), linear);
}
// These are two branches of the scene's all(...).
yield* all(title(east(), 0), title(destination(), REVISED ? 12 : 8));
```

Another valid direction is to fade the parent layout on its own fixed
branch. That removes this subtraction. For editor-led timing, a named
`waitUntil('destination')` can replace a wait. The editor's default
ripple behavior needs care when later beats are locked. Those are
alternatives to the measured scene.

**libnothing proposal.** Make the word's role independent of spelling
and visibility independent of layout. An invisible word still reserves
its place. A single parent opacity track owns the exit.

```python
title = n.text.row(s, at=(640, 155), gap=22, size=82, **FONT)
title.add("heading", "EAST", fill=IVORY)
title.add("destination", name, fill=MINT)
n.motion.fade_in(title["heading"], over=f(0, 8))
n.motion.fade_in(title["destination"], over=f(entrance, entrance + 8))
n.motion.fade_out(title, over=f(40, 46))
```

At frame 10, HARBOR is at 25% and QUAY is invisible. At 43, both
versions are halfway through the exit. If editorial supplies a cue sheet,
pass `entrance=cues["destination"]` into the function. A missing key
fails visibly. If the eight-frame entrance would run past 40, this title
rejects it. That artistic constraint belongs in the shot.

**What earns a tool?** Keep the primitives accessible. The entrance can
be written as base opacity 0 and a linear track from 0 to 1 with final
hold. A fade helper earns its name by setting both the base and the
hold, including before a late start. Two irregular starts give little
reason to introduce a stagger engine. One line with two independent
words also leaves paragraph layout, glyph animation and text reshaping
open. The control positioned each title manually. Automatic measurement
is a real missing test.

## 2. Move a train, carry a badge and push in

**JAnim.** The camera scales its field of view. To make the projected
magnification linear, apply the reciprocal curve. The ticket travels
with the dot because they share a group.

```python
marker = Group(dot, ticket)
marker.points.shift(center + left * RIGHT)
self.show(marker)

def push(t):
    return 1.1 * t / (1 + 0.1 * t)

self.prepare(
    marker.anim(rate_func=linear).points.shift((right - left) * RIGHT),
    self.camera.anim(rate_func=push).points.scale(1 / 1.1, about_point=center),
    at=24/FPS, duration=72/FPS,
)
```

**Motion Canvas.** The title and caption sit outside a node containing
the entire map. The marker is a child of the map and the badge is a
child of the marker. Tween two properties in parallel. This is the
travel branch of the larger scene.

```ts
yield* waitFor(seconds(24), all(
  stage().scale(1.1, seconds(72), linear),
  marker().x(REVISED ? 300 : 400, seconds(72), linear),
));
```

**libnothing proposal.** Draw into whichever parent owns the coordinates.
The same value schedules both tracks. It has no playback state.

```python
route = s.group(at=(640, 400))
train = route.group(at=(-400, 0))
train.text("07", at=(0, -62), size=32, fill=NAVY, **FONT)
ride = f(24, 96)
n.motion.move(train, to=(end_x, 0), over=ride)
n.motion.scale(route, to=1.1, over=ride)
```

At frame 60 the view is at 1.05×. The first marker is at pixel 640
and the revised one at 587.5. The badge gap grows from 62 to 68.2
screen pixels over the push. A direction to keep the badge 62 **screen**
pixels away while tracking a point across layers would be a different
job. It would justify testing projection and attachment. This shot needs
ordinary grouping and local tracks. A camera object, a follow solver
and a universal reactive graph would all be premature here.

## 3. Repage the announcement and keep word timing

**JAnim.** The subtitle helper handles display and SRT timing. Word
color requires a second step. This version reaches into the generated
line and counts characters in the displayed ASCII text.

```python
self.subtitle("".join(parts), delay=start/FPS, duration=(end - start)/FPS,
              color=IVORY, font_size=35, weight=700, base_scale=1,
              surrounding_alpha=0)
line = self.subtitle_infos[-1].subtitle[0]
offset = 0
for part, (_, _, begin, finish) in zip(parts, page, strict=True):
    word = line[offset:offset + len(part)]
    self.schedule_and_detect_changes(begin/FPS, word.set, color=AMBER)
    self.schedule_and_detect_changes(finish/FPS, word.set, color=IVORY)
    offset += len(part)
```

**Motion Canvas.** Capture the origin once per scene. Each page reads
one visibility predicate. Each child reads its own highlight predicate.
A single local clock drives both. Layout, transcript and page breaks
remain application code.

```tsx
const origin = view.globalTime();
const frame = () => Math.round((view.globalTime() - origin) * 24);
const active = (a: number, b: number) => a <= frame() && frame() < b;

<Txt opacity={() => active(first.start, last.end) ? 1 : 0}>
  {page.map((word, i) =>
    <Txt key={word.id} text={i ? word.text : word.text.trimStart()}
         fill={() => active(word.start, word.end) ? amber : ivory} />,
  )}
</Txt>
```

**libnothing proposal.** Keep an inspectable set of pages between
timed input and drawing. A project can supply its own paginator, paint
a different style or feed page times and copy to an SRT writer.

```python
words = (
    n.captions.Word("a", "Next",     f(48, 56)),
    n.captions.Word("b", " stop,",   f(56, 66)),
    n.captions.Word("c", " East",    f(66, 78)),
    n.captions.Word("d", " Harbor.", f(84, 108)),
)
pages = n.captions.paginate(words, break_before=[break_before])
n.captions.draw(s, pages, at=(640, 582), size=52,
                fill=IVORY, active_fill=AMBER, **FONT)
```

| Local frame | Break before d | Break before c |
| --- | --- | --- |
| 60 | Next **stop,** East | Next **stop,** |
| 70 | Next stop, **East** | **East** Harbor. |
| 80 | Empty | East Harbor. with no highlight |
| 90 | **Harbor.** | East **Harbor.** |
| 108 | Empty | Empty |

Each page spans its first onset to its last end. Word activity is
independent. Preserve source whitespace and strip leading spaces only
for display at the start of a page. Reject unknown breaks, duplicate IDs
and ambiguous ordering in this single-speaker recipe. Keep token IDs in
the author's data. NCF spans can carry paint and example metadata. The
control makes no promise of lossless transcript recovery from paint or
SRT. Ligatures, Korean line breaking, right-to-left text, overlapping
speakers and replacement fonts need their own tests.

**What earns a tool?** The useful contract is the timed data that survives
a change of presentation. A break before one ID takes a lookup and two
slices. Keep that algorithm as a sample until it has to serve a second
production. The proposed namespace shows how to find the recipe.

## 4. Join two takes, then revisit the cut

**JAnim.** The first attempt with `ListedTimelines` left **both** markers
visible at 144. Explicit visibility fixed the splice.

```python
for cls in (Station, Second):
    child = cls().build().to_item().show()
    self.forward_to(child.end)
    child.hide()
```

**Motion Canvas.** A parallel `waitFor(seconds(144))` branch switched to
the next scene at 143 in this build. After the shorter action branches,
this explicit local guard moved the cut to 144 and the caption to 192.

```ts
while (frame() < 144) yield;
```

**libnothing proposal.** Keep the edit a separate, in-memory value.
The film owns duration and the conversion to source time. The drawing
can retain an end key at 144 even when it contributes no image there.

```python
cut = n.edit.sequence(fps=24)
cut.append(a, frames=144)
cut.append(b, frames=144)
```

This should have precisely the meaning of the tested V1 rows after
the caller chooses the paths.

```text
#timeline 0.9
composition fps 24/1 size 1280x720
[0,144) V1 base/station.nothing
[144,288) V1 revised/station.nothing
```

For a repeat of a shorter excerpt, make the in-point explicit.

```python
recut = n.edit.sequence(fps=24)
recut.append(b, frames=72)
recut.append(b, start=64, frames=48)  # source in-point in source frames
```

At project 88 the second placement reads local 80. It must still show
“East Harbor.” with no highlight. Request 104, 12, 104 in that order.
The repeated picture should agree. The Nothing control tests this directly.
Trimming one use leaves the drawing and other uses untouched. Changing
a received file after handoff is a separate [revision problem](../rig-trial.md).

## The whole script

**Speculative Python.** The [initial trial](../trial-01.md) offered
basic drawing construction, freezing, source sampling and rendering.
The proposed names are search terms for a consumer test. The design
can be split across modules or maintained examples without changing
the underlying contracts.

```python
import nothing as n

NAVY, IVORY = "#102335FF", "#FFF4DCFF"
MINT, AMBER = "#83E7CCFF", "#FFBB55FF"
FONT = dict(font="Arial", weight=700)


def station(*, name, entrance, end_x, break_before):
    s = n.Scene(1280, 720, fps=24, background=NAVY)
    f = s.frames

    # The sign. Keep the roles when the copy changes.
    if not 0 <= entrance <= 32:
        raise ValueError("The eight-frame entrance must fit before frame 40")
    title = n.text.row(s, at=(640, 155), gap=22, size=82, **FONT)
    title.add("heading", "EAST", fill=IVORY)
    title.add("destination", name, fill=MINT)
    n.motion.fade_in(title["heading"], over=f(0, 8))
    n.motion.fade_in(title["destination"], over=f(entrance, entrance + 8))
    n.motion.fade_out(title, over=f(40, 46))

    # The map. Only this group moves into the camera.
    route = s.group(at=(640, 400))
    route.rect(at=(0, 0), width=960, height=8, radius=4, fill=MINT)
    for x in range(-400, 401, 200):
        route.circle(at=(x, 0), r=16, fill=MINT)
        route.circle(at=(x, 0), r=10, fill=NAVY)

    train = route.group(at=(-400, 0))
    train.circle(at=(0, 0), r=24, fill=NAVY)
    train.circle(at=(0, 0), r=18, fill=AMBER)
    train.rect(at=(0, -62), width=78, height=50, radius=10, fill=AMBER)
    train.text("07", at=(0, -62), size=32, fill=NAVY, **FONT)
    ride = f(24, 96)
    n.motion.move(train, to=(end_x, 0), over=ride)
    n.motion.scale(route, to=1.1, over=ride)

    # The announcement. Only its page break changed.
    words = (
        n.captions.Word("a", "Next",     f(48, 56)),
        n.captions.Word("b", " stop,",   f(56, 66)),
        n.captions.Word("c", " East",    f(66, 78)),
        n.captions.Word("d", " Harbor.", f(84, 108)),
    )
    pages = n.captions.paginate(words, break_before=[break_before])
    n.captions.draw(s, pages, at=(640, 582), size=52,
                    fill=IVORY, active_fill=AMBER, **FONT)
    return s.freeze()


a = station(name="HARBOR", entrance=8,  end_x=400, break_before="d")
b = station(name="QUAY",   entrance=12, end_x=300, break_before="c")

cut = n.edit.sequence(fps=24)
cut.append(a, frames=144)
cut.append(b, frames=144)
```

## A working bridge today

The [Python source contract](../../../../sdk/python/src/nothing/_source.py)
already accepts a function returning a picture. Give it the built JAnim
timeline. Convert the exact local time to a float at the foreign call.
This excerpt ran with the [complete adapter](janim_source.py).

```python
import nothing as n
from janim_station import Station

built = Station().build()
source = n.Source(
    fps=24, duration=6,
    sample=lambda t: built.capture(float(t), transparent=False),
)
a, b, c = source.request(frames=[104, 12, 104])
assert a.tobytes() == c.tobytes() != b.tobytes()
```

The two samples at 104 agreed. The request for 144 failed at the source
boundary as intended. This provides Python-side pictures. It neither
translates JAnim objects to editable NCF nor registers a live source
in Nothing. A Blender image sequence could use the same local clock with
its own frame reader. A renderer with state may replay or cache work
internally. The host cannot safely guess that any Python function is
pure or that a frame number alone identifies a reusable result.

## Contracts worth trying

| Author asks for | Proposed promise | Where to test it |
| --- | --- | --- |
| Draw and address part of a shot | A handle belongs to one draft. Group coordinates are local. Named children survive text changes during the build. Freezing captures a revision. | [P01 and P04](../../ring-1.md#p01). Expose nested groups, editable text and runs in Python. Test native font measurement before promising a centered row. |
| Put a movement on a handle | `s.frames(a, b)` records local integer endpoints and the scene clock. A linear motion starts at a and reaches its held value at b. Clips and visible spans exclude b. Refuse invalid spans, foreign clocks and conflicting writes on one track. | [P02](../../ring-1.md#p02). More properties need a writer. Inspectable keys suffice here. Two separate handles can animate over the same span. |
| Direct typography and captions | Resolve the complete row before fading it. Retain timed words through pagination. A renderer accepts the resulting pages, so authors can draw their own. | Python library trials over text, spans, holds and opacity. Keep D05, D11 and D22 at their [current review levels](../rings.md). |
| Cut, trim and revisit | The edit maps a project frame to one active shot on this track. Length is explicit. Source timing stays local. A source revision and a placement are distinct. | [P05 and P06](../../ring-1.md#p05). D01 may assemble the rows. File paths, saving, project mutation and cache invalidation stay with their owners. |

The useful part of JAnim is that a schedule becomes something a caller
can inspect and sample. The useful part of Motion Canvas is that a local
relationship is easy to express where the object is created. Let
ordinary Python build that structure. Persist the parts NCF understands.
Where code must keep running, expose the producer boundary separately.

**Next test.** Give an unfamiliar author the four edits with only import
discovery and docstrings. Ask them to change the title to a longer,
mixed-script name and place the badge in screen space. Reopen the
drawing without Python. If the row needs font metrics, identify the
smallest authoritative measurement. If the badge needs projection,
identify the two spaces. The evidence so far supports neither a new
file format nor a permanent promotion for these recipes.

## What ran

[JAnim 5.0.3 and Motion Canvas 3.17.2](../../research/video-editor/direction/index.md#reproduce-the-examples)
each rendered two 144-frame takes. The [NCF control](reference.py)
emitted text, animated groups, span paint and a timeline directly. Nothing
rendered the timeline in strict mode on Metal with Arial. No proposed
Python helpers produced those frames.

The [comparison](compare.py) inspected 864 lossless frame samples.
Positions below are worst absolute differences from the requested
projected x coordinate. The last column uses peak green in each
title region as an opacity estimate on this flat background.

| Renderer | Marker x error | Badge x error | Fade estimate error |
| --- | ---: | ---: | ---: |
| JAnim | 0.494 px | 0.475 px | 0.0026 |
| Motion Canvas | 0.414 px | 0.475 px | 0.0040 |
| Nothing reading NCF | 0.462 px | 0.475 px | 0.0026 |

All samples passed the checks for page presence and whether any word
was highlighted. Motion Canvas also exposed the exact text and four
word fills. Those matched the expected values. The other two image
checks do not identify a word from its pixels. Typography, antialiasing
and stroke envelopes differ. The tests compare behavior across systems
and pixel equality only on repeats within one system.

Each corrected joined animation agreed with all 288 individual samples
in its own renderer. For Nothing, 11 repeated or out-of-order frames and
20 samples from two trimmed projects matched the original PNGs. The
tests cover one rate and one machine. They establish no latency,
cross-platform determinism or interactive editor export guarantee.

### Reproduce from the Nothing workspace

Use a new output directory, a release build of the CLI, Arial and a Python
environment with Pillow. The JAnim adapter also needs the upstream example
on the import path, JAnim 5.0.3 and a functioning graphics context.

```sh
study=wg/sdk-harness/direction
root=target/station-replay
nothing=target/release/nothing
python3 "$study/reference.py" "$root"
"$nothing" check "$root"
order=$(python3 -c 'print(",".join(map(str, range(288))))')
"$nothing" render "$root" --strict --out "$root/frames" \
    --frames "$order,143,144,145,191,192,80,224,60,204,143,144"
for take in base revised
do
    "$nothing" render "$root/$take/recut" --strict --out "$root/$take/check" \
        --frames 104,12,104,72,88,70,96,119,0,104
done
python3 "$study/compare.py" "$root"
PYTHONPATH=../sdk/python/src:wg/research/video-editor/direction \
    python3 "$study/janim_source.py"
```

To include either peer, append a directory to the comparison command.
Each peer directory should contain `base/000.png` through `base/143.png`
and `revised/000.png` through `revised/143.png`. Use the original PNGs.
Video compression changes the color test.
