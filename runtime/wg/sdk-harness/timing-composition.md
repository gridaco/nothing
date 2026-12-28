# Timing, attachments and composition in libnothing

**M6C · Internal alpha review · 16 December 2026 · `0.9.9.dev12`**

[Try both films](../../../sdk/python/examples/README.md#confirm-a-send) ·
[Installed guide](../../../sdk/python/README.md#pick-a-tool) ·
[Parity decision](parity.md) · [Coverage](../../../sdk/python/parity/coverage.txt)

Keep the controls in [Ring 1](../ring-1.md). The file must retain
where the author placed a cue, what the artwork follows and which
clock owns each change. The author chooses the gesture, the amount of
overshoot and the cut. Nothing resolves the picture and the sound. No new
notification, path follower or character toolkit enters the trial.

## Two revisions

**The transfer took longer.** In [Sent](../../../sdk/python/examples/sent.py),
change completion from two seconds to three. A Python function could
calculate coordinates for the label and icon at each corner of the
motion. Every change of width or easing would need to propagate to both
tracks, including edits made after delivery. Instead, anchor one item
at either edge. Keep the label's inset and the check's inset in local
units. All five changes share the completion cue. The spring and check
still take the same number of frames.

```python
done, frame = seconds(duration), 24 * duration
pill.width.animate([(done, 528), (frame+6, 375), (frame+12, 402)],
                   ease=Spline(.2, .8, .25, 1), fill="freeze")
label.value.hold([(0, "Sending"), (done, "Sent")], fill="freeze")
```

The two takes differ at frames 48 and 60. Their initial and final
pictures match. The script deliberately mixes seconds and film frames.
On changing the rate, recalculate the frame address from the new rate.
Use seconds throughout for a duration that must stay fixed in real time.

**The passenger should wave sooner.** In [Last Lift](../../../sdk/python/examples/lift.py),
keep the wheels tangent to the cable, let the cabin swing and look
through its window at another drawing. Slip that drawing by a second.

```python
window = car.sequence("./cub.nothing", start=0, duration=144, at=(-255, 269))
window.mask().rect(at=(255, 130), width=510, height=260, radius=40)
window.trim(source_start=seconds(1))
```

Only `source-start` changes in the delivered ride. The blink and bob
move with the wave. To change just the gesture, edit the
[passenger's action and arm motion](../../../sdk/python/examples/_lift_art.py)
instead. A first render had the paw up before the wave because its base
was the raised position. Set the resting position explicitly. The base
shows both before the first key and on release.

At frame 30 the retake shows the paw. At frames 60 and 132 the pictures
agree. In each project a second placement lasting one frame gives the
same picture at frame 0 as the complete edit at frame 72. A cached poster
would need a separate revision. The [side-by-side comparison](../../../sdk/python/examples/README.md#move-a-wave-inside-a-cable-car)
is another drawing. It places both delivered edits directly and applies
a rounded mask to each.

## Interface decisions

Apply the [six questions](design.md#six-decisions-for-every-proposal)
to the smallest operation which keeps the next edit possible.

| Job and fallback | Promise and owner | Call, alternatives and effect on earlier work |
| --- | --- | --- |
| Keep a cue on the clock. Rounding to a frame changes the next rate conversion. | P02 stores each key's unit. Compare exact instants at the scene rate. | Retain integer frames. Use `seconds(1, 2)` instead of guessing the meaning of a float. `set_key(at=...)` edits the original address. `frame=` still works. |
| Ease in, hold, interrupt, resume. A sampled script loses intervals and the interrupted motion. | P02 stores outgoing ease, repeats and the separate contributions. Nothing resolves precedence and play fades. | Keep `linear` and `hold`. Use `animate(ease=...)` for a spline or mixed intervals. Require `overlap=True` for an additional contribution. Keep its returned handle. Ambiguous property edits fail. |
| Restyle one word or release a child style to its moving parent. Splitting runs into drawings loses shaping and reflow. | P01 preserves literal text and nested spans. P02 keys the style where supplied. Nothing lays out the result. | `span` nests, `append` resumes plain copy. Keep `value.hold` on leaves. `baseline_x` moves the text geometry. `x` moves the assembled drawable. Single-line measurement remains separate. |
| Carry a badge or a filmed inset. Copying the path or tracking screen coordinates loses the host. | P03 resolves bounds, length or vertex against the nearest host. Attached children keep document order. | Use `host.attached(...)` to add a shape, group or sequence. Use `item.locate(...)` to change its locator. Existing contour and bounds calls still work. `orient="auto"` belongs on the wheels. |
| Reveal one layer, a stack or a texture. Duplicating an outline loses painted coverage. | P10 keeps one local mask source per owner. A clip refers to named painted meshes on the same timeline. Nothing samples coverage and backdrop. | Call `mask()` on the shape, group or sequence. Hold `mask.mode` to switch interpretation. Keep the checked shot stack for a shared matte. Use `clip(mesh)` for a paint reference. Include mesh points and triangles here because a clip has no other legal source. |
| Slip footage without retiming its reveal. Rebuilding each frame or flattening a stack discards the in-point. | P06 maps an active parent window to source time. Placement properties including gain use parent time. Loading, length checks for external files and mixing stay with the reader. | `sequence(path, ...)` places media or NCF. Omit the path to draw on `.content`. `trim(source_start=...)` revises one use. Keep `Composition.place` for packaged shots, frame coverage and dissolves. |

Withdraw or narrow an operation if a valid change needs private access,
silently alters an unrelated contribution, or fails the native controls
below. An ordinary script suffices for how to style and schedule these
films. Reconsider the two placement entry points if both can offer the
same source availability and duration checks.

## Independent checks

- [Handoff](../../../sdk/python/parity/test_parity.py) rejects frame 12
  and half a second on one track at 24 fps without changing the drawing.
  At 30 fps it accepts both. Revising the second key preserves the frame
  key and the time spelling. The native reader also rejects a duplicate
  instant introduced into a saved file.
- [Picture comparisons](../../../sdk/python/parity/test_pictures.py)
  reconstruct 17 NCF cases in Python, seven new here. The new cases cover
  nested attachments, a timed sequence on a vertex, sorting, actions,
  fades, a placement backdrop and clipping by invisible painted ink.
  Two further tests compare all three mask modes with static controls and
  release a nested size override at frame 8 against an animated parent.
- [File comparisons](../../../sdk/python/examples/test_recipes.py)
  check the changed cue and the single-attribute slip.
  [Film comparisons](../../../sdk/python/examples/test_native.py) reopen
  both versions in shuffled order. A separate local trial placed the
  silent Sent MP4 in a masked sequence. After a one-second slip, frames
  0 and 12 matched the original at 24 and 36.
- An independent author used the installed guide, help and signatures
  to put a swimming fish behind a round window. They first looked for
  `Scene.mask`. The guide led them to `group.mask`, attached details and
  two inline bubbles. A rejected zero-duration trim left the drawing
  unchanged. The retry moved just the first bubble from 29f to 35f.
  Keep the owner explicit. One trial gives limited naming evidence.
  A separate runtime inspection exposed an unresolved return type on
  `mask()`. [The regression test](../../../sdk/python/tests/test_drawables.py)
  checks the return and the three literal choices.
- The private wheel passed 278 checks on each of Python 3.11 through
  3.15 on macOS, including 162 SDK tests, 31 parity tests and 36 native
  film tests. A clean offline installation reproduced all five project
  folders byte for byte. The 23 installed guide programs ran and passed
  Pyright. Strict Metal exports had no diagnostics.

## Evidence and limits

| Structural observations | M6B | M6C |
| --- | ---: | ---: |
| Level 1 elements | 36/50 | 38/50 |
| Child relationships | 74/141 | 91/141 |
| Fields | 140/226 | 178/226 |
| Named choices | 51/70 | 63/70 |
| Animation targets | 110/151 | 146/151 |
| Morph targets | 0/109 | 0/109 |
| Level 2 fields, choices and targets | 10/10, 6/6, 10/10 | 10/10, 6/6, 10/10 |

[The audit](../../../sdk/python/parity/README.md) requires an example for
every operation outside the explicit rig and morph deferral. Automatic
output counts. New non-rig fields, child relationships and named choices
need a public example even after a ledger refresh. Choice generation
checks shared orientation on shapes, groups, sequences and brushes.
Keep the handwritten controls for context, omission and edit validation.

- The five remaining animation targets are `aim.mix`, `follow.mix`,
  `ik.mix`, `morph.weight` and `warp.points`. Skinning, parameters,
  constraints, corrective poses and all morph operations remain separate
  work. A painted mesh here has fixed topology.
- NCF permits animated gain. The [Nothing audio reader](../../engine/src/project/ncf_audio.rs)
  requires static gain for audio. A stereo 48 kHz PCM test file passed
  check and strict export with a static value. Adding a gain track made
  both reject the project. A silent sequence covers writing that track.
- Static draw order needs an active NCF rig context such as a named group.
  Use the [guide](../../../sdk/python/README.md#fit-a-title-to-a-ticket-experimental)
  for scope and locator restrictions. Whole-file and sampled validity
  still depend on the reader. The [graphics limits](graphics.md#evidence-and-limits)
  still apply.
