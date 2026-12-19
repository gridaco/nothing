# Performing a shared character

**Ratified on 2026-12-14.** The [owner decision](review/README.md#approved-scope)
adopted actions with optional fades, placement performances, selective
following and one-bone aim. [Character performances](../../spec/performances.md)
defines the Level 1 behavior. This record preserves the edits and alternatives.
[Issue 195](https://github.com/gridaco/nothing/issues/195) · [PR 197](https://github.com/gridaco/nothing/pull/197)

## Decisions

| Designer's edit | Evidence | Decision |
| --- | --- | --- |
| Delay a wave, reuse it over a march and adjust both wrists once | [Wren](acting/README.md) needs 63 time edits on ten tracks. After six setup keys, one play time moves the gesture. | Keep named actions with keys on the owners. Allow explicit fades on each play and default to a cut. |
| Direct two copies of one character independently | [Arcade](performers/README.md) blinks on one side and looks across on the other. An edit to the shared bun changes both. | Keep source-local parameter tracks and action delays on an explicit placement child. The two pre-trial readers reject it. |
| Follow the horizontal position of a solved foot, aim a bone and pick up a cup | [The helper case](../../conformance/performances/03-helpers.expect) separates following a solved pivot from sharing authored keys. | Keep one-way constraints on drawing helpers. Defer switching parents and general constraint networks. |
| Redraw one direction of a talking head | [The portrait](portrait/README.md) uses one product per drawing. A corner or neutral edit changes one point pair. | Document the existing recipe. A direct table could save six drives, nine products and one list of 63 points. |
| Smile at 60% while speaking and blinking | [The grin](portrait/README.md#smile-through-speech) releases at 76. A product also attenuates the jaw. | Use named morphs and combined weights. Wait for a case requiring a preset to rewrite controls shared by several consumers. |
| Infer heel, contact shadow and gaze corrections from motion | [The five baked tracks](acting/corrections/README.md) contain 317 keys. Existing drives approximate 99 shadow keys with peak opacity error 0.02660. | Keep all exact keys in Wren. Defer a speed operator. A stopped foot admits two different heel poses. Maximum alone cannot reconstruct the missing gaze input. |

## Play a gesture

[Moho actions](https://www.lostmarble.com/moho/manual/tut05/06/index.html)
provide a reusable gesture. [Spine tracks](https://en.esotericsoftware.com/spine-applying-animations)
let a gesture play over locomotion. The edit that separates a shared
offset from an action is adding a second occurrence and then revising the
wrist once. Keeping each track with its owner lets the author keep the
sleeve bound to both shirt and arm. It also accommodates unnamed groups.

In the [two-bar case](../../conformance/performances/01-actions.nothing),
change the first play from `4f` to `10f`. At frame 4 the first bar now
starts at x = 4. At frame 10 it reaches x = 40. The other play still
begins at frame 16.

```xml
<action id="wave" dur="8f">
  <play begin="4f"/>
  <play begin="2/3s" rate="2" repeatCount="2" fill="freeze"/>
</action>
```

- Declare an action on the scene. Require a scene frame rate and a unique
  action ID using ASCII letters, digits, underscore or hyphen. Action IDs
  have their own scope. Supply a positive duration and at least one play.
  A play requires a start. Both times accept frames or exact seconds.
  The positive integer or rational rate and positive integer repeat count
  each default to one. Fill defaults to `remove`.
- Set `action="wave"` on an `animate` under a group, shape, morph, mesh,
  warp, IK or helper constraint on the scene's 2D timeline. Local keys,
  including track repeats, must fit in [0, duration]. A play does not
  retime sequences, camera cuts, audio, resets or the simulation clock.
- For start B, duration D, rate R and count N, play on [B, B + ND/R).
  Local time is ((t − B)R) mod D. Freezing a play holds local time at D.
  A track still needs its own freeze to retain its terminal value.
  At a repeat boundary evaluate local zero. Base ignores timed keys.
- A contributing track's priority is B plus its first local key time
  divided by R. Ordinary tracks use their first scene key. Latest wins
  across all active and frozen contributions. Equal priorities prefer the
  later play of the same track, then the later track in source order.
  Release reveals the next eligible contribution at the current time.
  With no fades this is a cut. Plays never pause the underlying clock.
- Optional `fade-in` and `fade-out` each default to zero. Express them
  as nonnegative scene times. Their sum must fit within ND/R. A frozen
  play cannot fade out. Ramp the influence linearly from zero to one
  on entry and from one to zero on exit, once across all repeats.
  The envelope starts at B even for a track whose first key comes later.
  A local track outside its active or frozen interval contributes nothing.
- Stack contributing values from earliest to latest priority, starting
  with the authored property. For a partial influence w, replace the
  lower value L by L + w(U − L), where U is the current track sample.
  Use the authored numeric rotation without wrapping it. Apply the ramp
  to translate, rotate, scale, pivot, skew-x, x, y, weight and mix.
  Opacity ramps only on a track with a linear or spline segment.
  Held drawings and all remaining properties switch at the authored
  instants even at zero transform influence. The [interruption case](../../conformance/performances/04-interruption.expect)
  places the upper track first in the file to exercise this rule.
- Report an invalid declaration at the action or play, and a missing
  action or a segment that overflows at the track. N4 includes the last
  referenced play end when inferring project length. The [project test](../../../runtime/engine/tests/rig_drafts.rs)
  reads frame 14 of a 15-frame project. Edit play times and local keys
  in their own elements. The unscoped scalar editor refuses action tracks.

## Direct one placement

[Character Animator](https://helpx.adobe.com/adobe-character-animator/desktop/recording-and-playback/refining-a-recorded-performance.html)
lets a shot override puppet parameters. A different source in-point
also changes Wren's foot plant and camera. The [paired pendulums](../../conformance/performances/02-pair.nothing)
instead share the same in-point and keep the ordinary marker synchronized.

```xml
<sequence href="placed/step.nothing" begin="0f" dur="48f" source-start="0s"
          translate-x="100">
  <performance inputs="step.delay=6f blink=1"/>
</sequence>
```

The [placement rules](performers/README.md#shot-and-source) apply to
parameters. A separate `ID.delay=TIME` delays every play of that action
in the immediate source by a nonnegative time. Frame units use the
source rate. Changing `6f` to `1/8s` moves the impulse from frame 7 to 4
at 24 fps. Reject duplicate or unknown delays. A host cannot assign
delays through `--set`. A delay never extends the enclosing placement.

Evaluate the full source history with these inputs, including time
before the in-point. Host values win over saved values, then authored
keys. Global host values continue through references. Saved values stop
after one edge. Equal source and time alone cannot identify a cached
pose. The [snapshot tests](../../../runtime/engine/tests/rig_drafts.rs)
cover editing one occurrence, retiming a play and rendering an older
snapshot again.

## Follow or aim

[Spine transform constraints](https://en.esotericsoftware.com/spine-transform-constraints)
can copy selected transform components. [One-bone IK](https://en.esotericsoftware.com/spine-ik-constraints)
aims a bone at a target. For Wren's authored shoe translation a shared
morph already saves 26 duplicated keys. Parenting the shadow to the shoe
also copies the lift and rotation. An [attachment](../../spec/attached-drawables.md)
can follow a shape or contour. The [Wren prop trial](acting/README.md#carry-a-cup-and-point-at-a-ball)
checks the hand acting independently of an upright cup. The [distinguishing scene](../../conformance/performances/03-helpers.nothing)
needs the world x coordinate of the ankle after a two-bone solve.

1. Place one `follow` or `aim` inside the receiving group. Require
   `target` to name a group on the same timeline. Use its final pivot,
   including IK and springs. Work in timeline coordinates before the camera.
   Resolve Base with authored transforms and static mix before skin binding.
2. `<follow target="ankle" axis="x"/>` moves only the horizontal component
   of the receiver's pivot. Axis defaults to `xy` and also accepts `y`.
   Project the displacement onto the selected world axes, then take it
   through the inverse linear map of the receiving parent. This may
   change both local translations. Offsets belong on the child drawing.
   Changing x to y moves the shadow's first corner from (90, 90) to
   (50, 48) at frame 1.
3. `<aim target="ball"/>` turns local positive x toward the target in the
   receiving parent's space. Account for a reflected parent and negative
   local x scale. At distances up to 1e−10 parent units keep the authored
   rotation. Take the shortest turn, choosing +180° at the seam.
4. On either constraint, `mix` defaults to 1. Key it in [0, 1]. Apply
   the clamped fraction of the displacement or turn to the current pose.
   Zero bypasses the solve. The cup meets the hand at 1, follows until
   3 and then uses its authored table position. A mismatched release
   pose would jump. No world-space reparenting or offset capture occurs.
5. Restrict receivers to drawing helpers. They cannot move a group read
   by IK, a spring or a drive, including through an ancestor. Neither
   target nor parent may depend on another constraint. Reject feedback,
   cross-timeline reads, locators, attached groups, warps and planes
   at the constraint. Report a singular receiving parent, zero aim x
   scale or nonfinite result at the active constraint.

## Compatibility and review

Actions and helper constraints activate rig semantics. A bare `action` attribute
on an animation remains opaque until a scene declares an action.
A `performance` child leaves the enclosing scene's rig profile unchanged.
Both readers at `8bfb682c` rejected the child. The earlier namespaced
attribute remains opaque. [Migrate those trial scenes explicitly](performers/README.md#migrate-the-earlier-trial).
The [inventory](../../spec/vocabulary.tsv) and [WebIDL](../../spec/scene.webidl) include the five new elements.
A sampled SVG carries the visible result at one instant. It loses play
references, constraints, source inputs, dynamics and editable relationships.

The [interrupted wave](acting/interruption.md) compares an immediate
replacement with four-frame transitions. The owner selected explicit
transitions with a default cut. A definition shared across
different rigs and an interactive editing workflow remain unproven.
The [evaluator checks](../../shared/motion/tests/performance.rs) also cover
overlapping plays and a sprung target during backward seeks.
The [four cases](../../conformance/README.md#performances) contribute
103 expectations to the Level 1 totals.

## Native playback sample

This initial measurement preceded the [ratification run](review/README.md#native-playback).

The [N4 probe](../../../runtime/docs/performance.md#measure-a-rig) measured
completed RGBA, including readback, on an Apple M2 Pro, macOS 27.0,
using release GPU Skia and Metal. These are local observations on the
trial branch based on `8bfb682c`. They exclude encoding and presentation.
The first solo run began near the end of an engine test build. The
machine was otherwise in ordinary desktop use. Treat the small sample
as a check on feasibility.

Generate [the acting scenes](acting/README.md#reproduce), copy
`duet.nothing` to `solo.nothing` and remove only the second sequence.
Keep the same 1440 × 1080 output, 24 fps and native scale. From `runtime/`,
set `out` to the absolute path of that directory. Repeat the first two
requests in separate processes three times per scene, alternating solo
and duet. Run memory sampling separately.

```sh
cargo build --release --locked -p nothing-engine --no-default-features --features skia-gpu --example rig_frame
probe=target/release/examples/rig_frame
frames=204,205,206,207,208,209,210,211,212,213,214,215,216,217,218,219,220
for scene in solo duet; do
  "$probe" "$out/$scene.nothing" --frames "$frames"
  "$probe" "$out/$scene.nothing" --frames 218,26,210,56,212,218
done
```

| Observation | One Wren | Two Wrens |
| --- | ---: | ---: |
| Open to frame 218, median of three fresh processes | 214 ms | 364 ms |
| Contiguous requests, median and nearest-rank p95 over 48 warm paints | 20.1 / 26.0 ms | 37.8 / 44.7 ms |
| Warm paints over 41.67 ms | 0 of 48 | 4 of 48 |
| First visits to 26, 210, 56 and 212 after 218, median of 12 requests | 21.1 ms | 43.3 ms |
| Peak sampled Metal allocation on the contiguous run with `--gpu-memory` | 391 MiB | 528 MiB |

The final revisit to 218 is excluded. Initial load varies substantially.
Opening at 204 took 1.70 s on the very first solo run, with a median of
227 ms over the three solo runs. Two characters can exceed the 24 fps
budget before presentation. This trial makes no real-time guarantee.
