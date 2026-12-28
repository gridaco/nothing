# SDK capability matrix

**Ratified for internal development · 18 December 2026 · dev30**

The [dev31 regression results](semantics.md#regression-results) update the
playback and edit evidence. On 24 December the
[provisional shader](../../ncf/spec/filters.md#shaders) added ten Level 2 rows
to both writers. TypeScript also gained the filter it stands in and one still
camera to hang it on.

This is the scope of the [SDK parity checks](README.md). Start here to
decide which writer owes a capability and which result to verify. The
[NCF specification](../../ncf/spec/README.md) defines saved meaning.
The [Nothing contracts](../../runtime/spec/README.md) define native behavior.
[Public support](../../runtime/wg/sdk-harness/milestones.md#next-decisions) is a separate decision.

## What counts as complete?

- **Python** must expose all ratified Level 1 operations, the six
  approved Level 2 brush rules and the provisional shader through
  documented calls. Keep the editable
  relationship. Handwriting XML or baking the result loses that evidence.
- **TypeScript** targets the explicit subset below. Check its declarations
  with a strict consumer and its JavaScript behavior at runtime. The rest
  of the Python surface incurs no TypeScript obligation in this profile.
- **Both writers** owe the same outcomes for shared edits. Preserve exact
  clocks, units, order, controls, ownership and omissions. Match the
  expected change independently, preserve old captures, refuse a bad
  revision without damage and retry on the same live handle. Names,
  language types, exception classes and XML formatting may differ.
- **Nothing** must be evaluated separately for opening, calculation, pictures,
  audio and transport. A reader can accept an edit it cannot draw.
  A correct still cannot establish playback through a cut.

The baseline is NCF 0.9.0 with the decisions in this checkout,
Python `0.9.9.dev30` and TypeScript/JS `0.9.9-dev.30`. The
[version policy](../../runtime/RELEASING.md#libnothing-and-the-runtime-version)
ties package releases to Nothing. Neither a package version nor a successful
build changes the file profile.

## Structural scope

The [resolved model](../../ncf/spec/type-model.md) counts an element, child
slot membership, field, enum choice, track and morph target separately.
The [existing inventory](../python/parity/coverage.txt) retains the
details, including defaults, units and excluded trial members. Use
[`matrix.py --rows`](README.md#check-the-capability-matrix) for one row per
address, including the actual files that exercise it. This table counts
**emitted syntax**, including fixed output. It grants no semantic credit.

| Profile | Elements | Children | Fields | Choices | Tracks | Morph targets | Total |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Python L1 | 50 | 141 | 226 | 70 | 151 | 109 | 747 |
| Python L2 | 2 | 4 | 13 | 6 | 11 | 0 | 36 |
| TypeScript L1 | 18 | 22 | 58 | 7 | 10 | 0 | 115 |
| TypeScript L2 | 2 | 4 | 3 | 0 | 1 | 0 | 10 |

Python's two rows cover the whole target. The TypeScript entries overlap
them. Its ten Level 2 entries are the shader. Trial entries are excluded from both denominators, even
when attached to an included element. A new approved rule without new
syntax still needs an edit and an independent expectation.

## Authoring and native evidence

Each NCF element has one home below. An attribute, track or morph belongs
to its owner. A child relation belongs to its parent. Follow the links
for individual calls and cases. The [Python surface index](../python/harness/surface.md)
covers the returned handles. The [TypeScript table](#typescript-structure)
sets the exact structural boundary.

**Read the last three columns per example.** Open means that Nothing accepted
a file containing the operation. A named frame, value or mix is a
narrow comparison with a control. Transport means an actual playback
or seek test. A dash means no evidence claimed at that stage. Outside
means outside that writer's target. No result extends to every member
of a family or transfers from one writer's samples to the other.

The native column links to the smallest available check for each family.
The picture comparisons use Python or format fixtures. The TypeScript
consumer has a separate [sample result](#structural-baseline).

| Family | NCF elements | Python | TypeScript | Native reader | Evaluation, picture or mix | Transport |
| --- | --- | --- | --- | --- | --- | --- |
| Scene | scene group | `Scene`, `group`, inherit a viewport | Sized scene, nested groups | Open | [Two viewports, one drawing](../python/parity/test_pictures.py) | — |
| Geometry | shape circle rect ellipse line polygon polyline path boolean | Direct geometry, attachments, Boolean operations | Group circles and rounded rectangles | Open | [Anchors and animated points](../python/parity/test_pictures.py), [union boundary](../python/harness/graphics_limits.py) | — |
| Paint | fill paint solid gradient stop image | Ordered paints, ramps and image fills | Solid RGBA | Open | [Local gradient and native-size image](../python/parity/test_pictures.py). See ramp limits below. | — |
| Ink | stroke trim brush | Stroke, trim and brush controls | Outside | Open | [Width, reveal, lap and scatter](../python/parity/test_pictures.py) | — |
| Lettering | text span | Text, spans, styles and copy keys | Centered single line and colored spans | Open | [Inherited size after release](../python/parity/test_pictures.py), [project fonts](../python/harness/measurement_pictures.py) | — |
| View | camera | `camera` and `cut` | One still camera, for its shader | Open | [Pick and render the camera cut](../../runtime/engine/tests/ncf_cutover.rs) | — |
| Effects | filter backdrop-filter blur box-shadow inner-shadow drop-shadow shader param | Source effects, backdrop blur and the author's own shader | The author's own shader on groups, links, shots and the camera | Open | [Placement scope and isolation](../python/parity/test_pictures.py) | [Backdrop frame 1 matches direct seek](../../runtime/engine/tests/ncf_cutover.rs) |
| Coverage | mask clip | Masks and mesh clips | Outside | Open | [Held mask modes and invisible mesh ink](../python/parity/test_pictures.py) | — |
| Tracks | animate key | Exact keys, easing and retained tracks | Linear and hold on eleven targets | Open | [Overlaps, repeats and release](../python/parity/test_pictures.py) | — |
| Actions | action play | Bind and replay a local gesture | Numeric group gesture, exact play retiming | Open | [Fades against underlying motion](../python/parity/test_pictures.py) | — |
| Placement | sequence | Inline, linked and media placements | Linked drawings and checked shots | Open | [Two clocks and changed order](../python/parity/test_pictures.py), [nested PCM windows](../../runtime/engine/tests/ncf_cutover.rs) | — |
| Direction | performance | Set or release inputs on one use | Frame delay, scalar or keyed parameter and release | Open | [Delay plus constant](../python/parity/test_pictures.py), [sub-float times](../../ncf/shared/motion/tests/evaluation.rs) | — |
| Morphs | morph morph-target | Define weights and target values | Outside | Open | [In-between on one field](../python/parity/test_pictures.py) | — |
| Deformation | skin mesh warp | Bind paths and meshes, rebind weights | Outside | Open | [Skinned mesh inside a warp](../python/parity/test_pictures.py) | — |
| Constraints | ik follow aim drive | Declare IK, aim, follow and corrective drives | Outside | Open | [Solved ankle, selected axes and corrective](../python/parity/test_pictures.py) | — |
| Response | spring | Bone and morph springs | Outside | Open | [Two histories at one instant](../python/experiments/swing_pair/tests.rs), [backward seek](../python/parity/test_pictures.py) | — |
| Poses | combine input pose | Combine weights and choose parts | Outside | Open | [Repeated operands and paired part fades](../python/parity/test_pictures.py) | — |

### TypeScript structure

This is the reviewed list for the [typed departure board](../js/test/profile.ts).
The audit expands each row to one element and the indicated members.
A dash denotes an empty set. The writer has no morph targets in this
profile. Directing a parameter in a linked drawing uses `performance`.

| Element | Children | Fields | Choices | Tracks |
| --- | --- | --- | --- | --- |
| action | play | dur id | - | - |
| animate | key | action attributeName fill repeatCount | fill=freeze fill=remove | - |
| camera | filter | center-x center-y id roll zoom | - | - |
| circle | - | r | - | - |
| fill | paint | - | - | - |
| filter | shader | - | - | - |
| group | animate filter group shape | opacity rotate scale-x scale-y translate-x translate-y | - | opacity scale-x scale-y translate-x translate-y |
| key | - | ease frame time value | ease=hold ease=linear | - |
| paint | solid | - | - | - |
| param | animate | name value | - | value |
| performance | - | inputs | - | - |
| play | - | begin fade-in fade-out fill rate repeatCount | fill=freeze fill=remove | - |
| rect | - | anchor-u anchor-v corner-radius height width | - | - |
| scene | action camera group sequence | background camera frame-rate height width | - | - |
| sequence | animate filter performance | begin dur href opacity rotate scale-x scale-y source-start translate-x translate-y | - | scale-x scale-y translate-x translate-y |
| shader | param | href | - | - |
| shape | circle fill rect text | translate-x translate-y | - | - |
| solid | animate | color | - | color |
| span | fill | - | - | - |
| text | span | font-family font-size font-weight text-anchor x y | text-anchor=middle | - |

For example, fixed rectangle anchors of 0.5 and a rotation of zero appear
on disk. Neither is a caller-selectable value here. Static group position
and opacity are selectable. The five group channels animate translation,
scale and opacity. The four sequence channels belong to checked placements.
Only a span exposes the solid color channel. Ordinary shapes return no
handle, so a shader for one of them belongs on a group around it. The
camera holds still. Only the controls of its shader take keys. See
[the JS guide](../js/README.md) for units and omissions.

## Shared edits

The [18 behavioral requirements](../../runtime/wg/sdk-harness/behavioral-parity.md)
and [precision regression](../../runtime/wg/sdk-harness/authoring-review.md#saved-parameter-timing)
remain in force. The four [portable scenarios](check.py) exercise parts of
them and the newer editorial operations. These are different units of
evidence. The original [full comparison](../../runtime/wg/sdk-harness/authoring-review.md#decisions-by-case)
is a dated result, never a substitute for rerunning a changed case.

| Cases | Required outcome in both languages | Maintained comparison |
| --- | --- | --- |
| Direct a copy | Discover only local declarations. Direct the right bird. Check names and mixed units when the source clock is known. Release a parameter separately from a same-named action. | [Birds](check.py) preserves the left link, refuses duplicate keys and clears the right controls. The [semantic audit](test_direction.py) exercises both writers, known shots, reader diagnostics and strict pictures. |
| Revise a retained key | Keep the ticket in its parent's coordinates. Preserve repeat omission, refuse an ambiguous key and edit through the retained track in its original unit. | [Station](test_films.py) checks both ticket parents against screen positions. [Two hops](check.py) separates a bound key from a play. [JS](../js/test/consumer.test.mjs) distinguishes overlapping tracks. |
| Place a shot repeatedly | Keep 45 independent placements and an unchanged source. A middle-window edit leaves the opening and finale intact. | [Parade](check.py) changes and restores each delay and key separately. [Lucky Cats](test_films.py) checks the group edit, protected delays and cut boundaries. |
| Retime a play | Compute exact duration over repeats and fades. Refuse an overrun atomically and retime just the second play. | [Parade and two hops](check.py), [sample expectations](../../runtime/wg/sdk-harness/behavioral-parity.md#the-second-play). |
| Validate and recover | Preserve close instants, reject lossy conversions, distinguish zero from omission, detach snapshots and recover an incomplete action. | [Typed calls](../js/test/types.test.ts), [runtime calls](../js/test/consumer.test.mjs) and [Python](../python/tests/test_animation.py). |
| Precision | Keep 12f distinct from ½ s plus 10⁻³⁰ s at 24 fps. | [Birds](check.py) checks saved units. [Motion](../../ncf/shared/motion/tests/evaluation.rs) samples both input paths independently. |
| Station | Crop, move, slip and replace one window. Preserve the other use, the first excluded instant and a retry after refusal. | [Link and shot](check.py) use distinct source units. [Half-frame picture check](../python/harness/pictures.py) exercises Python separately. |

## Native limits and obligations

A passing refusal test can document a missing playback capability.
Keep the expected behavior and observed limit together. The Nothing owner
decides reader and playback fixes. A writer must preserve valid NCF.

| Edit | NCF and SDK | Nothing open | Sample or transport | Evidence |
| --- | --- | --- | --- | --- |
| Add a ninth stop to the tested ramp | Legal, Python | Accept | The picture matches 128 calculated samples. Keep the isolated process and the visible ninth-stop case. | [Ramp](semantics.md#start-with-the-crash) |
| Switch to a diamond ramp | Legal, Python | Accept | Frame 2 matches the static diamond. Restore just that key and seek again. | [Tiles](../python/harness/graphics_limits.py) |
| Align a compound stroke inside or outside | Python can express it. Compound semantics remain open. | Accept | Nothing trial for all-closed contours uses the sampled fill rule. Mixed open and closed paths require center. | [Alignment](../../runtime/docs/tests.md) |
| Clip a backdrop directly | Legal, Python | Accept | Frost matches a masked reference directly and through a pass-through group. Isolation can still change the picture. | [Glass](../python/harness/graphics_limits.py) |
| Move an attachment onto a vertex before it exists | Python can write it. The sampled vertex must exist. | Accept | Correctly refuses 11. Frames 10 and 12 work. | [Route](../python/parity/test_pictures.py) |
| Put gain keys on an active audio path | Legal, Python | Accept ordinary tracks | Stereo 48 kHz PCM WAV on the sample grid. Apply each gain on its parent clock. Active rig-driven gain still fails. | [Admission](../python/parity/test_audio.py) · [Mix](../../runtime/engine/src/project/ncf_audio.rs) |
| Overwrite accepted footage before a failed reload | Host replacement, outside NCF | Reject replacement | Parked frame 12 survives. Uncached 371 fails. Distinct staged files preserved both. | [Recovery](../../runtime/wg/sdk-harness/delivery-review.md#which-replacement-wins) |

The six [Level 2 brush rules](../../ncf/spec/README.md#level-2) and the
provisional shader need semantic evidence. For shaders, the
[paired test](test_shaders.py) covers what both writers save and refuse. [Picture controls](../python/parity/test_pictures.py) pair PNG
alpha with a width profile, protected ends with progressive reveal, and
separately compare closure past one lap and seeded scatter. A different
alpha channel or a longer lap can change the result without moving a
single inventory row.

## Operations outside the NCF count

| Job | Python | TypeScript | Independent check |
| --- | --- | --- | --- |
| Project timing, trims, excerpts and markers | `Timeline` | Outside | [Timeline](../../timeline/spec/README.md), [native inspection](../python/parity/test_timeline.py) and [fractional flash](../python/parity/test_pictures.py) |
| Discover controls in a drawing | `nothing.edit.controls` on a path or frozen drawing | `controls` on bytes or a frozen drawing | [Declaration tests](../python/tests/test_performance.py) and [JS reader](../js/test/consumer.test.mjs) |
| Edit received source without losing unrelated bytes | `nothing.editor.Project` | Outside the writer | [Native patch and stale writes](../python/parity/test_authoring.py) |
| Measure text in a project, place and retry | `typography` | Outside | [Two bindings and rejected draws](../python/harness/measurement_pictures.py) |
| Locate definitions, inspect uses and verify delivery | `delivery` | Outside | [Moved recipient and cover](../python/harness/delivery_pictures.py) |
| Supply samples and recover an external take | `Source` and caller staging | Outside | [Producer handoff](../python/experiments/producer_handoff/test_handoff.py) |
| Schedule words and exposures, coordinate motion | `timing`, `exposure`, `recipes` | Outside | [Page retries](../python/tests/test_timing_recipes.py), [resumed drawings](../python/tests/test_exposure.py) and [shared tracks](../python/harness/pictures.py) |

## Structural baseline

On 18 December 2026, the structural audit used Node 24.14, TypeScript
7.0.2 and the [dev30 wheel](semantics.md#reproduction-record).
Both debug and release Nothing opened 21 Python and two TypeScript drawings
from that private build. Removing a sequence scale track left its static
field in place and [failed the audit](test_matrix.py) as intended.
[Run the matrix](README.md#check-the-capability-matrix) to check the
current writers and reader.

On Apple silicon, release Nothing sampled the TypeScript board's
`main.nothing` in order at 0, 6, 24, 46, 47 and 0 with `render --strict`.
There were five distinct PNGs, no diagnostics and identical first and last
bytes. This checks repeatability. It leaves the correctness of the
intermediate poses for a separate comparison.

The [native tests](../../runtime/engine/tests/ncf_cutover.rs) compared an
actual `play_from(0)` frame with a direct seek on the backdrop fixture
and inspected mixed PCM on nested placements. The
[precision case](../../ncf/shared/motion/tests/evaluation.rs) passed on
both saved and supplied inputs. The four portable comparisons ran here.
The [full comparison](../../runtime/wg/sdk-harness/behavioral-parity.md)
covers 18 cases, including revisions outside those four comparisons.

## Reviewing a claim

1. Pin the SDK builds, NCF revision and applicable profile, runtime and
   type checker, native build, machine and painter. Identify the operation,
   owner, reference, changed input and protected result.
2. Record **pass**, **fail**, **missing** or **skipped** separately for
   each applicable stage. Check public control and omission, the saved
   edit, refusal and retry, reader admission, evaluated values, strict
   pictures or PCM, and transport where promised. Record a reason for a
   skipped check. A stale result, missing mapping or failed check blocks
   the corresponding claim. Change scope only by explicit review.
3. Recheck changed defaults, grammar, prose and fixtures even if the
   structural diff is empty. A new NCF owner needs a family. A new
   TypeScript operation needs a typed example and scope review. Change
   the structural table if the operation adds syntax. The audit can
   detect changes exercised by its examples. It cannot discover unused
   methods or prove that every value is selectable. Keep SDK-only
   contracts with their owning tests.
4. Record [semantic evidence](semantics.md) and [repairs](semantics.md#regression-results)
   separately. Keep library promotion and public support separate from
   these technical checks.
