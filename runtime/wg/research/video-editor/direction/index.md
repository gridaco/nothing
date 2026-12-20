# Directing one station shot in JAnim and Motion Canvas

How do two systems schedule independent beats, keep a label attached
during a push, time spoken-word captions and decide exactly when a second
scene takes over? The examples are original silent studies. Run the
[JAnim scene](janim_station.py) and [Motion Canvas scene](motion-station.tsx)
at 1280 × 720 and 24 fps with Arial. Set `REVISED` to compare two takes.

## The shot

A destination fades in above a route. Marker 07 moves along it while the
view pushes in. The announcement appears in two pages. All numbers below
are **local frames**. An opacity ramp reaches its final value on the
listed end frame. A caption disappears on its end frame.

| Direction | First take | Revision |
| --- | --- | --- |
| Title | EAST enters 0–8 and HARBOR enters 8–16 | Replace HARBOR with QUAY, entering 12–20 |
| Shared exit | Both fade from 40 to 46 | Same |
| Travel | Marker travels from −400 to +400 from 24 to 96 | Stop at +300 |
| View | 1 to 1.1 scale, frames 24–96 | Same |
| Caption pages | Next stop, East / Harbor. | Next stop, / East Harbor. |
| Delivery | Frames 0 through 143 | Same |

The transcript remains the recorded announcement after the sign changes.
Token ranges are Next [48,56), stop, [56,66), East [66,78) and Harbor.
[84,108). The six-frame gap is intentional.

## JAnim 5.0.3

```text
Timeline.construct() → animation groups and visibility intervals
                     → BuiltTimeline → evaluate item stacks at t → camera
```

