# Inspect a swing on the first frame of a cut

**M3 · Private runtime comparison · 16 December 2026**

[M10C](native-evaluation.md) later measured two simultaneous trims,
counted spring steps and checked a revision before both cuts.

Keep **Python authoring standalone**. Use the existing N4 CLI for an
occasional preview or export. For repeated measurements, try a retained
native worker that accepts a batch of questions about one captured edit.
Keep an in-process binding optional until a production actually needs
large buffers back in Python.

The deciding question was whether the author needed a picture, a number
or both. In *Closing Time*, two shops have the same sign. The one on the
left just closed. A Python script used 49 measured angles per sign to
write editable rotation keys and replay the last 25 at quarter speed.
It needed no pixels from the measurement service. The finished project
plays in N4 without Python or the probe. The sign animation is baked.
Changing the original simulation requires sampling it again.

## The cold cut

Start with [J12 r1](jobs.md#j12-inspect-the-swing-inside-a-trimmed-shot)
and the [NCF step](../../../ncf/conformance/springs/01-step.nothing).
Place the drawing at project frame 0 with `in 24`. Both clocks run at 24 fps.
The support moves 24 units right at source frame 1 and holds. In the
second revision it starts on the right. At the cut, its position is
identical. Only its earlier motion can account for the difference.

| Request in order | Source frame | Stepped support | Already on the right |
| --- | ---: | ---: | ---: |
| Open the cut directly at 0 | 24 | +2.290115° | 0° |
| Inspect the untrimmed source at 4 | 4 | −4.345983° | 0° |
| Seek back to 1 | 1 | +28.647890° | 0° |
| Return to 24 | 24 | +2.290115° | 0° |

Read the bob's final **local rotation in clockwise degrees** after the
spring. The parent only translates, so local and world angles coincide
here. A lookup of the authored rotation would give zero in both cuts.
A cache keyed by frame and current support position would also be wrong.

The private reader loads one [authoring document](../../engine/src/project.rs).
It takes the placement and the accepted NCF source from that document.
The [shared motion evaluator](../../../ncf/shared/motion/README.md#sampling-a-document)
samples the bob at the exact local time. When requested, a strict N4
engine renders the same captured project. The reader checks both clocks
in the render trace before returning an owned buffer. These are two
evaluations of the same input. They do not share a paint pass.

## A useful consumer boundary

The following is executable against the **private trial kit**. The
reader is limited to the one placement, group and clocks above. The
production wheel still exports `Scene`, `Drawing`, `Source` and `render`.

```python
from readers import CASES, Worker

with Worker(CASES / "small" / "cut", (200, 100)) as edit:
    first, = edit.read([0])
    assert first.local == 24
    assert abs(first.degrees - 2.2901154) < 1e-6
    assert len(first.rgba) == 200 * 100 * 4

with Worker(CASES / "small" / "full", (200, 100)) as source:
    turns = [s.degrees for s in source.read(range(49), pixels=False)]
```

The spelling is disposable. Preserve these guarantees in the next
consumer test.

- **Capture the edit once.** Select a specific occurrence and keep
  earlier inputs available. An edit creates a new capture. A late reply
  still identifies the edit that produced it.
- **Ask in project time.** Return the resolved source time, quantity,
  stage and units. This test fixes group, quantity, stage and units in
  the reader. A general reader must distinguish two uses of one drawing.
- **Batch the questions.** Preserve order and repeats. Allow numbers
  alone. An omitted picture avoided starting the graphics engine.
- **Own the result.** A returned buffer survives subsequent requests and
  closing the reader. An invalid request fails explicitly. Keep a full
  movie in the native export path unless Python needs its pixels.

## What ran

The independent Python control replays the [spring recurrence](../../../ncf/spec/springs.md)
at 240 steps per second from rest. It matched all nine
[reference angles](../../../ncf/conformance/springs/01-step.expect) to
within 0.000001°. It knows this particular input. It cannot interpret
an arbitrary NCF scene.

At 200 × 100 and 1920 × 1080, strict CLI playback covered both full
sources and both trims, 296 pictures in all. The larger case enlarged
the bar and preserved the step and spring parameters. Every trimmed
frame matched the corresponding untrimmed frame. At three rows per
frame, the center of the rendered bar was within 0.035 px of its
independently predicted position.

The worker and binding matched all **624** primary RGBA comparisons
against that playback, including the direct and reverse seeks above.
Separate tests replaced the drawing at the same path before the first
picture, kept both captures alive, rejected a malformed replacement,
restored the first edit, and rejected invalid ranges and buffer sizes.
A terminated worker failed its request. A fresh worker reproduced the
original result. The test caller distinguished a late reply from the
current one by comparing revision identities. It used hashes of two
files and a cooperative writer during open.
The [replacement trial](../../../sdk/python/experiments/replacement/README.md)
covers acceptance of late production work separately.

## Cost of asking

Median milliseconds, with the minimum and maximum of seven measured
passes in parentheses. Each method had one discarded pass. The methods
ran sequentially in alternating order. Timing begins in a running
Python process with the test modules imported. Each first request
starts a new reader in a fresh process. The timer stops when Python owns
the answer. Verification runs outside the timer.

| Request | N4 CLI | Retained worker | In-process binding |
| --- | ---: | ---: | ---: |
| First angle only | Unavailable | 15.00 (14.59–16.59) | 5.52 (5.33–5.90) |
| 48 separate warm angles | Unavailable | 1.10 (0.96–1.24) | 0.24 (0.22–0.30) |
| 48 warm angles together | Unavailable | 0.21 (0.17–0.23) | 0.21 (0.20–0.23) |
| First 200 × 100 picture | 65.3 (63.9–68.5) | 57.4 (54.3–58.0) | 33.6 (32.8–43.1) |
| First 1080p picture | 91.5 (87.9–98.3) | 63.0 (58.9–71.0) | 36.9 (35.8–37.7) |
| Six 1080p pictures from fresh open | 192.8 (190.8–196.5) | 87.6 (86.5–91.8) | 50.2 (49.7–52.1) |
| Six warm 200 × 100 pictures | — | 3.90 (3.02–4.95) | 3.95 (2.72–5.27) |
| Six warm 1080p pictures | — | 26.8 (25.3–28.6) | 13.4 (12.4–14.6) |

The CLI supplied pictures only, including PNG output and decoding.
The other routes also returned angles. Both used the same Rust library
and one copy from the native frame into a caller buffer. The worker
also sent the result over a local pipe. None of the routes measured
screen presentation. The six frames in order were 14, 8, 19, 20, 10, 14.
They total 49,766,400 RGBA bytes at 1080p. With a warm reader, five
separate first visits took 25.4 ms through the worker and 13.8 ms in
process. The same five in reverse took 21.4 and 10.4 ms.

The scalar batch repeated 24, 4, 1, 24 twelve times. The independent
Python recurrence took 0.68 ms to calculate those 48 values. That cost
excludes parsing, resolving a placement and rendering. The two native
paths reuse prepared motion state. Batching eliminated most of the
worker's cost for small answers. The binding retained a measurable
advantage for large pictures.

## Installation and scope

The base wheel installed offline in a fresh Python 3.13.11 environment
and generated the film from recorded samples. A new measurement required
native code. The worker used a small executable plus a private dynamic
library. The binding loaded that same library through `ctypes`, which
places native failures and thread ownership inside the Python process.
Both required the local WebP dependency. Only picture tests needed Metal.

The measured probe linked the release CLI's Rust libraries on Apple
M4 Pro, macOS 26.6, Rust 1.98.1, `skia-gpu`, with no OpenUSD or Cycles.
The checkout was at `7c878f6b`. The offline Skia source build needed
access to its dependencies. A subsequent Cargo release build and all
three Rust tests passed on the same machine. That build reproduced the
same angles and all 624 picture comparisons.

These results cover a short single-shot simulation. Nested placements,
other rates, concurrent editor changes, long simulations, clean-machine
native distribution and sustained playback deadlines remain untested.
Before widening the reader, ask for two differently trimmed occurrences
of the same source in one edit. Before shipping a mandatory binding,
identify a production that needs repeated CPU pixel access and measure
its end-to-end deadline.
