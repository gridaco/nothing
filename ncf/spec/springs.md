# Springs

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A group can lag its own motion. A `spring` names one group, or a chain of nested groups, called its bones. When what carries a bone moves or turns, the bone swings behind it and settles. A head that turns sets its hair swinging, and an earring keeps ringing after the head stops. An animator keys the head, not the hair.
[Inverse kinematics](inverse-kinematics.md) · [Correctives](correctives.md) · [Cases](../conformance/springs/) · [Guide entry](../llms.txt)

The chapter adds one element, `spring`. A spring writes only the `rotate` of its bones. Its bones are ordinary [groups with IDs](skinning.md#group-ids), and their content draws as before.

A spring has a history, as does a [pose fade](poses.md). A spring also depends on how its inputs moved since it last started. It is still determined by the instant: seeking to a time gives what playing to it gives.

## A bob that lags

```xml
<scene width="200" height="100" frame-rate="24" background="#FFFFFFFF">
  <group id="base">
    <animate attributeName="translate-x" fill="freeze">
      <key frame="0" value="0" ease="hold"/>
      <key frame="1" value="24" ease="hold"/>
      <key frame="48" value="24"/>
    </animate>
    <spring bones="bob" frequency="2" damping="0.2" reach="48"/>
    <group id="bob" pivot-x="100" pivot-y="20">
      <shape>
        <path d="M94 20 L106 20 L106 80 L94 80 Z"/>
        <fill><paint><solid color="#000000FF"/></paint></fill>
      </shape>
    </group>
  </group>
</scene>
```

The bob hangs 60 down from its pivot (100, 20). At frame 1 `base` jumps 24 to the right. The bob's pivot jumps with it, but the bob does not turn with the jump. It swings: its lower end trails left, then rings past the vertical and settles about twice a second.

| Change or sample | Expected result |
| --- | --- |
| Frame 0 | Nothing has moved. The bob hangs straight, at `rotate` 0. |
| Frame 1 | The jump arrives in one step. The bob's `rotate` is 0.5 rad, 28.648°, clockwise about (124, 20). Its lower corners are at (100.5, 75.5) and (90.0, 69.8). |
| Frame 2 | 19.469°. Frame 4 is −4.346°: it has swung past the vertical. |
| Frame 24 | 2.290°. The swing has decayed below a tenth of its first value. |
| `damping="1"` | No ringing. The bob leans, dips once just past the vertical and settles. |
| `resets="12f"` | At frame 12 the swing stops dead, and the bob hangs straight until the base moves again. |
| Seek straight to frame 24 | 2.290°, the value of playing from frame 0. |

## The spring element

`<spring>` is a direct child of its first bone's parent: a group, an inline sequence or the scene. It has no children, takes no track and takes no drawing slot. Its position among the parent's children does not change paint order. Other attributes follow the [host attribute rule](README.md#source-and-names).

| Attribute | Value |
| --- | --- |
| `bones` | Required. One or more group IDs separated by whitespace, each listed once. Each bone after the first is a direct child group of the one before. |
| `frequency` | Required. The natural frequency, in hertz. One number for every bone, or one per bone. |
| `damping` | Required. The damping ratio of the continuous model. One number, or one per bone. |
| `reach` | Required. The distance from the pivot to the swinging mass, in the units of the timeline's root. One number, or one per bone. |
| `resets` | Optional. One or more instants on the spring's timeline, strictly increasing, where the spring starts again. |

Every value of `frequency`, `damping` and `reach` is a finite number greater than 0. A list has as many numbers as `bones` has groups. Each instant of `resets` is written as `begin` is: an integer frame count followed by `f`, or exact seconds followed by `s`. [Sequence timing](sequences.md#sequence) Every attribute is static.

A *chain* is one `spring`. Its bones swing one inside the other: a ponytail of three links is one spring with three bones. A spring of one bone is a pendulum.

### Groups a spring names

`bones` names groups of the spring's document. Each named group meets the three conditions of a [bone](skinning.md#bones):

- **The same timeline.** The group and the spring have the same nearest enclosing inline sequence, or neither has one.
- **Outside every shape.** The group has no `shape` ancestor.
- **No locator.** Neither the group nor any of its ancestors on the timeline carries `u`, `v`, `along` or `vertex`.

Because the spring is a direct child of the first bone's parent, and the other bones are nested inside the first, the first condition always holds.

Then:

- **A bone is in at most one spring.**
- **A bone is in no IK chain.** A [chain](inverse-kinematics.md) sets its bones' `rotate` from the goal, and a spring on top would move the tip off it. A spring bone may lie inside a chain's bone, such as a tassel at an ankle, and a chain may lie inside a spring bone.

## The model

Take one spring bone at one instant of its timeline. Its *kinematic pose* is the pose after keys, keyed morphs, [spring outputs](physics.md) and [IK chains](inverse-kinematics.md#evaluating), with its own `rotate` at that value and every spring bone among its ancestors already turned. In that pose:

- **P** is the bone's pivot in the [root](skinning.md#evaluating): its translate plus its pivot, mapped by its parent's map to the root.
- **θ** is the bone's [world angle](correctives.md#world-angle), in radians.
- **x̂** = (cos θ, sin θ) is the direction of its local x axis in the root.
- **ρ** is −1 when the bone's map to the root reflects, with a negative determinant, and +1 otherwise.
- **σ** is −1 when the bone's parent's map to the root reflects, and +1 otherwise.

A spring adds an offset φ to the bone's angle in the root, so that the bone points at ψ = θ + φ. ω = φ′ is its rate. With ω₀ = 2π · `frequency` and ζ = `damping`:

```text
φ″ = −ω₀² · φ − 2ζω₀ · φ′ − θ″ + ρ · (x̂ · P″) / reach
```

The bone behaves as a mass at distance `reach` from P, hanging along the bone's local +y axis, held toward θ by a damped spring:

- **Turning.** When θ turns, the mass keeps its direction at first: −θ″ turns φ the other way. A head that turns leaves its hair behind for a moment.
- **Pushing.** When P accelerates along x̂, the mass trails behind. A pivot pushed right turns a bone that hangs down clockwise, its lower end trailing left. Acceleration along the bone itself, such as a lift straight up for a bone that hangs down, does not swing it.
- **The side of the mass.** The local +y axis is x̂ turned a quarter clockwise on screen, with y down. Under a reflection it is a quarter counterclockwise, and ρ flips the push to match. A mirrored rig swings as the mirror image of the unmirrored one.
- **Small angles.** x̂ is taken at θ, not at ψ. The model is linear in its inputs, so a stronger push gives a proportionally larger swing, and a step input decays and never grows.
- **Settling.** With nothing moving, φ returns to 0 at the frequency and damping given. ζ = 1 returns without ringing, as fast as that allows.

## Steps

A spring runs on steps of **h = 1/240 s**, a constant of the format. Step k is the instant k·h on the spring's timeline. Every input is read at step instants, never at frames. At 24, 30, 48, 60 and 120 frames per second every frame is a step.

### Start

Step 0 is a start. So is the step of each reset: a reset at instant r starts step ⌈r / h⌉. A reset that falls between two steps therefore takes the next one, and a reset at or before 0 changes nothing. The *start* of step k is the latest start at or before k.

At its start s a bone is settled: φ_s = 0 and ω_s = 0. An input at a step before s reads its value at s, as if the bone had been still until then.

### The update

For k after its start, in binary64 and in this order:

```text
a_k  = (P_k − 2·P_{k−1} + P_{k−2}) / h²
θ″_k = (wrap(θ_k − θ_{k−1}) − wrap(θ_{k−1} − θ_{k−2})) / h²
α_k  = −ω₀²·φ_{k−1} − 2ζω₀·ω_{k−1} − θ″_k + ρ_k · (x̂_k · a_k) / reach
ω_k  = ω_{k−1} + h·α_k
φ_k  = φ_{k−1} + h·ω_k
```

P_k, θ_k, x̂_k and ρ_k are the inputs at step k. wrap maps an angle into (−π, π], as wrap(x) = x − 2π · ⌈(x − π) / 2π⌉. A kinematic turn of half a revolution or more between two steps therefore reads as the shorter way round.

The update is semi-implicit Euler: the rate first, then the offset from the new rate. Accelerations are second differences of the inputs, so a held key, which moves an input in one step, delivers its whole change as one impulse.

### Output

At step k the bone's `rotate` is its kinematic value plus σ_k · φ_k, in degrees. σ turns the offset so that the bone turns by φ in the root, also under a mirrored parent.

### Between steps

At an instant t ≥ 0, let k = ⌊t / h⌋ and f = t / h − k, computed exactly from the rational instant. Then

```text
φ(t) = (1 − f) · φ_k + f · φ_{k+1}
```

with each of φ_k and φ_{k+1} computed from its own start. The bone's `rotate` at t is its kinematic value at t plus σ · φ(t) in degrees, with σ from its parent's map at t. When f = 0, φ(t) = φ_k and step k + 1 is not read. For t < 0, φ(t) = 0.

A sample at t *reads* every step from the start of k up to k, and also step k + 1 and the steps from its start when f > 0.

### Chains

Within one step, spring bones update in document order of their groups, across every spring on the timeline. A group comes after its ancestors in document order, so a parent always updates before its child. A bone's P_k and θ_k include the offsets φ_k of every spring bone among its ancestors, already updated in this step. Spring bones that are not nested do not read each other.

At its first step a child keeps its world angle while its parent swings, because the parent's φ enters the child's θ″.

## Clock

The spring's timeline is the timeline its bones run on. For a scene's content it is the scene's own time, which is source time when the scene is placed by `sequence href`. For an inline sequence's content it is that sequence's source time.

- **Use the source history.** A placement’s `begin` does not reset the spring. At the same source time, two copies with the same input history show the same swing. A [saved performance](performances.md#saved-performances) can change the history for one copy, including before its in-point. Equal current inputs alone do not imply equal swing. [Two placements](../conformance/performances/02-pair.expect)
- **Repeats, fills and holds do not reset a spring.** At a `repeatCount` boundary, at the end of a track and at a held key, an input may jump. The jump is an impulse, and the spring keeps its swing.
- **The root, not the screen.** P and θ are measured in the timeline's root, before the camera and before the timeline's own placement transform. Neither a camera move nor a moved placement swings a spring. Motion of the bone's ancestors on the timeline does.
- **Seeking equals playing.** An implementation may keep states between samples, but every result equals the recurrence run from the last start. A cold seek to t runs about (t − start) / h steps.

## Limits

- **Frequency.** Let q = 2π × `frequency` / 240. Require q < 1, so the frequency stays below 120 / π ≈ 38.197 Hz.
- **Stability.** Require q² + 4ζq < 4 for each link, pairing its frequency with its damping ratio ζ after expanding single values. At ζ = 1, 31 Hz passes and 32 Hz fails. At ζ = 0.3, 38 Hz passes.
- **Damping.** `damping` is greater than 0. An undamped spring would ring forever and accumulate rounding.
- **One owner.** A bone is in at most one spring and in no IK chain.
- **Conformance.** A reader's φ stays within 1e-6° of the recurrence above, in binary64. Results are not compared bit for bit.

To see why damping affects the limit, hold the inputs still and eliminate ω from the update. The characteristic polynomial for φ is

```text
p(r) = r² − (2 − q² − 2ζq)r + (1 − 2ζq).
```

Both roots must have magnitude below 1 for the swing to decay. With positive q and ζ, p(1) = q² is positive and the product of the roots is below 1. Requiring p(−1) = 4 − q² − 4ζq > 0 supplies the remaining condition. At equality an alternating motion persists. Beyond it the swing can grow even after its input stops.

## Evaluating

Take one instant t of a timeline. Each stage reads only what earlier stages wrote.

1. **Keys.** Sample tracks on their ordinary or [action clocks](performances.md#local-time). Resolve keyed weights with any [saved performances](performances.md#saved-performances) and [host inputs](parameters.md). Resolve [spring outputs](physics.md#evaluating) from these weights. Blend the targets of both sets of weights.
2. **IK.** Solve each chain in document order. [Inverse kinematics](inverse-kinematics.md#evaluating)
3. **Springs.** Turn each spring bone by its offset. The offset reads the kinematic pose of stages 1 and 2 at every step it reads, and ancestor springs.
4. **Driven and combined weights.** Resolve each after the weights it reads. A drive reads world angles after stage 3, so it reads the swing. [Correctives](correctives.md#evaluating)
5. **Shape keys.** Blend the targets of driven and combined morphs. Resolve [drawing helpers](performances.md#drawing-helpers) against the resulting transforms before skinning.
6. **Skinning.** Move the blended points of each skinned contour by its bones, swinging bones included. [Skinning](skinning.md#order)
7. **Geometry.** Resolve the moved geometry and paint in [scope order](draw-order.md#painting-a-scope) as in the [shape key stages](shape-keys.md#order).

What follows:

- **The keyed `rotate` is the pose the spring swings about.** Keys and keyed morphs on a spring bone's `rotate` set θ. The swing is added to them.
- **Drives read the swing.** A corrective driven by a spring bone's angle follows the swing, as it follows keys and IK. [Case 11](../conformance/springs/11-corrective.nothing)
- **IK reads the pose before springs.** A chain whose target lies inside a spring bone reaches for the target where the keys put it, not where the swing carries it. A chain that lies inside a spring bone is solved first and then carried by the swing, so its tip leaves the goal by the swing. [Case 12](../conformance/springs/12-ik.nothing)
- **Driven and combined morphs cannot move a spring.** A spring's bones, and their ancestors on the timeline, are [read groups](correctives.md#what-a-driven-or-combined-morph-may-set). A driven or combined morph that sets their transform is refused, so nothing after stage 3 moves what a spring read. Groups inside a spring bone are not read, and may be helpers.
- **Skins follow.** A spring bone that a skin names moves the skinned points with its swing. A shape inside a bone swings with it as usual.

### Spring history

A spring reads its inputs at every step since its start. Its result at t is determined by the document and any [host parameter values](parameters.md#the-host) over that interval.

A cold seek therefore costs about (t − start) / h steps per spring: 10 steps per frame at 24 fps, and 2400 steps for a seek to 10 s. Each step evaluates stages 1 to 3 for the bones and their ancestors only. No step reads geometry, paint or text. A reader may cache states on steps, and resets bound the replay.

### Rest

[Base](animation.md#evaluation) is not an instant, so no spring runs there, and φ = 0. A spring bone's [rest](skinning.md#rest) is its Base pose: authored values, keyed morphs at their authored weight, and [IK chains solved at Base](inverse-kinematics.md#rest). IK enters the rest and springs do not. Draw skinned art in the pose Base shows, with every spring bone hanging unswung.

A spring starts settled in the pose of its start step, which need not be the Base pose. It does not swing from Base into that pose. While its inputs keep still the bone keeps its kinematic pose, and a skin it moves is at rest wherever that pose is the Base pose.

## What is reported

A strict reader refuses a document with any of these conditions and samples nothing. A best-effort reader may instead report and ignore each refused `spring`, whose bones then keep their kinematic `rotate`. Report each at the `<` of the element in the At column, with the message after the element's location. Positions in the messages are examples.

| Condition | At | Message |
| --- | --- | --- |
| Misplaced | spring | `a spring is a direct child of its first bone's parent` |
| Children | child | `a spring has no children` |
| No bones | spring | `missing required attribute bones` |
| Empty bones | spring | `bones must name one or more groups` |
| Bone listed twice | spring | `bone "a" is listed twice` |
| Not a chain | spring | `"c" is not a direct child group of "a"` |
| Unknown group | spring | `no group has id "hand"` |
| A camera or morph named as a group | spring | `"main" names a <camera>, not a <group>` · `"blink" names a <morph>, not a <group>` |
| Group inside a shape | spring | `group "pin" is declared at 48:5 inside a <shape>; a spring reads group transforms only` |
| Group placed by a locator | spring | `group "loc" is placed by a locator at 6:3`, at the group or the ancestor that carries it |
| Missing parameter | spring | `missing required attribute frequency`, and likewise for `damping` and `reach` |
| Bad number | spring | `invalid frequency "fast"; a spring value is a finite number`, and likewise for `damping` and `reach` |
| Not positive | spring | `damping must be greater than 0`, and likewise for `frequency` and `reach` |
| List length | spring | `damping has 3 values; give 1 or 2` |
| Frequency limit | spring | `frequency 40 is too high; 2π × frequency / 240 must be below 1` |
| Unstable pair | spring | `unstable frequency and damping at link 2` (links count from 1) |
| Bad reset | spring | `invalid reset "soon"; a reset is an integer frame count with f or exact seconds with s` |
| Empty resets | spring | `resets names no instant` |
| Resets out of order | spring | `resets must strictly increase` |
| Bone in two springs | the later spring | `bone "b" is already in the spring at 5:5` |
| Bone in an IK chain | spring | `bone "shin" is in the IK chain at 11:5; a spring cannot turn an IK bone` |
| Spatial trial | spring | `a spring cannot be inside a <plane>` |

A spring that is misplaced is reported with that message only. Names are looked up before the chain is checked, so an unknown second bone is reported as unknown and not as a broken chain. A frame count in `resets` resolves at the scene's rate, as for `begin`. [Correctives](correctives.md#what-is-reported) report a driven or combined morph that moves a spring's bone or an ancestor of one.

### At a sample

These conditions belong to one sample. The document is accepted. A strict reader refuses the sample that meets one and reports it at the spring. The message names the requested instant.

| Condition | Message |
| --- | --- |
| Singular map at a step | `bone "bob" has a singular world map at step 20, read by the sample at frame 2` |

A bone whose map to the root is singular has no world angle and no side to hang on. The message names the first step, in order, that the sample reads and that meets it. A sample whose steps all keep clear of it renders, so a reset after the singular steps clears every later sample. [Case 14](../conformance/springs/14-sample-refusals.nothing)

A condition of stages 1 and 2 that would refuse a sample at a step's instant, such as an [IK chain's](inverse-kinematics.md#at-a-sample), refuses every sample that reads that step. Its message names the step, as `at step 20`, in place of the frame.

## Editing

| Gesture | Source patch |
| --- | --- |
| Retime or move the head | Keys on the head or on a group that carries it. The hair follows with no edit. |
| Stiffen or soften a swing | `frequency`. Its unit is hertz, so a swing twice as quick is twice the number. |
| Make a swing ring less | `damping`, toward 1. |
| Swing more for the same motion | `reach`, smaller. A turn of the parent swings the same whatever `reach` is. |
| Tune one link of a chain | Its value in a per-bone list. |
| Settle at a cut | A reset at the cut's instant. |
| Rename a group | The group's `id`, and every spring `bones`, IK `bones` and `target`, drive `from` and `to`, and skin `bones` that names it. |

A lowering for a reader without springs can bake each spring bone's sampled `rotate` into keys at each frame and remove the spring. The baked keys go stale when anything upstream is edited.

## Vocabulary

| Kind | Owner | Name | Values | Meaning |
| --- | --- | --- | --- | --- |
| element | `scene`, `group`, `sequence` | `spring` | | Makes a chain of groups lag the motion that carries them. |
| attribute | `spring` | `bones` | | The chain's groups, outermost first. |
| attribute | `spring` | `frequency` | | The natural frequency in hertz. |
| attribute | `spring` | `damping` | | The damping ratio. |
| attribute | `spring` | `reach` | | The distance to the swinging mass. |
| attribute | `spring` | `resets` | | Instants where the spring starts again, settled. |

## SVG interchange

SVG has no springs. An exporter writes each spring bone's `rotate` as keys at each sample, and reports that the springs are lost.

## Outside this chapter

1. **Rest angle, hang and stops.** A bone swings about its kinematic angle. A share of the parent's turn kept at rest, a *hang*, and a stop that keeps a lock off an eye are outside Level 1. Their meaning is not settled: does a hang scale the turn since rest or the parent's world angle, and is a stop a clamp on φ, on ψ, or a stiff one-sided spring? A spring that answers only to turns needs a very large `reach` today.
2. **The hang direction.** The mass hangs along the bone's local +y axis. A link drawn pointing sideways needs a `rotate` at rest that points its +y along it, or a per-bone direction outside Level 1.
3. **Small angles.** x̂ is taken at θ, not at ψ. The full pendulum, at ψ, whips more at large swings, and a large step input can then grow. The linear model was judged by eye on the study's characters.
4. **Moving placements do not swing.** A spring inside a placed scene does not feel the placement's motion, so a character carried across the frame by its placement does not swing its hair. Measuring P in the outermost root would make φ depend on the placement and break the one simulation that placements share. Carry the character with a group inside its own scene.
5. **Off-step resets.** A reset between two steps takes the next step. A diagnostic would be stricter.
6. **Scale in the rig.** `reach` is in root units, so a rig scaled down inside its own scene swings more. Under an ancestor's unequal scale or skew, turning `rotate` by σφ does not turn the world angle by exactly φ.

## Design evidence

**Precedents.** [Spine physics constraints](https://esotericsoftware.com/spine-physics-constraints#FPS) let the author choose an update rate. NCF fixes the step at 1/240 s and replays from a known start so independent readers can reproduce the swing at any seek time.

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| Springs are live, with history. | Bake springs into keys on helper groups. | Baked swings go stale on every retime of what carries them. In the study a retime left the hair swinging six frames early. Live springs re-settle by themselves. |
| The step is 1/240 s, a constant in seconds. | Steps on the frame grid. | A frame-rate edit keeps `time=` keys at their instants, so the hair at an instant must not change with it. 1/240 s divides the common rates exactly. |
| `frequency` in hertz and `damping` as a ratio. | Stiffness per frame. | They keep their meaning when the rate or the step changes, and an author tunes in units they can read. |
| Semi-implicit Euler, binary64, written out. | Leave the integrator to the reader. | Readers agree within 1e-6°, and the cases can say so. |
| The spring is a child of the first bone's parent, one per chain. | One element per bone, inside it. | It matches `ik`. A chain's links share their settings or list them in one place. |
| Inputs are measured in the timeline's root. | In the outermost root, on screen. | One simulation serves every placement, and a camera move never swings hair. A moving placement does not either, an open limit. |
| A placement's `begin` is not a start. | Start at each placement. | The swing at a source instant is the same in every placement. |
| Start settled, with still inputs before the start. | Start from the Base pose, or from rest in motion. | Nothing swings at the first frame, whatever pose the keys open on. |
| Resets are authored. | Reset at repeats, fills or cuts. | A looping wag keeps its swing. A reset is where the author wants a cut, and it bounds a cold seek. |
| Springs run after IK and before drives. | Before IK, or after drives. | A tassel swings with a solved leg, and a corrective follows the swing. |
| Springs do not enter the rest. | Settle them at Base. | Base has no instant to run from. The art at rest is the unswung pose. |
| Refuse a spring on an IK bone. | Let the spring turn it after the solve. | The chain's tip would leave its goal. |
| The push reads ρ · x̂, taken at θ. | x̂ alone, or the axis at ψ. | With ρ the mass hangs along local +y under a reflection too, and a mirrored rig swings as a mirror image. Taken at θ, the model stays linear. Without a reflection it is x̂ alone. |

**What ran.** Before this chapter, a working-group study rigged two characters with these rules. A ponytail of three links on one spring, side locks and hoop earrings swung live. A retime of the shot's wave was two edits, and the hair and hoops followed; with baked swings the same retime needed twelve, and the hair stayed stale. Three authors new to the rules wrote a skinned tail on springs correctly at the first attempt. The cost is replay: a cold seek to the last of 288 frames took 240 ms in the study's script reader, almost all of it springs replaying from 0. The [cases](../conformance/springs/) carry expectations derived from this chapter for an implementation. [Conformance](../conformance/README.md#springs)
