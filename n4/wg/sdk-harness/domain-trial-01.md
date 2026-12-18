# Three small libraries outside libnothing

**Author experiments · 15 December 2026** · [Ledger](domain-ledger.md) · [Doctrine](domains.md)

Can a consumer provide useful vocabulary with only the installed trial?
These are three ordinary Python functions. None is an export of `nothing`.
Run the blocks in order in one Python 3.11+ session from
[`../sdk/python/examples/`](../../../sdk/python/examples/README.md) with the
trial wheel installed. The examples supply the controls. No renderer is needed.

## D01 · Place cuts without choosing how to draw them

The [gauge](../../../sdk/python/examples/gauge.py) places two animated
drawings for 24 frames each. The [wave](../../../sdk/python/examples/wave_loop.py)
places 48 stills. [Hinge Study](../../examples/hinge-study/build.py) adds
chapter markers. Each needs adjacent intervals. Let each caller keep its
own paths, labels, writer and decision about what to bake.

```python
def place_cuts(shots):
    rows = []
    start = 0
    for target, frames in shots:
        if type(frames) is not int or frames <= 0:
            raise ValueError("expected a positive whole number of film frames")
        rows.append((start, start + frames, target))
        start += frames
    return tuple(rows)


shots = [("crossing", 120), ("express", 90), ("next-stop.nothing", 60),
         ("window", 114), ("harbor", 120)]
first = place_cuts(shots)
assert first[2] == (210, 270, "next-stop.nothing")
assert first[-1][1] == 504
shots[2] = ("next-stop.nothing", 48)
second = place_cuts(shots)
assert second[3] == (258, 372, "window")
assert second[-1][1] == 492 and first[3][0] == 270
```

This is a reduction of Night Line, one private production. At film frame
234 the animated sign needs local frame 24. At 316 the original window
shot needs sample 46, then frame **zero** of that sampled still. A schedule
alone cannot tell the renderer which operation to perform. Shortening the
sign also leaves a decision about the existing 504-frame sound bed.
Silently trimming all tracks would exceed the helper's authority.

A path here is opaque. The [timeline grammar](../../../timeline/spec/README.md)
still governs quoting, offsets and placement. This function only handles
contiguous cuts on one clock. The gauge's last key at 20 cannot determine
the length of its 24-frame placement.

## D02 · Expose each pose for two frames

Start with a source whose samples are reproducible. Keep the same output
clock. Ask for the even member of each pair, including on a cold seek to
an odd frame. This is the timing part of
[animating on twos](../research/video-editor/ledger.md#animation-and-motion-graphics).

```python
from fractions import Fraction
import nothing as n
from plates import two_cuts
from wave_loop import wave


def on_twos(source):
    def sample(t):
        frame = int(t * source.fps)
        return source.request(frames=[frame - frame % 2])[0]

    return n.Source(duration=source.duration, fps=source.fps, sample=sample)


loop = n.Source(duration=2, fps=24, sample=wave)
held = on_twos(loop).request(frames=[37, 0, 47, 37])
control = loop.request(frames=[36, 0, 46, 36])
assert [p.ncf() for p in held] == [p.ncf() for p in control]

take = n.Source(duration=Fraction(10, 30), fps=30,
                sample=lambda t: str(1001 + int(30 * t)).encode())
assert two_cuts(on_twos(take)).request(frames=[4]) == (b"1005",)
assert on_twos(two_cuts(take)).request(frames=[4]) == (b"1006",)
```

The [plate adapter](../../../sdk/python/examples/plates.py) reads a 30 fps take
at 24 fps. Film frame 4 maps to source index 5. Holding the take first
selects index 4. Holding the cut first keeps film frame 4, which still
selects index 5. The byte strings are picture numbers, not decoded media.

There is another limit. The function repeats **addresses**. Each request
still calls the producer. A stateful supplier may give two different
answers. Freezing an expensive or changing answer requires a retention
policy. Likewise a cut on an odd frame can carry the preceding picture
across the cut if the hold is applied to the entire film.

## D03 · Draw a meter that stays editable

Take a caller's working scene. Return the width track so the caller can
revise one key. Leave the independent pin, surrounding labels and the
moment of freezing with the caller.

```python
from gauge import versions


def meter(page, *, left, y, keys, color):
    bar = page.rect(at=(left, y), anchor=(0, 0.5),
                    width=keys[0][1], height=40, fill=color)
    track = bar.width.linear(keys, fill="freeze")
    bar.circle(r=8, uv=(1, 0.5), fill="white")
    return track


page = n.Scene(320, 200, fps=24, background="#101820FF")
track = meter(page, left=40, y=100, keys=[(8, 80), (20, 140)], color="#009988FF")
page.circle(r=3, at=(120, 100), fill="red")
before = page.freeze()
track.set_key(frame=20, value=180)
after = page.freeze()
assert [p.ncf() for p in (before, after)] == [p.ncf() for p in versions()]
```

Both revisions match the [tested gauge](trial-01.md#what-a-recipient-could-change).
Its pointer at frame 14 moves from x = 150 to 170 while the pin stays at 120.
Night Line's sign needs a thinner bar and two concentric dots. Its author
can already do that with a rectangle and two attached circles.

**Failed case.** A duplicate second key raises after the rectangle has
been added. The caller's scene now contains an unwanted bar. Individual
SDK operations can be correct while a composed helper leaves a partial
edit. This recipe assumes trusted keys and a disposable work in progress.
Before offering it for an existing scene, compare validating the entire
recipe up front with building a separate drawing. Returning a standalone
drawing would lose the track handle in the caller's scene.

## What ran

All three blocks ran on Python 3.13 with the installed
[`libnothing 0.0.0.dev1` trial wheel](trial-01.md#what-ran).
Additional checks used the following controls.

| Check | Result |
| --- | --- |
| Compare the generated `[start,end) V1 path` rows with the existing films, using each film's ordered targets and explicit lengths | Matched all 2 gauge, 48 wave, 23 Hinge Study and 5 Night Line rows. Lengths 0, −1, 1.5 and `True` failed. This checks the placement arithmetic only. |
| Use a counter returning its call count on a three-frame 24 fps source | The invalid batch 0, 3 made zero calls. Requests 1, 0, 1, 2 called times 0, 0, 0, 1/12 and returned 1, 2, 3, 4. The last unpaired frame remained available. |
| Start from an empty timed scene. Pass `[(8, 80), (8, 140)]` to the meter. Freeze after catching `ValueError`. | A rectangle survived without a track or pointer. The valid control matched both NCF revisions byte for byte. |

The [earlier native run](trial-01.md) covers the gauge control. These
checks used no GPU. One author wrote the reductions and their checks.
They establish feasibility and failure behavior. They do not measure
demand or independent adoption.
