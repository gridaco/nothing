# What changed under the same consumer?

[Stage 4 recommendation](boundary.md) · [Job audit](routes.md)

Local experiments on 15 December 2026. These use existing N4 entry points,
ordinary Python and a pinned draft helper. They measure neither a new SDK
nor independent authors using one.

## Same pictures, different edit

For [J05](jobs.md#j05-keep-a-pointer-moving-and-a-pin-still), build two
320 × 200 scenes at 24 fps. Both have background `#101820FF`, a box
at (40, 100) with anchor (0, ½), height 40 and width keyed linearly from
80 at 8 to 140 at 20, held afterward. Paint it `#009988FF`. Add a white
circle of radius 8 after the fill, then a separate red pin of radius 3 at
(120, 100) above the whole box.

1. Put the white circle inside the box with `u="1" v="0.5"`.
2. Keep the same nesting. Replace the locator with a translation. Key x
   from 120 to 180 over the same interval. Keep y at 100.
3. Render frames 0 through 20 in strict mode. Change only the last
   **width** key to 180 in both files and render again.

All 21 original RGBA buffers agreed byte for byte. After the edit,
frames 9 through 20 differed. The center of the white span on y = 100
gave these x coordinates. The pin stayed red at (120, 100) on all
the listed frames.

| Drawing | Frame 8 | Frame 14 | Frame 20 |
| --- | --- | --- | --- |
| Either original | 120 | 150 | 180 |
| Attachment after edit | 120 | 170 | 220 |
| Copied keys after edit | 120 | 150 | 180 |

**A control that failed.** The first comparison had placed the copy
beside the box. Positions agreed but 20 channel values differed by one
unit at frame 14. At box opacity 0.5 the attached pointer's central RGB
became (135, 139, 143). The sibling stayed white. Moving across a parent
changes the [compositing scope](../../../ncf/spec/attached-drawables.md#order-and-compositing).
Keeping both inside isolates the intended difference.

J05 requires the relationship only in the author's working material.
A function computing both positions also meets it. Preserving the
attachment in NCF buys a further edit after the author leaves.

## Same edit, different Python

Give three ordinary Python programs the same attached scene template.
Ask for original, revised, original. Each emits XML with ElementTree.

| Control | What the author changes | How it recovers the original |
| --- | --- | --- |
| Frozen dataclass | Replace the right edge 180 with 220 and derive the width | Emit the first value again |
| Retained element | Set the final width key to 180 | Keep the bytes captured before the mutation |
| Command sequence | Append a second right-edge assignment | Replay the original sequence on a fresh tree |

All three produced exactly the original, edited and original bytes of
the attached test above. An extra reference to the mutable tree changed
underneath its holder. The saved bytes stayed fixed. This tests the edit
after the common template exists. It gives no evidence about the easiest
way to build a template or which spelling people prefer.

## One source, two answers

In [Hinge Study](../../examples/hinge-study/lessons/instance.nothing)
at frame 60, the upper and lower occurrences see frames 60 and 108 of
[one part](../../examples/hinge-study/lessons/part.nothing). Its blue
dot moves from x = 32 to 176 over [72, 132]. At 108 it has reached
118.4. The lower instance is also rotated −14° about its pivot.

| Use | Expected scene center | Measured center |
| --- | --- | --- |
| Upper | (188, 112) | (188, 112) |
| Lower | (273.97, 218.52) | (273.92, 218.48) |

The measurements average centers of fully blue pixels in separate
vertical bands of one strict render. Both axes agree within half a pixel.
This is a check on the need for a placement path. Pixel measurements
cannot supply the numerical motion inspector required by J12.

## What disappears with the last target?

In the [draft motion study](sources.md#s09) at `b82a0af3`, use
`ncf/rfcs/parameter-grids/examples.py` to generate the `ear` revision
of each subject, with the `sdk` encoding. After insertion, each part has
four columns and three rows. Remove just the first pose target or every
pose target of the selected part, leaving the part itself in place.
Run `reopen.recover` followed by `reopen.move` from ¼ to ⅓.

| Selected part | Complete control | One target missing | All 12 missing |
| --- | --- | --- | --- |
| Head fringe | Recovered 4 parts and moved | Rejected missing (−1, −1) | Recovered 3 and moved |
| Map shadow | Recovered 3 parts and moved | Rejected missing (−1, −1) | Recovered 2 and moved |

This tests the draft helper in isolation, with parsed and reserialized
inputs. It does not establish native file acceptance or preservation of
comments. The helper can see a hole inside a known part. It cannot tell
whether a part with zero targets ever belonged. Before a repair, compare
the actual **named parts** with an independent expectation supplied by
the handoff or confirmed by the artist. A count cannot detect substitution.
Without that information the operation must stop. A public grid type
alone would leave the same question unanswered.

## Can a prepared movie answer the film?

Start with a black slate in both [J14 cuts](jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render).
Encode the source number of each synthetic 160 × 96 picture in ten
vertical black or white stripes, least significant bit first. Read each
stripe at its center after rendering. This identifies the picture from
its content independently of the filename, presentation timestamp and
native seek implementation.

Using FFmpeg 9.0.1, assemble the ten PNGs at 30 fps with the
[revised H.264 settings](round-01/revisions.md#three-corrections-shared-across-attempts).
Check size, color tags, count and each presentation time. In a staging
project, give the shared `shot.nothing` one movie sequence of duration
⅓ s starting at zero. Leave the film's 24 fps placements at [0, 6)
and [6, 12) with respective in-points 0 and 2. Validate the project
and read all 12 pictures in strict mode. One operator installs the
movie before replacing the shared slate.

| Check | Observed source numbers or result |
| --- | --- |
| First use | 1001, 1002, 1003, 1004, 1006, 1007 |
| Second use | 1003, 1004, 1006, 1007, 1008, 1009 |
| Fresh open at 11, 2, 6, 0, 5, 9, 2 | 1009, 1003, 1003, 1001, 1007, 1007, 1003 |
| Withhold 1006, then independently 1010 | The adapter rejected each missing number before encoding, even though the film never selects 1010. |
| Put 1005's pixels in 1006's file | Clock, profile and native admission passed. The stripe check caught 1005 at film frames 4 and 8. |
| Reopen with the input folder moved away | All 12 pictures matched. The accepted index, drawing and movie digests were unchanged. |

The earlier [Blender trial](sources.md#s13) used actual Blender output.
This trial used controlled pictures and no Blender launch. It shows that
whole-take delivery suffices for these seeks. A general host cannot
infer the intended content of arbitrary artwork. The stripe check is a
test oracle. In production, verifying the identity of an input requires
an independent record from its producer.

## Six requests, four paths

Call the same Python operation for frames **14, 8, 19, 20, 10, 14**.
Return one full RGBA byte string per frame in request order. Use the
original attached scene and a second version at 1920 × 1080 with the
lengths multiplied by six and centerline at 540. Inputs are identical
within each size. The opaque vector scene has no footage or fonts.

| Existing entry point | 320 × 200 | 1920 × 1080 |
| --- | ---: | ---: |
| Six launches of [n4 render](../../cli/README.md), PNG | 555 (542–566) | 662 (654–671) |
| One launch with six frames, PNG | 103 (101–106) | 193 (186–197) |
| One [preview_rgba](../../engine/examples/preview_rgba.rs) batch | 93 (87–100) | 116 (112–124) |
| Fresh [home preview worker](../../hosts/sidecar/src/home_preview.rs), six serial requests | 102 (99–105) | 128 (123–135) |

Milliseconds per sequence, median (minimum–maximum). Alternate forward
and reverse method order after one discarded pass at each size. Run
seven measured passes each, one method at a time. Check SHA-256 of
every returned RGBA buffer outside the timer, including warm-up. Every
method agreed at each size, with five distinct images and a matching
repeat. The CLI and worker used strict policy. The raw example used its
default preview policy. The worker reported the GPU painter throughout.

| Worker measurement, median ms | 320 × 200 | 1920 × 1080 |
| --- | ---: | ---: |
| Launch through open reply | 31.36 | 33.43 |
| Launch through first complete picture in Python | 86.79 | 92.43 |
| Next four new frames, pooled per frame | 2.67 | 6.67 |
| Final revisit of frame 14 | 2.67 | 6.52 |

Start before process launch. For the CLI include exit, receipt parsing
and decoding the PNGs with Pillow. Sum six such intervals for the separate
launches. For raw paths stop when Python has all pixels, before shutdown.
The worker sends JSON requests and reads pixels on a separate pipe.
No display or sound is involved. This includes drawing, readback, copying
and transport. The PNG route adds file and codec work. A revisit time
cannot establish a cache hit. No process was retained across trials.

**Environment.** Private build from 15 December 2026, Apple M4 Pro, 48 GB, macOS 26.6,
Metal, Python 3.9.6 with Pillow 11.3.0 for rendering and Python 3.13
for the grid trial. Rebuilt together in `n4/` using the cached Skia archive
and local SDL libraries. Background OS activity was uncontrolled.

```sh
cargo build --locked --offline --release -p n4-engine \
  --features host-audio,native-decode --bin n4 --bin n4-host --example preview_rgba
export N4_SKIA_GPU=1 SDL_AUDIODRIVER=dummy
```

**Installation evidence.** The local release `n4-host` alone was
41,416,736 bytes and linked Homebrew FFmpeg and SDL libraries. This
describes a development binary. A Python-only authoring install should
avoid those dependencies for J02 and J13. A runtime distribution would
still need to resolve them or choose a smaller build. We measured no
wheel installation, in-process binding, live editor latency, simulation
or production deadline. The strongest result here is the benefit of
amortizing startup on these inputs.
