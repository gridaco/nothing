# What will play after a successful freeze?

**M10F · 17 December 2026 · Private libnothing 0.9.9.dev20 and dev21**
· [Brief](comparison-briefs.md#where-should-a-bad-combination-fail)
· [Repeat the cases](../../../sdk/python/harness/README.md)

**Keep the writer independent of the renderer.** Freezing answers whether
a draft can become a drawing. Opening the project resolves its inputs.
A strict render answers for the samples requested. Only a comparison
with the intended result caught the perfectly clear pane of frosted glass.

**M14C update · 18 December.** [Dev31](../../../sdk/parity/semantics.md#regression-results)
rechecks the ramp, diamond, clipped glass, gain and alignment cases.
The table below records the original reader results.

**Original native blocker.** A [nine-stop ramp](#the-nine-stop-ramp) passed
`nothing check` and crashed Nothing with the Skia GPU painter on Metal. The same
drawing rendered with the CPU painter and the standalone previewer.
The M10F SDK trial changed a diagnostic and documentation.

## Where the first failure occurs

These are observed results on one Mac. Read the format column as the
applicable rule, independent of how much a particular reader implements.
Preview means the standalone NCF picture tool. Nothing opens with `check`
and samples with `render --strict`. Compare each painter with controls
drawn in that painter.

| Edit | Python call and freeze | Saved meaning | Reader acceptance | Actual result |
| --- | --- | --- | --- | --- |
| Supply two keys in a `UserList` | Call fails. Original target stays usable. | No new track | No handoff | Convert to a list and reuse the property. |
| Define a wave with no play | Call succeeds. Freeze names the missing play. | Incomplete draft | No handoff | `wave.play(start=0)` completes the same draft. |
| Clip blurred glass directly or through a pass-through parent | Both succeed | [Mesh coverage](../../../ncf/spec/clips.md#coverage) over a [backdrop](../../../ncf/spec/filters.md#backdrop-blur) | Nothing refuses the `<clip>` at open | Preview produces the intended frost. Nothing returns no frame. |
| Isolate the glass in a normal group | Both succeed | New paint scope | Both accept | Both match clear glass. A local mask restores the intended picture here. |
| Move a marker one frame early | Both succeed | [Test the active vertex against the current contour](../../../ncf/spec/attached-drawables.md#what-is-reported) | Nothing opens | Both refuse frame 11. Frames 10 and 12 work. |
| Put sound under an animated gain | Both succeed | [Gain at parent time](../../../ncf/spec/sequences.md#audio-sampling-and-mixing) | Nothing rejects a track on an active audio path at open | Static gain mixes correctly. Preview refuses an active WAV reference. |
| Switch to diamond for one frame | Both succeed | [Defined gradient](../../../ncf/spec/graphics.md#paint) | Nothing opens | Both refuse the second gradient at frame 2. |
| Align a stroke inside or outside | Both succeed | [Simple closed contour defined, compound rule open](../../../ncf/spec/graphics.md#paint) | Nothing opens | Both refuse the compound sample. Nothing draws both simple cases. Preview draws only inside. |
| Insert one redundant gold stop | Both succeed | Same ramp on the plateau | Nothing opens | Preview and the Nothing CPU painter match their controls. The GPU painter crashes. |
| Put a longer disabled track first | Timeline authoring succeeds | [Greatest exclusive end](../../../timeline/spec/README.md#rows) across all rows | Nothing inspects 72 frames | Frame 71 exists. Frame 72 is out of range. |

## Fix the answer at the point of use

The caller tried `group.x.linear(UserList([(0, 0), (6, 30)]))`.
Dev20 asked for two keys. Adding a third would still fail.
[Dev21](../../../sdk/python/src/nothing/_properties.py) raises
`TypeError: translate-x keys must be a list or tuple`. A one-key tuple
still gives a count error. The [regression](../../../sdk/python/tests/test_animation.py)
checks that a rejected iterator remains unread, the drawing stays intact
and `group.x.linear(list(keys))` works. Code catching `ValueError` for
an unsupported container must account for this exception change.

Lists and tuples worked for polyline points, `vertex_progress`, track
keys, interval easing and gradient stops. A `UserList` and an iterator
failed in each. `Source.request` also accepts ordered sequences such as
a `range` or `UserList` and refuses an iterator. A strict mypy caller
accepted both a prebound `list[tuple[int, int]]` and its `UserList`
wrapper for `x.linear`. The [guide](../../../sdk/python/README.md) now spells
out the runtime restriction. The broader `Sequence` hints remain a gap.
Narrowing every signature to an invariant list type risks rejecting
ordinary prebound lists. Compare alternatives together in M12.

A [pending action](../../../sdk/python/tests/test_actions.py) has a different
repair. Let the author complete the schedule before checking for a play.
The clock example was a guide error. With disabled A2 at [0,72) followed
by V1 at [6,24), `Timeline.duration` and `nothing.delivery.inspect` both
gave 72. Strict pictures at 5, 24 and 71 matched the gap. Frames 6 and
23 matched the card. The [test](../../../sdk/python/parity/test_pictures.py)
also checks the first excluded frame. Dev21 corrects the guide and
property documentation. The clock calculation stays unchanged.

## Keep the stripe frosted

The [window](../../../sdk/python/harness/glass.py) covers part of a moving
stripe. Its named mesh has an opaque texture and zero display opacity.
A separate lamp moves on frame 3. The proposed fix was a normal group
around the blurred circle. This avoided [Nothing's clip refusal](../../format/src/ncf/rig.rs)
but isolated the circle from the stripe. The result matched removing
the effect at every requested frame.

For this fixed rectangular window the author can draw the coverage locally.

```python
lens = scene.circle(at=(48, 40), r=34)
lens.backdrop_blur(3)
lens.mask(mode="geometry").rect(at=(0, 0), width=40, height=32)
```

An independently placed 40 × 32 blurred rectangle matched that result
at 2, 0, 3, 4 and 2 in both readers. The lamp retained the same
serialized subtree. This substitution loses the connection to the mesh.
A moving edge, texture alpha or skin deformation would require a new
comparison. Keep the local construction with the drawing.

## Recover one bad frame

The [route](../../../sdk/python/parity/test_pictures.py) gains a third
point at 12. Move the marker to vertex 2 at 11. The reader opens, and
testing just frames 10 and 12 misses the error. Both readers locate
the attached `<group>` on line 15. Nothing reports the failed frame. The
preview command exits unsuccessfully even though the message describes
the nearest endpoint. `marker.set_key(frame=11, value=1)` restores the
approved snapshot and the sequence 12, 11, 12. Check against circles
placed by absolute coordinates.

On the [two tiles](../../../sdk/python/harness/graphics_limits.py) the
left mark moves on frame 2 while the right changes paint or alignment.
The diagnostic must locate the second `<gradient>` or `<stroke>`. The
reader can draw 1, 3, 1. Revising only the bad key to linear or center
preserves the left move and matches independently placed marks at
2, 1, 3, 2. These alternatives change the design. On a single closed
rectangle, filled outer and inner boxes independently establish the
width and side of the four-unit stroke.

## The nine-stop ramp

The original [bee trial](rigging.md#limits) led to a reconstruction
with two ellipses. The left ramp has eight stops. On the right, every
color from 0.875 to 1 is gold. Adding gold at 0.9375 preserves the
function. Standalone preview produced identical pictures for seven,
eight and nine stops. Nothing's GPU painter produced identical pictures for
seven and eight. Its CPU painter matched all three variants with one
another. The two halves and 128 independently calculated RGBA values
across the ramp also matched on preview nine, Nothing CPU nine and Nothing GPU
eight.

With nine on the GPU painter, Nothing release on Apple silicon logged a shader validation error
about a storage pointer passed to a function, followed by Skia dropping
the draw. The isolated process exited on SIGSEGV (−11) at frame 0.
There was no usable receipt or paint location. The log identifies the
sequence of events. [M14C](../../../sdk/parity/semantics.md#start-with-the-crash)
identifies the affected shader path and verifies its replacement.

The older build used the CPU painter with the Metal compositor as a
control. The [original instructions](../../../archive/cutover.md) include
the retired painter switch. The input SHA-256 was
`02369e8fd500617a64402e4ac63ec5bda198e9c2fef45b92d7e21a1b93983cdd`.
To check the repaired engine from `runtime/`, use the installed wheel and
set `NOTHING_BIN` to the CLI.

```sh
work=$(mktemp -d)
(cd ../sdk/python/harness && python -B -c 'from graphics_limits import stripes
import sys
sys.stdout.buffer.write(stripes(9))') > "$work/bee.nothing"
"$NOTHING_BIN" check "$work/bee.nothing"
"$NOTHING_BIN" render "$work/bee.nothing" --strict --frames 0 --out "$work/frames"
```

Keep each strict frame-zero request in its own process.
The [regression](../../../sdk/python/harness/graphics_limits.py) checks the picture.
Omitting this one redundant stop is lossless here. A general stop cap
or automatic stop removal would change valid artwork.

## Adding sound can invalidate the parent

A child with pictures only worked under a parent gain track. Replacing
the child with one containing a WAV at [2,6) changed the result without
changing the parent bytes. In 17 variations, freezing and raw
`NcfDocument::validate` succeeded. Nothing opened nine and refused eight.
Even requesting frame 1 failed at open when gain was animated on the
active audio path. The diagnostic traces the reference and the
offending `<animate>` in its owning file.

- Identical keys, silence and a muted ancestor still left a gain track
  on an audio path. A WAV wholly beyond the placement window did not.
  Preview accepted 1 and 6 but rejected the active WAV at 2 and 5
  regardless of gain. It cannot check a mix.
- [Keep the sibling editable](../../../sdk/python/parity/test_audio.py).
  Rebuild the affected placement with static gain, preserve the sibling
  subtree, then change its last key and reopen. Static gain loses the fade.
- For the nine admitted variants, all 45 strict pictures matched a
  two-circle control. A separate `export::write_pcm` probe checked
  216,000 stereo sample frames at 48 kHz using sparse impulses. At
  sample 4,000 the direct result was (0.25, −0.125). With parent gain
  0.25 it was (0.0625, −0.03125). The window excluded sample 12,000.
  The overlapping sibling added only within its own window.
- Preparing one 8,000-frame WAV with a gain ramp preserved the other
  use. Changing the target from 0.75 to 0.5 matched a fresh calculation
  across each 22,000-frame mix. This moves the edit into the producer
  and loses adjustable gain keys. Keep the existing
  [native sample test](../../engine/tests/ncf_cutover.rs) for nested
  windows and per-use source time.

## Two picture differences from M10E

The [button and Route Card](received-artwork.md#repeating-the-checks)
needed separate controls.

- At frame 96 the rounded button's cursor bounds agreed. The edge
  differed by at most one channel level on 95 Metal pixels and 55 CPU
  pixels. Replacing the locator with an explicit offset under the same
  shape matched all seven requests. Matching isolation also worked.
  This is consistent with rounding at the coverage boundary.
- Timeline frames 30 and 60 and cover frame 22 sampled the marker at
  11/12 s. The marker tip agreed. The cover differed from the timeline
  at 280 Metal pixels. Placing the intact cover on V1 reproduced the
  cover. Splitting its layers onto V1 and V2 reproduced the timeline.
  Half-alpha white on black gave 128 within [NCF](../../../ncf/spec/spatial.md#compositing-and-coverage)
  and 188 between timeline tracks (`c2b8bce08:runtime/engine/src/render/gpu/linear_premul.wgsl`)
  on both CPU and Metal. The former blends encoded sRGB, the latter
  linear light. Hold the compositing boundary fixed when testing an edit.

## Six decisions

| Question | Recommendation for M11 and M12 |
| --- | --- |
| Without a new operation | Save an isolated draft, open with the intended reader, sample the cut and neighbours, and compare a control. Check audio separately. |
| Ship | Keep the diagnostic and guide corrections private. Reconsider a shared preflight only when a second workflow needs the same bounded guarantee. |
| Owner | In Ring 1 distinguish [freezing](../ring-1.md#p04), [inspection](../ring-1.md#p07), [picture](../ring-1.md#p09) and [mix](../ring-1.md#p11). NCF owns saved meaning. Each reader owns its profile and backend failures. The production owns acceptable visual substitutions. |
| Name | Retain `freeze`, `check`, `inspect` and `render`. A single `valid` flag would hide the failing stage and the frames actually exercised. No new naming trial. |
| Use | Locate the property or source, owner and frame where available. Retry on the same key when possible and prove another edit survives. |
| Neighbours | Review collection annotations together. Preserve the distinction between a project receipt, a rendered sample and creative approval. Keep [D46](domain-ledger.md#d46) and [D48](domain-ledger.md#d48) in trial. |

## Private build and repeatability

The [development harness](../../../sdk/python/harness/README.md) retains
the edits and independent comparisons. Longer probes, renders and the
review film stay local. This is a technical comparison on one machine.
The [M8 artist handoff](artist-handoff.md#artist-session) remains on
dev20 and pending. No release or reader changes follow from this trial.

- CPython 3.11–3.15, fresh offline installations of dev21. Each passed
  247 SDK tests, 25 default consumer cases, three distribution tests,
  40 recipe tests and 15 portable parity tests.
- CPython 3.13 with Nothing Metal passed all 67 parity tests and 45 native
  examples. Combined `--pictures --preview --motion` passed 46 harness
  tests plus the Rust comparison. Counts overlap. The standalone
  previewer was rebuilt locally. No artist session was simulated.
- The private archives passed strict metadata and release checks.
  Rebuilding the wheel offline from the source archive reproduced it.

| dev21 artifact | SHA-256 |
| --- | --- |
| `libnothing-0.9.9.dev21-py3-none-any.whl` | `9003281ef93939113ea7eaccadef6df8d5cc67d5ea4f9852b7d6eb3d6810755e` |
| `libnothing-0.9.9.dev21.tar.gz` | `0f10061f41466cfe472e3d61173dc977fdbca17fa1a09a0d53b90d3590427016` |
