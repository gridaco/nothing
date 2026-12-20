# Try libnothing

These are consumers of the [internal alpha](../README.md). They use
only its public Python interface. Start in `runtime/` with Python 3.11 or later.
The distribution is called `libnothing`. The import is `nothing`.

For commands that call `nothing`, follow the [native setup](../../README.md#build-the-native-runtime-for-sdk-checks)
at the repository root first. Return to `runtime/` in the same shell so the
examples and tests use the matching CLI.

With only the wheel installed, try `python -m nothing > short.py`
in a new folder, then `python short.py`. It builds a two-shot edit.
The source archive includes the examples below. Keep each script beside
its artwork module and, for the four-second edits, `_short.py`.

For a first retake, [draw more steam, let a robot sleep in or add stars](#make-a-retake).
Try a wrong edit and recover on the same drawing.

For character rigs, [turn a blink into a wink](#turn-a-blink-into-a-wink)
or [give a bee a softer landing](#give-a-bee-a-softer-landing).

For procedural animation, [add a foil heart](#add-a-foil-heart) without
moving any of the confetti.

For timing and attachments, [fly a paper plane](#fly-a-paper-plane),
[confirm a send](#confirm-a-send)
or [move a wave inside a cable car](#move-a-wave-inside-a-cable-car).

For graphics, [raise a skyline](#raise-a-skyline) with one property
or [launch a soda](#launch-a-soda) with a brush and layered paint.

For compositing, [peek through a keyhole](#peek-through-a-keyhole)
or [perforate two stamps](#perforate-two-stamps) with one moving drawing.

For traditional animation, [time a rabbit hop](#time-a-rabbit-hop)
or [ride the night train](#ride-the-night-train) to hold a drawing
through a camera cut.

For character performance, [direct fifteen lucky cats](#direct-fifteen-lucky-cats)
or [catch a blink](#catch-a-blink) in a photo booth.

For kinetic typography, [spin a label or launch a flower market](#move-type-along-a-curve).
These two scripts also use a matching Nothing CLI to measure the letters.

For longer trials, [direct a club launch in two aspect ratios](../experiments/rally/README.md),
[build a moving train with timed captions](../experiments/station/README.md)
or [replace footage while the editor stays open](../experiments/replacement/README.md).

```sh
python3.13 -m venv .local/libnothing-env
source .local/libnothing-env/bin/activate
python -m pip install ../sdk/python
python ../sdk/python/examples/morning.py .local/morning
python ../sdk/python/examples/express.py .local/express
python ../sdk/python/examples/blink.py .local/blink
python ../sdk/python/examples/camp.py .local/camp
python ../sdk/python/examples/call.py .local/call
python ../sdk/python/examples/pool.py .local/pool
python ../sdk/python/examples/coast.py .local/coast
python ../sdk/python/examples/shelf.py .local/shelf
python ../sdk/python/examples/reef.py .local/reef
python ../sdk/python/examples/delivery.py .local/delivery
python ../sdk/python/examples/hello.py .local/hello
python ../sdk/python/examples/orbit.py .local/orbit
python ../sdk/python/examples/twist.py .local/twist
python ../sdk/python/examples/postcard.py .local/garden
python ../sdk/python/examples/toast.py .local/toast
python ../sdk/python/examples/gauge.py .local/gauge
python ../sdk/python/examples/wave_loop.py .local/wave
```

Each script creates a new directory. Pick another destination to keep
earlier results. The folders contain ordinary NCF files and a timeline.
Open a folder with Nothing on another machine without installing Python.

## Make a retake

Watch both versions at frame 48. Each lasts four seconds at 24 fps.
Keep [_short.py](_short.py) next to the scripts. The films are silent,
need no fonts and use original [CC0 artwork](../../../runtime/LICENSES/CC0-1.0.txt).

| Brief | First take | Revision | What to look for |
| --- | --- | --- | --- |
| [Daystar Espresso](daystar.py) | `python ../sdk/python/examples/daystar.py .local/cup` | `python ../sdk/python/examples/daystar.py .local/early --early` | More of the curl is drawn by frame 48. Both finish at 84. |
| [Rise and Shine](rise.py) | `python ../sdk/python/examples/rise.py .local/pair` | `python ../sdk/python/examples/rise.py .local/late --late` | Only the right robot is still asleep at 48. Both are awake by 80. |
| [Sleep Tight](lullaby.py) | `python ../sdk/python/examples/lullaby.py .local/night` | `python ../sdk/python/examples/lullaby.py .local/dense --dense` | Twice the density of stars, same arc and moon. |

### Fix a rejected edit

Try this in a Python prompt from `../sdk/python/examples/` with the wheel
installed. Read the exception before trying the next line. Keep the prompt
open. A rejected call leaves the working scene and earlier take intact.

```pycon
>>> from daystar import espresso
>>> scene, curl = espresso()
>>> original = scene.freeze()
>>> curl.set_key(frame=48, value=.85)
Traceback (most recent call last):
    ...
ValueError: no end key at frame 48...
>>> assert scene.freeze().ncf() == original.ncf()
>>> from nothing.animation import seconds
>>> curl.set_key(at=seconds(2), value=.85)
>>> assert scene.freeze().ncf() != original.ncf()

```

The author used [a seconds cue](../README.md#land-on-an-exact-cue-experimental).
At 24 fps the viewer sees it on frame 48. At 30 fps the same cue would
land on 60. Edit the key by its original address.

Now try the robots. The edit note says “awake”. Ask the right copy for
that input and look for the exposed name in the error.

```pycon
>>> from rise import pair
>>> film, right = pair()
>>> late = [(48, 0), (80, 1)]
>>> right.parameter("awake", late)
Traceback (most recent call last):
    ...
ValueError: shot 'pip' has no parameter 'awake'...
>>> right.parameter("wake", late)

```

Only the second placement in `main.nothing` changes. The drawing in
`pip.nothing` still supplies both robots. The SDK can check names on a
[frozen shot](../README.md#direct-two-copies-of-one-drawing-experimental).
For an external file, check the saved project with Nothing.

For a steady row of stars, change the [brush](lullaby.py) argument from
`spacing=59` to `spacing=29.5`. Zero spacing fails. If the spacing
should change **during** the shot, keep the handle instead.

```pycon
>>> from lullaby import sky
>>> night, stars = sky()
>>> _ = stars.spacing.linear([(0, 59), (90, 29.5)], fill="freeze")

```

```sh
# Back in runtime/
nothing check .local/late
nothing render --strict .local/late --frames 48,0,80,48 --out .local/robot-review
nothing export --strict .local/late --out .local/late.mp4
```

[How new authors found these edits](../../../runtime/wg/sdk-harness/usability.md)

## Turn a blink into a wink

[Peach](peach.py) is a four-second reaction sticker. Keep
[_short.py](_short.py) beside it. The fruit turns, blinks and smiles.
The second expression changes one eye in the retake.

```sh
python ../sdk/python/examples/peach.py .local/peach
python ../sdk/python/examples/peach.py .local/wink --wink
nothing render --strict .local/wink --frames 14,55,66 --out .local/reaction
nothing export --strict .local/wink --out .local/wink.mp4
```

Both eyes listen to the first blink. For a wink, give just the right
eye the second control. The same control still lifts the heart and
widens the smile. Inspect frames 14 and 55. After frame 66 the two
versions agree again.

```python
eye.ry.target(blink, 5)
if side == 1 or not wink:
    eye.ry.target(squeeze, 5)
    eye.rx.target(squeeze, 21)
```

To change the arc of the turn, try a different height in
`fruit.y.target(turn, 333, at=.5)`. Both endpoints and all the timing
stay fixed. [More on targets and in-betweens](../README.md#turn-and-blink-independently-experimental).

## Give a bee a softer landing

[First Visitor](visit.py) is a six-second square short. The flower
watches the bee arrive and bends under its weight. Keep the
[illustrations](_visit_art.py) beside the script.

```sh
python ../sdk/python/examples/visit.py .local/visit
python ../sdk/python/examples/visit.py .local/gentle --gentle
nothing export --strict .local/visit --out .local/visit.mp4
nothing render --strict .local/gentle --frames 74,48,116,74 --out .local/landing
```

The bee's landing changes three height keys on one goal. The two stem
segments turn to reach it. Their angle sets the smile, blush and sparkle
strength. The flower closes its eyes at the same time in both takes.

```python
plant.ik((root, stem), tip=(540, 420), target=flower, bend="ccw")
bend = plant.morph("bend")
bend.drive_angle(root, stem, [(0, 0), (47, 0), (80, 1)])
```

Look at the leaves. They attach to the skinned curve, so a change to
the stem carries both of them. The pupils aim at the bee. A spring
lets the petals swing as the flower rises again. The two takes agree at
frame 48. Compare their covers at frame 74 by opening each
`thumbnail.nothing` at frame 0.

Both films are silent and use original [CC0 artwork](../../../runtime/LICENSES/CC0-1.0.txt).
Neither needs fonts. [Read the rigging review](../../../runtime/wg/sdk-harness/rigging.md).

## Add a foil heart

[Open Me!](surprise.py) is a four-second birthday card. A puppy springs
out of a parcel. The director likes the burst and wants one more piece.
Keep [the drawings](_surprise_art.py) and [paper sounds](_surprise_foley.py)
beside the script.

```sh
python ../sdk/python/examples/surprise.py .local/birthday --sound
python ../sdk/python/examples/surprise.py .local/extra --heart --sound
python ../sdk/python/examples/surprise.py .local/backwards --heart --reverse --sound
nothing render --strict .local/extra --frames 0,24,48,68,95,48 --out .local/peek
nothing export --strict .local/extra --out .local/birthday.mp4
```

Each piece keeps a number for its whole life. In `../sdk/python/examples/`
try the edit directly.

```python
from surprise import HEART, PAPER, film, flights

first = flights(PAPER)
more = flights((HEART, *PAPER))
assert all(more[k] == first[k] for k in PAPER)
assert film(more) == film(flights((*reversed(PAPER), HEART)))
```

`flights` seeds a separate Python generator for each number. It chooses
the launch, height and drift once. `burst` sorts the pieces into paint
order and writes ordinary animation keys. Use `--seed 72` to direct a new
take. Use `--shared` on both versions to see the insertion disturb the
whole burst.

If the director already picked the shared version, keep those choices
and sample just the new piece.

```python
approved = flights(shared=True)
revised = approved | flights((HEART,))
files = film(revised, sound=True)
```

Save the resolved flights or the generated files before changing the
recipe. A seed alone cannot preserve an edit through a new algorithm.
[See what survived the three revisions](../../../runtime/wg/sdk-harness/film-animation.md#stable-procedural-variation).

## Fly a paper plane

In [By Air](by_air.py), a paper plane draws a heart on its way to a
letter. Keep [the desk and stationery](_by_air_art.py) beside the script.

```sh
python ../sdk/python/examples/by_air.py .local/letter
python ../sdk/python/examples/by_air.py .local/loop --detour
python ../sdk/python/examples/by_air.py .local/late --detour --late
nothing export --strict .local/late --out .local/letter.mp4
```

The plane visits the same ink star twice, at frames 36 and 63. The
detour adds a loop before the first visit. Save the two vertex indices
as you build the line. [`vertex_progress`](../README.md#reach-a-bend-on-cue-experimental)
turns each into a different distance fraction. Feed both timings and
the same easing to the ink and plane. Looking up the coordinate alone
would lose the second visit.

Try `--late` on its own. The final glide takes ten extra frames. The
seal, sparks and delivery marker follow the landing from 78 to 88.
The nib still catches the light at 55. Try increasing the glide by
another frame. The timing plan reports the missed deadline before
the film can be written.

## Confirm a send

In [Sent](sent.py), the progress ring fills, the label changes and
the button springs back to fit. Keep [_short.py](_short.py) beside
the script. The renderer needs Arial Bold.

```sh
python ../sdk/python/examples/sent.py .local/sent
python ../sdk/python/examples/sent.py .local/late --late
nothing export --strict .local/sent --out .local/sent.mp4
```

Change the completion cue from two to three seconds. The label stays
58 units from the left edge. The check stays 84 from the right, even
while the button overshoots. The text and icon need no position keys.

```python
label = pill.attached(u=0, v=.5).text("Sending", at=(58, 26), font="Arial",
                                     size=78, weight=700, fill="white")
label.value.hold([(0, "Sending"), (done, "Sent")], fill="freeze")
icon = pill.attached(u=1, v=.5).group(at=(-84, 0))
```

Compare frame 60 in each take. The first is complete while the second
is still sending. Frames 0 and 92 match across both takes.

## Move a wave inside a cable car

[Last Lift](lift.py) lasts six seconds. A cable sets the route.
The wheels follow its slope while the cabin swings independently.
The passenger lives in a second drawing. Keep the
[artwork module](_lift_art.py) beside the script.

```sh
python ../sdk/python/examples/lift.py .local/lift
python ../sdk/python/examples/lift.py .local/early --early
nothing render --strict .local/lift --frames 72,30,132 --out .local/lift-frames
nothing export --strict .local/lift --out .local/lift.mp4
```

The retake starts one second into the passenger drawing. The wave,
blink and bob all move together. Only the in-point in `ride.nothing`
changes. The cable, window, snow and timing of the journey stay fixed.

```python
window = car.sequence("./cub.nothing", start=0, duration=144, at=(-255, 269))
window.mask().rect(at=(255, 130), width=510, height=260, radius=40)
if early:
    window.slip(source_start=seconds(1))
```

Compare frame 30 for the wave and frame 132 for the same exit.
Open `thumbnail.nothing` at frame 0 to see frame 72 of that take.
The cover refers to the ride and follows future edits.

To compare both takes in one play, run this script after making
`.local/lift` and `.local/early` above. It needs Arial Bold for the
two headings. Reopen `.local/compare.nothing` after revising either
take. The comparison reads both films directly.

```python
from pathlib import Path

import nothing as n

page = n.Scene(1920, 1080, fps=24, background="#141534FF")
for x, title, film in [(42, "Original", "lift"), (978, "One second earlier", "early")]:
    page.text(title, at=(x + 4, 96), font="Arial", weight=700, size=43, fill="#FFF1C8FF")
    picture = page.sequence(f"./{film}/main.nothing", start=0, duration=144,
                            at=(x, 138), scale=(.75, .75))
    picture.mask().rect(at=(600, 600), width=1200, height=1200, radius=36)

Path(".local/compare.nothing").write_bytes(page.freeze().ncf())
```

Both shorts use original [CC0 artwork](../../../runtime/LICENSES/CC0-1.0.txt).
Last Lift needs no fonts. [Read the timing and composition review](../../../runtime/wg/sdk-harness/timing-composition.md).

## Raise a skyline

[Dawn](dawn.py) is a four-second ident. Eleven bars rise in front of a
sun. Keep [the timeline helper](_short.py) beside the script.

```sh
python ../sdk/python/examples/dawn.py .local/skyline
python ../sdk/python/examples/dawn.py .local/lower --peak 180
nothing export --strict .local/skyline --out .local/skyline.mp4
```

The eighth bar grows from its bottom center. Change its peak from 320
to 180 and compare frame 48. Its foot stays at y = 590 and the gradient
stays in local coordinates. Look again at frame 20, before this bar moves.
Both pictures should agree.

```python
bar = page.rect(at=(780, 590), width=62, height=16, anchor=(.5, 1),
                corners=(31, 31, 4, 4), fill=dusk)
rise = bar.height.linear([(21, 16), (33, 320)], fill="freeze")
rise.set_key(frame=33, value=180)
```

## Launch a soda

In [Pop](pop.py), the can lifts, catches a reflection and winks. Switch
the flavor without changing the camera or the handoff to the editor.
The [artwork](_pop_art.py) owns the packaging, lettering and fruit.

```sh
python ../sdk/python/examples/pop.py .local/yuzu
python ../sdk/python/examples/pop.py .local/lime --lime
python ../sdk/python/examples/pop.py .local/fizz --spacing 48
nothing check .local/yuzu
nothing render --strict .local/yuzu --frames 0,48,61,82 --out .local/yuzu-frames
nothing export --strict .local/yuzu --out .local/yuzu.mp4
```

The shine is a second linear gradient on the body. Follow
`body.paints[1]` to move the reflection independently of the label.
In the foreground, a single brush scatters the tip from `spark.svg`
along a curve. The tip supplies the silhouette and the stroke supplies
the color. Keep the SVG beside `spot.nothing` when moving the project.
Both the edit and the thumbnail reference this shot.

```python
ink = trail.stroke(art.CREAM, width=35, end=0)
stars = ink.brush("./spark.svg", type="scatter", spacing=95,
                  seed=18, size_variation=.62)
ink.end.linear([(18, 0), (42, 1)], fill="freeze")
stars.phase.linear([(0, -120), (120, 240)])
```

Change the brush spacing from 95 to 48 in `spot.nothing` or use the
third command above. More stars appear at frame 48. Frames 0 and 82
stay the same because the trim hides the marks. Frame 48 is also the
project thumbnail. At frame 61 the right eye closes.

Both films use original [CC0 artwork](../../../runtime/LICENSES/CC0-1.0.txt),
including the lettering and brush tip. They need no fonts or downloads.

## Peek through a keyhole

In *Star Tide*, a little whale leaps out of the water and blows a
fountain of stars. Switch from moonlight to sunrise mid-review.

```sh
python ../sdk/python/examples/keyhole.py .local/moon --sound
python ../sdk/python/examples/keyhole.py .local/dawn --dawn --sound
python ../sdk/python/examples/keyhole.py .local/fixed --still --sound
nothing check .local/moon
nothing export --strict .local/moon --out .local/moon.mp4
```

[The edit](keyhole.py) puts the [sky](_keyhole_art.py) and
[sea](_keyhole_sea.py) inside one moving opening. The cover goes
underneath and the glints on the brass go on top.

```python
view = film.masked(KEYHOLE, at=(640, 448))
art.cycle(view.mask.x, 640, 104, phase=-.65)
view.place(sky, start=0, duration=144, source_start=12, at=(16, 0))
view.place(ocean, start=0, duration=144, at=(-12, 0))
```

Pause at frame 66. The sky is on frame 78 and the whale is on 66.
Try replacing just `sky.nothing` in a copy of Moon with the file
from Dawn. The whale still sprays stars on cue. To keep the keyhole
centered, use `--still`. Only `main.nothing` changes.

The artwork and optional [surf and spray](_keyhole_sound.py) are
original and [CC0](../../../runtime/LICENSES/CC0-1.0.txt). No fonts are needed.

## Perforate two stamps

In *Airmail*, punch the edge of one stamp just before the other.
Use the same drawing of black dots on a white square twice.

```sh
python ../sdk/python/examples/stamps.py .local/post
python ../sdk/python/examples/stamps.py .local/tabs --tabs
python ../sdk/python/examples/stamps.py .local/fine --fine
nothing export --strict .local/post --out .local/post.mp4
```

[The left stamp](stamps.py) starts 16 frames into the punch animation.
The right starts at zero. At frame 13 only the left edge has begun to
change. At 66, compare both stamps.

```python
stamp = film.matte(die, mode="luminance", at=(120, 160),
                   start=0, duration=144, source_start=16)
stamp.place(light, start=0, duration=144, at=(-40, 146), scale=(.75, .75))
stamp.place(whale, start=0, duration=144, at=(-40, 146), scale=(.75, .75))
```

- With luminance, black hides the picture. Each dot cuts a hole.
- With `--tabs`, alpha keeps the opaque dots. Each dot adds a tab.
- With `--fine`, just `punch.nothing` changes. Both stamps get 18
  smaller holes per side in place of 12. Scrub back to frame 13 to
  check that the second stamp still waits.

These silent loops reuse the whale and skies above. The
[envelope and postmark](_stationery.py) are original and
[CC0](../../../runtime/LICENSES/CC0-1.0.txt).

## Time a rabbit hop

Mochi crouches and springs over a daisy. Watch the ears keep moving
after the paws touch down. Play the same 24 drawings three ways.

```sh
python ../sdk/python/examples/hop.py .local/ones --timing ones
python ../sdk/python/examples/hop.py .local/twos --timing twos
python ../sdk/python/examples/hop.py .local/mochi
nothing check .local/mochi
nothing export --strict .local/mochi --out .local/mochi.mp4
```

The [drawings](_hop_cels.py) include the poses between crouch and
landing. Each has its own body outline, ear positions and paw placement.
The [artwork script](_hop_art.py) draws the cels on transparent pages.
The [director](hop.py) pairs each drawing with its time on screen.

```python
from nothing.exposure import Sheet

sheet = Sheet([(1, 6), (2, 3), (3, 2), (4, 2), (5, 2), (6, 1)])
assert sheet.at(13) == 5
assert sheet.spans(start=13) == ((13, 2, 5), (15, 1, 6))
```

Film frames count from zero. Drawing numbers start at one.

| Timing at 24 fps | Exposure | Length | Drawing 13 first appears |
| --- | --- | --- | --- |
| On ones | One frame each | 1 second | Frame 12 |
| On twos | Two frames each | 2 seconds | Frame 24 |
| Directed | One to six frames each | 2 seconds | Frame 25 |

Try holding the crouch three frames longer. Change the first six
counts in `DIRECTED` from `6, 3, 2, 2, 2, 1` to `3, 3, 2, 2, 5, 1`.
Build a fresh folder. Drawing 05 now starts at frame 10. The launch
still starts at 15. The meadow and all 24 cels stay identical.

The artwork is original and [CC0](../../../runtime/LICENSES/CC0-1.0.txt).
The three takes are silent and require no fonts.

## Ride the night train

Miso is trying to stay awake. Give the yawn another half second
without changing when the cat lands on the star.

```sh
python ../sdk/python/examples/sleeper.py .local/train --sound
python ../sdk/python/examples/sleeper.py .local/sleepy --sound --yawn 20
nothing check .local/train
nothing export --strict .local/train --out .local/train.mp4
nothing export --strict .local/sleepy --out .local/sleepy.mp4
```

The [director](sleeper.py) gives each drawing a frame count. The yawn
starts at 64. The camera comes in at 67, three frames into that pose.
The close-up gets five more frames in the first take and seventeen in
the second. Compare frame 76. At 103 Miso hits the pillow in both.

```python
from nothing.exposure import Sheet

yawn = 8  # Try 20.
poses = Sheet([("yawn", yawn), ("sigh", 3), ("droop", 25 - yawn)])
print(poses.at(12))
print(poses.spans(start=3))  # First hold starts at 3 on this sheet.
```

For a separate shot starting at zero, subtract the cut from each
start. Set the moving background's `source_start` to the cut so
the journey continues. Here `view` is the moving shot and `cats`
maps names to static shots long enough for each hold.

```python
cut = 3
film.place(view, start=0, source_start=cut, duration=poses.duration - cut)
for start, length, name in poses.spans(start=cut):
    film.place(cats[name], start=start - cut, duration=length)
```

The full film keeps all three views on the same clock, so it can
use the sheet starts directly. [Miso’s 23 drawings](_sleeper_cat.py)
share the [lucky cat’s coat](_lucky_cat.py). The [window](_sleeper_world.py)
moves every frame, the steam changes every two frames and the chalk
Zs change every three. A sheet selects drawings. An animated shot
still plays during its placement.

Both takes run eight seconds at 24 fps. Choose `--yawn` from 1 to 24.
The longer the yawn, the shorter the droop. Omit `--sound` for a silent
ride. The artwork and [train sounds](_sleeper_sound.py) are original
and [CC0](../../../runtime/LICENSES/CC0-1.0.txt). No fonts are required.

## Direct fifteen lucky cats

Miso winks. Two more rows pop up behind the counter. Pass a wave
through all fifteen seats and bring everyone together for the finale.

```sh
python ../sdk/python/examples/lucky.py .local/wave-cats --sound
python ../sdk/python/examples/lucky.py .local/together --sound --together
nothing check .local/wave-cats
nothing export --strict .local/wave-cats --out .local/wave-cats.mp4
nothing export --strict .local/together --out .local/together.mp4
```

The [director](lucky.py) numbers seats down each column. The top
left cat starts at 40. Each next cat follows two frames later.
Compare frame 54 with the second take. At 110 all fifteen paws
should be up in both films.

```python
seat = 3*col + row
cat.delay("wave", frames=2*seat)
```

Each delay shifts every play on its placement. Use consecutive
placements with `source_start=start` so the ripple affects only
frames 40 through 95. The blinks and ear flicks continue through both
cuts. If you change the spacing, check that the delayed solo has
finished by 40 and that the last wave still finishes by 96.

One [character drawing](_lucky_cat.py) makes six coats. Try changing
Bean’s ribbon and rebuilding to change all three black cats. The
[shop](_lucky_stage.py) owns the lens move and the burst of confetti.
Omit `--sound` for a silent loop. The drawings and [effects](_lucky_foley.py)
are original and [CC0](../../../runtime/LICENSES/CC0-1.0.txt). Both projects run
seven seconds at 24 fps without any fonts.

## Catch a blink

Miso waves at the camera. The shutter catches the second blink.
Delay it a quarter of a second to get a photo with open eyes.

```sh
python ../sdk/python/examples/booth.py .local/miso --sound
python ../sdk/python/examples/booth.py .local/retake --sound --delay 6
python ../sdk/python/examples/twins.py .local/twins
nothing check .local/miso
nothing export --strict .local/miso --out .local/miso.mp4
nothing export --strict .local/retake --out .local/retake.mp4
nothing export --strict .local/twins --out .local/twins.mp4
```

Start with [booth.py](booth.py). Six tracks share one 12-frame
[action](../README.md#play-a-gesture-twice-experimental). Try changing
the two ear angles to see the change on both blinks. To change only
the second blink, keep its play handle until you freeze the drawing.

```python
blink.play(start=18, rate=2)
second = blink.play(start=66)
second.start = 72
```

Check frame 20 for the first blink, 70 for the shutter and 110 for
the print. The print and cover both read frame 70 of `miso.nothing`.
Use the authored 24 fps. Each frame of the moving print uses a one-frame
placement that still advances between frame boundaries. The booth uses
Avenir Next and Bradley Hand. Omit `--sound` for a silent film.
The [drawing](_booth_art.py) and [sound effects](_booth_foley.py)
are original and [CC0](../../../runtime/LICENSES/CC0-1.0.txt).

In [twins.py](twins.py), `right.delay("blink", frames=6)` shifts **both**
blinks on the right cat. The cats share one source and keep waving
together. Set the delay to zero to bring the eyes back into sync.

### Retime a saved performance

Try this on a fresh copy of the first project. Start Python in
`../sdk/python/examples/` with Nothing on your path. [retime.py](retime.py)
checks the action name and both expected starts in source order.
The [editor](../README.md#edit-a-saved-shot-with-nothing) checks the
revision before writing.

```python
from nothing.editor import Project
from retime import retime_second

shot = Project.open("../../.local/miso/miso.nothing").scene("miso.nothing")
retime_second(shot, "blink", expected=(18, 66), start=72)
shot.write()
```

For a copy of [Wren](../../../runtime/examples/wren/README.md#delay-the-second-wave),
select `wren.nothing` and use `retime_second(shot, "wave", expected=(80, 184), start=190)`.
The existing timeline marker still points to 184. A timing note on the
timeline is a separate edit. [Trial results and scope](../../../runtime/wg/sdk-harness/film-animation.md#character-performance)

## Move type along a curve

Start with [Vinyl](vinyl.py). Its name occupies a quarter of a circle
centered at noon. Change `SPIN` to `SWIRL`. Five letters now share the
same arc. Check the right edge at frame 12 and the seam at 48. The label
in the middle stays upright. A loop uses frames 0 through 47.

Use a local Nothing build with [measure-text](../../../runtime/cli/README.md#measure-one-line-experimental)
on your path, or supply `--nothing /path/to/nothing` to either Python script.
Use Arial for Vinyl, Georgia and Helvetica Neue for the market.
Keep these fonts available on the rendering machine. Check the
`missingFamilies` list before rendering.

```sh
python ../sdk/python/examples/vinyl.py .local/swirl.nothing --name SWIRL
nothing render --strict .local/swirl.nothing --frames 0,12,48 --out .local/label
python ../sdk/python/examples/bloom.py .local/bloom
python ../sdk/python/examples/bloom.py .local/blossom --name BLOSSOM
nothing check .local/blossom
nothing render --strict .local/blossom --frames 80,196,420 --out .local/market
nothing export --strict .local/bloom --out .local/bloom.mp4
```

**[BLOOM](bloom.py)** is an eight-second invitation for a fictional
flower market. Two flowers open inside the O's. The first grows to fill
the screen, the market name rides two waves, and the flower returns
as a spinning stamp.

| Frame at 60 fps | What to look for after the rename |
| --- | --- |
| 80 | Two extra letters fit the same title width. The second flower moves with the second O. |
| 196 | FLOWER and MARKET still glide in opposite directions. The entire middle shot stays the same. |
| 420 | Three copies of the longer name fit the stamp. The date and location stay put. |

The [measurement](../README.md#move-the-letters-experimental) happens
when you run Python. The output contains ordinary groups of editable text.
Rerun for a new name or typeface. This design uses two uppercase O's as
flower centers. The film chooses the scale, arc and timing. To change
the venue alone, edit `SEONGSU, SEOUL` in `poster.nothing`. To keep the
change through a rebuild, edit `invitation` in [the artwork](_bloom_art.py).

The original vector artwork and layouts in these two examples are
[CC0](../../../runtime/LICENSES/CC0-1.0.txt). No fonts or recordings are included.
[Read the comparison and limits](../../../runtime/wg/sdk-harness/film-animation.md#kinetic-typography).

## Animate a greeting, change a stop and time a caption

For a film where the type carries the action, try [RALLY](../experiments/rally/README.md).
One editable word arrives in moving strips. Two rings of letters
spin around a steady center.

The three shorts below run for four seconds each at 24 fps. The illustrations are
original CC0 vector artwork. Use Avenir Next for the lettering and
Apple SD Gothic Neo for the station names. Nothing resolves installed
fonts at render time. The projects keep every word editable.

```sh
python ../sdk/python/examples/morning.py .local/sunshine --word sunshine --at 32
python ../sdk/python/examples/express.py .local/daegu --via daegu
python ../sdk/python/examples/blink.py .local/together --together
nothing render --strict .local/daegu --frames 31,32,63,64 --out .local/stops
nothing export --strict .local/together --out .local/together.mp4
```

**[Good morning!](morning.py)** gives the second word a little bounce.
The color fade keeps the word's space reserved. The [size keys](../README.md#change-a-word-in-place-experimental)
make the whole line adjust as the word grows. The greeting always fades
away from 76 to 88. Try `--at 61` to make the entrance run one frame
into that exit. The latest start that fits is 60.

**[Night Express](express.py)** changes a single centered line from
서울 Seoul to 대전 Daejeon to 부산 Busan. With `--via daegu` the
second stop reads 대구 Daegu. Only the value at 32 changes. The
line keeps its final spelling because the track uses `fill="freeze"`.
To try the same edit in a saved film, change `대전  Daejeon` to
`대구  Daegu` in `main.nothing`, keeping the two spaces.

**[Don’t blink!](blink.py)** uses two different IDs for “Wait…”.
With separate pages the caption disappears at 16. With both waits
together the pause from 16 through 21 shows both words in cream.
The second highlight starts at 22 either way. Watch the word “blink!”
grow as the cat closes its eyes at 67.

For a whole-line change use `line.value.hold` on a line without spans.
For a change inside a line use `span.value.hold` on that word. Keep
letters that form one glyph together when assigning different colors.

## Dissolve, swap callers and match a cut

These four-second films use [`nothing.edit`](../README.md#layer-editable-shots-experimental).
The drawings live in separate files. [The shared writer](_short.py)
adds a 96-frame timeline with a marker at frame 48. Try a second
edit of each film without changing any drawings.

```sh
python ../sdk/python/examples/camp.py .local/cut --fade 0
python ../sdk/python/examples/call.py .local/later-call --swap 60
python ../sdk/python/examples/pool.py .local/slide --slide
nothing export --strict .local/camp --out .local/camp.mp4
nothing export --strict .local/cut --out .local/cut.mp4
```

**[Camp](camp.py)** turns sunset into night. Each shot lasts 48 frames
in the cut. A 12-frame dissolve borrows six frames after daylight and
six before night. At frame 48 you see both day frame 48 and night
frame 6. The hard cut shows the same night frame at full strength.

```sh
# One frame short. The failed edit leaves the destination free.
python ../sdk/python/examples/camp.py .local/shorter --daylight 53
python ../sdk/python/examples/camp.py .local/shorter --daylight 53 --fade 10
```

**[Call](call.py)** gives the fox another half second before the bunny
takes over. At the swap, `source_start=start` keeps both waves moving.
Change the first `#BDABF9FF` to `#8069BFFF` in `.local/call/fox.nothing`.
Render frames 15 and 76 again. The backdrop changes on the big screen
and in the inset. Open that child file directly to edit it with Nothing.

**[Pool](pool.py)** lines up a spinning doughnut and a pool float.
The cut skips the first 12 frames of the pool. The slide starts the
pool at frame 36 instead, off the right edge. Both edits show the
same pool motion from frame 60 onward.

## Cut to a close-up, pick a subject, follow a fish

Each short runs for four seconds at 24 fps. The scripts use
[named 2D cameras](../README.md#cut-between-moving-views-experimental)
and original vector artwork. Only the caption in Coast needs a font
(Arial). Make a second take of each film and compare the same frames.

```sh
python ../sdk/python/examples/coast.py .local/later --cut 48
python ../sdk/python/examples/shelf.py .local/mouse --mouse
python ../sdk/python/examples/reef.py .local/level --level
```

**[Coast](coast.py)** sends a puppy to the beach. Two cameras follow
[the drive](_coast_art.py) at different speeds. One list of keys moves
both the van and the close camera. The resulting tracks can be edited
independently. The caption stays on screen because it lives in a
separate drawing on V2. Every group inside the drive shares its camera.

Try the same recut without Python. In a copy of `drive.nothing`, change
`frame="36" value="window"` to `frame="48" value="window"`. The earlier
cut shows a close-up at frame 42. The later one still shows the road.
At frame 48 both see the same puppy mid-ride. Both return wide at 78.

```sh
nothing check .local/later
nothing render --strict .local/later --frames 35,36,42,48,77,78 --out .local/later-frames
nothing export --strict .local/later --out .local/later.mp4
```

**[Shelf](shelf.py)** pushes in on [a bookcase](_shelf_art.py).
Choose the cat or the mouse by changing just the camera's destination
and magnification. The opening is identical through frame 8. At 77
the cat has opened one eye and the mouse has reached the cheese.

**[Reef](reef.py)** follows [a pufferfish](_reef_art.py) beyond
the right edge of the opening picture. Remove only the roll with
`--level`. Compare the water at frame 40. At 68 both views are level
again, just before the smaller fish blows a heart.

## Draw a route, write a note, loop a comet

All three shorts run at 24 fps. They use original geometry and solid
colors, so no fonts, images or network access are needed. Start with
[the contour guide](../README.md#follow-a-contour-experimental).

**[Delivery](delivery.py)** starts at a bakery. The arrow follows the
blue stripe, turns at each bend and leaves a green line when the parcel
arrives. The boat on the river follows a different path. Try closing
the north bridge, then keep the courier's original speed.

```sh
python ../sdk/python/examples/delivery.py .local/detour --detour
python ../sdk/python/examples/delivery.py .local/steady --detour --keep-speed
```

| Take | Arrow nose at frame 38 | Arrival |
| --- | --- | ---: |
| North bridge | (640, 160) | 68 |
| South bridge, same arrival | (640, 520) | 68 |
| South bridge, same speed | (520, 520) | 80 |

In a copy of `delivery.nothing`, replace `360,160 920,160` with
`360,520 920,520` in the polyline's points. That one edit produces the
second take. The dots move with vertices 2 and 3. The stripe and arrow
use the same fractions of the new length. Changing a saved **key**
on only one track can separate them. [Town and arrow artwork](_delivery_art.py)

**[Hello](hello.py)** draws a handwritten word in one cubic path. The
[pencil](_hello_art.py) keeps its own angle through the loops. Its point
sits at the group origin until the pencil lifts. Try
`python ../sdk/python/examples/hello.py .local/quick --finish 62`.
The pencil finishes ten frames earlier. The underline now starts at 66.
Compare frames 48 and 95. To change the lettering, edit `HELLO`.

**[Orbit](orbit.py)** shares a closed path between the comet and its
six trailing strokes. Negative starts wrap the tail into the previous
lap. To shorten it, change the divisor from 32 to 64. Sample the
standalone `orbit.nothing` at 0 and 72 to compare the seam. The timeline
plays frames 0 through 71 so the first pose appears only once.

## Choreograph a short

Start with [Twist](twist.py). Twelve squares take turns starting a
quarter turn. The stack turns back together when the last one finishes.
The first and last frames match. Change `wait(2 * i)` to `wait(i)`
to send the ripple twice as fast. The return moves from 49 to 38.

In [Postcard](postcard.py), three seeds bounce, grow and wink. Delay
the middle seed and watch the other two wait for it. In [Perfect
toast](toast.py), a toaster rattles as the bread pops up. Let it rattle
longer, then wait four frames before revealing the title. Use a new
output folder for each take.

```sh
python ../sdk/python/examples/postcard.py .local/late-seed --delay 20
python ../sdk/python/examples/toast.py .local/slow-toast --pop 24 --rattle 18 --pause 4
```

| Look at | First take | Second take | What stays put |
| --- | --- | --- | --- |
| Postcard at 40 | All three have started growing | The last seed is still bouncing | Opening positions and 96-frame edit |
| Perfect toast at 44 | “Perfect.” is readable | The word has yet to appear | Fade out at 60–68 and “Burnt.” at 72 |

Try `--pop 27` with the longer rattle and pause. The title needs
one more frame to stay readable. The script refuses before creating a
folder. For the drawing code, see [the garden](_postcard_art.py) and
[the breakfast counter](_toast_art.py). All three shorts use original
geometry. The toast lettering uses the host's Georgia Bold. No font
file is included.

The [timing experiment](../README.md#follow-the-last-action-to-finish)
resolves local frame numbers before drawing. A plain `max` works well
for one join. See the [comparisons](../../../runtime/wg/sdk-harness/film-animation.md#timing-trial)
for the same edit three ways.

## What should move?

[gauge.py](gauge.py) makes a one-second shot, captures it, changes one
width key and places both versions back to back. A white dot follows the
box. A red pin marks the starting position. At film frame 14 the dot is
at x = 150. At 38 the second version puts it at 170. The pin stays at 120.
Open `original.nothing` and change the final width yourself.

The two uses of “freeze” have separate meanings. Calling `page.freeze()`
captures a revision for handoff. The NCF track setting `fill="freeze"`
holds the last keyed value through the end of the shot.

## What should the author recompute?

[wave_loop.py](wave_loop.py) asks for frame 36 first. Each sample is a
new drawing. The recipe keeps that one cover and uses it again in the
film. Replace the sine expression to change the wave. The 48 delivered
stills preserve positions, while the formula stays in Python. This is a
small demonstration of the storage cost of baking every frame.

[plates.py](plates.py) never constructs a drawing. Supply a directory
containing ten PNGs named `1001.png` through `1010.png`. From this
examples directory in the same Python environment, try

```python
from pathlib import Path
from plates import open_take, two_cuts

take = open_take(Path("plates"))
film = two_cuts(take)
last, outgoing, incoming = film.request(frames=[11, 2, 6])
assert outgoing == incoming
```

The first cut starts at zero and the second starts two film frames in.
At 24 fps, both requests for film frames 2 and 6 select picture 1003 of
the 30 fps source. The example reads the complete small take into memory.
Opening another take fails on a missing file before it can replace the
first one. The caller must check media validity and decide which take to
keep. The clock alone cannot tell if a file was mislabeled.

## Render and check

Construction and local sampling work without Nothing. The [native setup](../../README.md#build-the-native-runtime-for-sdk-checks)
sets `NOTHING_BIN` for the integration tests and puts `nothing` on your shell path.
You can also pass the CLI path explicitly to [nothing.render](../RENDER.md).

```sh
# From runtime/ with the trial environment active
python -I -B -m unittest discover -s ../sdk/python/tests
python -I -B -m unittest discover -s ../sdk/python/examples -p test_recipes.py

# Native checks and movie exports
SDL_AUDIODRIVER=dummy python -I -B -m unittest discover -s ../sdk/python/examples -p test_native.py
"$NOTHING_BIN" render --strict .local/delivery --frames 8,38,68,80 --out .local/delivery-review
"$NOTHING_BIN" export --strict .local/delivery --out .local/delivery.mp4
"$NOTHING_BIN" export --strict .local/hello --out .local/hello.mp4
"$NOTHING_BIN" export --strict .local/orbit --out .local/orbit.mp4
"$NOTHING_BIN" export --strict .local/gauge --out .local/gauge.mp4
"$NOTHING_BIN" export --strict .local/wave --out .local/wave.mp4
"$NOTHING_BIN" export --strict .local/twist --out .local/twist.mp4
"$NOTHING_BIN" export --strict .local/garden --out .local/garden.mp4
"$NOTHING_BIN" export --strict .local/toast --out .local/toast.mp4
```

The [native test](test_native.py) opens a fresh copy, changes a width
key through the real editor, undoes and redoes the change, then compares
reopened frames with a separate rendering of the Python revision.
[Trial record and limits](../../../runtime/wg/sdk-harness/trial-01.md)