[Timeline core](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/timeline/core.py#L129-L207)
maintains an authoring cursor. `prepare` finalizes a group at the cursor
plus `at`, returning a time range. `play` adds the step of advancing to
the group's end. `schedule` accepts an absolute time. [Composition](https://janim.readthedocs.io/en/latest/tutorials/animations.html)
can stretch the contents of a group to a supplied duration. Scheduling
all three sections from zero avoids coupling their offsets.

**Title.** The two independent entrances target the children. A single
exit targets the group. The frame-fixed title stays outside camera motion.
Moving the destination's entrance leaves the exit untouched.

```python
self.prepare(FadeIn(east, duration=8/FPS, rate_func=linear))
self.prepare(FadeIn(port, duration=8/FPS, rate_func=linear), at=start/FPS)
self.prepare(FadeOut(title, duration=6/FPS, rate_func=linear), at=40/FPS)
```

**Travel.** Each world unit here is 100 pixels. The badge, label and dot
move together. JAnim scales the camera's view size, which is the reciprocal
of magnification. Interpolating size linearly from 1 to 1/1.1 would miss
the desired midpoint. With the rate curve below, the interpolated size is
1/(1 + 0.1t), giving the requested linear push.

```python
def push(t):
    return 1.1 * t / (1 + 0.1 * t)

self.prepare(
    marker.anim(rate_func=linear).points.shift((right - left) * RIGHT),
    self.camera.anim(rate_func=push).points.scale(1 / 1.1, about_point=center),
    at=24/FPS, duration=72/FPS,
)
```

**Captions.** [Audio and subtitles](https://janim.readthedocs.io/en/latest/tutorials/audio_and_subtitle.html)
both expose time ranges. The [subtitle implementation](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/timeline/subtitles.py#L66-L165)
creates a frame-fixed display and records it. A range is timing data.
For coloring, the example reaches into the generated line, an assumption
about this version's object structure. The offset counts characters of
these single-line ASCII strings. Shaping, ligatures and bidirectional
text require a different selection test.

```python
self.subtitle("".join(parts), delay=start/FPS, duration=(end - start)/FPS,
              color=IVORY, font_size=35, weight=700, base_scale=1,
              surrounding_alpha=0)
line = self.subtitle_infos[-1].subtitle[0]
# For each token, select its own displayed range.
word = line[offset:offset + len(part)]
self.schedule_and_detect_changes(begin/FPS, word.set, color=AMBER)
self.schedule_and_detect_changes(finish/FPS, word.set, color=IVORY)
```

The native SRT export kept the first take's pages at 2.000–3.250 s and
3.500–4.500 s. The revision gave 2.000–2.750 s and 2.750–4.500 s.
Neither SRT contains the word IDs, accent timing or camera motion.

**Seek and rebuild.** [BuiltTimeline](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/timeline/timeline.py#L301-L371)
indexes item visibility. The [animation stack](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/anims_core/anim_stack.py#L241-L299)
can locate and compute an item at a requested time. Stateful
[step updaters](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/anims/updater.py#L677-L733)
can restore prior state and step forward. The
[viewer reload](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/gui/anim_viewer.py#L485-L547)
builds a replacement and restores the playback position. A forward
authoring cursor does not preclude earlier samples after construction.

## Motion Canvas 3.17.2

```text
makeScene2D → generator and node tree → scheduled threads
            → evaluate signals on demand → Stage
```

[Generator control flow](https://motioncanvas.io/docs/flow/) lets a
scene delegate to an animation with `yield*`. [all](https://github.com/motion-canvas/motion-canvas/blob/v3.17.2/packages/core/src/flow/all.ts)
runs tasks concurrently. Property [signals](https://motioncanvas.io/docs/signals/)
can hold values or depend on other signals. A changed dependency invalidates
a cached computation, which runs again on demand.

**Title.** Keep the two generators in parallel. The second wait is the
remaining hold, which changes as the entrance moves. The join has a
different purpose from the fixed exit at 40.

```ts
function* title(word: Txt, start: number) {
  yield* waitFor(seconds(start));
  yield* word.opacity(1, seconds(8), linear);
  yield* waitFor(seconds(40 - start - 8));
  yield* word.opacity(0, seconds(6), linear);
}
```

**Travel.** The node containing the marker also owns the badge.
Scaling the parent stage around its local origin gives the desired
projected zoom directly. The title and captions are siblings of that
stage. `x` is a local position and `scale` is a multiplier.

```ts
yield* all(
  title(east(), 0),
  title(destination(), REVISED ? 12 : 8),
  waitFor(seconds(24), all(
    stage().scale(1.1, seconds(72), linear),
    marker().x(REVISED ? 300 : 400, seconds(72), linear),
  )),
);
```

**Captions.** The scene captures its project-time origin, then reads
[globalTime](https://github.com/motion-canvas/motion-canvas/blob/v3.17.2/packages/2d/src/lib/scenes/Scene2D.ts)
as a signal. Rounding recovers integral samples on this 24 fps grid.
The example supplies paging, spacing and highlighting itself. Each page
owns a visibility function. Each child owns its fill function.

```tsx
const origin = view.globalTime();
const frame = () => Math.round((view.globalTime() - origin) * 24);
const active = (a: number, b: number) => a <= frame() && frame() < b;
// Inside the page
<Txt key={word.id} text={i ? word.text : word.text.trimStart()}
     fill={() => active(word.start, word.end) ? amber : ivory} />
```

**An editor-controlled alternative.** A director can replace the first
wait on the destination branch with `yield* waitUntil('destination')`.
[Time events](https://motioncanvas.io/docs/time-events/) let the editor
move the cue. By default later events move with it. Shift preserves
later timing. [EditableTimeEvents](https://github.com/motion-canvas/motion-canvas/blob/v3.17.2/packages/core/src/scenes/timeEvents/EditableTimeEvents.ts#L51-L139)
uses a named target in scene metadata and derives the remaining wait.
A missing cue can have zero delay. For a protected exit, calculate the
remaining hold from the actual entrance, or give the exit its own fixed
branch and check that the fade fits. This alternative was studied in
source. The measured scene uses explicit frame numbers.

**Seek and rebuild.** [PlaybackManager.seek](https://github.com/motion-canvas/motion-canvas/blob/v3.17.2/packages/core/src/app/PlaybackManager.ts#L77-L104)
can find a scene by cached bounds. Within the current scene, a backward
or same-frame seek resets the scene and advances again. An ordinary
forward seek advances from current state. [GeneratorScene](https://github.com/motion-canvas/motion-canvas/blob/v3.17.2/packages/core/src/scenes/GeneratorScene.ts#L179-L292)
recalculates scene duration by stepping a runner. Resetting reconstructs
the generator. Uncontrolled effects in that generator can run repeatedly.

## The hard cut

Both individual takes looked correct for 144 consecutive samples. Joining
them revealed two different boundary conditions. At global frame 143 the
outgoing marker belongs at the right. At 144 only the incoming marker
belongs at the left. The second announcement must start at 192.

| Test | First observed result | Smallest successful correction |
| --- | --- | --- |
| JAnim, two children in [ListedTimelines](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/timeline/templates.py#L53-L58) | Two markers at 144. Against the separate captures, 11,038 pixels differed there. All other frames agreed. | Explicitly hide each child at its end. All 288 decoded frames then matched. |
| Motion Canvas, `waitFor(seconds(144))` as a fourth concurrent task | The incoming scene was active at 143. Its caption started at 191. | Remove that wait. After the other tasks, yield until the local frame reaches 144. The incoming scene then starts at 144 and its caption at 192. |

In JAnim the [child renderer](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/timeline/timeline.py#L687-L698)
admits its exact endpoint. The timeline's six-second frame count was
145. For separate deliveries use indices 0–143, or the [writer's
explicit out point](https://github.com/jkjkil4/JAnim/blob/v5.0.3/janim/render/writer.py#L313-L337).
The continuous timeline used this correction.

```python
# Second is a separate copy of Station with REVISED = True.
for cls in (Station, Second):
    child = cls().build().to_item().show()
    self.forward_to(child.end)
    child.hide()
```

Motion Canvas [waitFor](https://github.com/motion-canvas/motion-canvas/blob/v3.17.2/packages/core/src/flow/scheduling.ts)
checks the target less one frame step. An elapsed wait and the last
yielded frame can differ. The explicit guard in this scene runs after
the other branches, all of which finish before the cut.

```ts
while (frame() < 144) yield;
```

This guard cannot truncate a longer action. It is specific to the
tested rate, speed and scene. The [renderer](https://github.com/motion-canvas/motion-canvas/blob/v3.17.2/packages/core/src/app/Renderer.ts#L201-L248)
exports a sample before its end check. Bound delivery separately. These
observations concern the listed versions and examples.

## Reproduce the examples

- **JAnim.** Python 3.13, JAnim 5.0.3, Arial, OpenGL. Run
  `janim write janim_station.py Station --video --srt --to 6` per take.
  The frame comparison used `build().capture(frame / 24, transparent=False)`
  for 0 through 143 and nine additional seeks per take. Revisited pixels
  agreed. The two-child comparison used separate modules for the two
  constants and a parent with the same configuration.
- **Motion Canvas.** Use `motion-station.tsx` as a scene in a
  [Vite project](https://motioncanvas.io/docs/quickstart/) with
  `@motion-canvas/2d` and `@motion-canvas/core` 3.17.2 at 24 fps.
  For the cut comparison, include a second module with the revised
  constant. TypeScript 5.7.3 and Vite 5.4.21 passed. A separate headless
  Chrome 159 harness used the real playback manager, scene and stage at
  speed 1. It compared every frame plus eight seeks per take, including
  repeats. The 304 probes matched page text, four token fills, position,
  scale and both title opacities within 10⁻⁹ for scalars. Seek PNGs
  matched. The splice test inspected scene membership and opacity.
  A second run compared the corrected joined scene against both
  standalone takes. All 288 PNGs and 11 more seeks agreed byte for byte.
  The interactive editor export path was outside this run.
