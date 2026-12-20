# NCF motion evaluator

`ncf-motion` is an internal Rust library for the [standalone preview](../../tools/ncf-preview/README.md)
and [Nothing's reader](../../../runtime/format/src/ncf/rig.rs). Both implement the
Level 1 character and rig chapters by default. They share validation and
sampling math. Each reader paints the result separately.

## Detecting rig syntax

Call [`uses_rig(&doc)`](src/lib.rs) once per document. A rig element
(including `morph-target`), a `group` with an `id` or an `animate` with
`attributeName="order"` activates rig syntax. These names must be
unqualified. If the reader allows custom host subtrees, apply
`rig_syntax(node)` only to scene elements. Inline sequences share the
document's result. Each file placed by `sequence href` gets its own check.

When the check is false, preserve the names identified by
`rig_attribute(name)` as opaque host attributes. For example, a static
`order` alone leaves paint order unchanged. Existing names such as `id`,
`points` and `opacity` still require their usual owners. Namespaced host
attributes stay opaque in either case.
[Rig syntax and host attributes](../../spec/README.md#rig-syntax-and-host-attributes)
· [Compatibility case](../../conformance/draw-order/03-host-fields.nothing)

## Performances

An [action](../../spec/performances.md#actions) schedules local tracks
on the scene clock. The evaluator combines overlapping plays before
solving the rig. A `follow` or `aim` reads the target group's final pivot.
Actions and these constraints activate rig syntax. A `performance` child
supplies [saved inputs](../../spec/performances.md#saved-performances)
without changing the parent's rig profile.

For [host](../../conformance/parameters/01-host.expect) and
[saved](../../conformance/performances/02-pair.expect) parameter tracks,
keep key times and the sample time rational through ordering and interval
selection. Convert only the fraction within that interval to floating point.
Two distinct instants can round to the same floating-point second.

Keep names identified by `owner_scoped_attribute(name)` opaque outside
their declared owners, even in rigs. A track's `action` attribute stays
opaque until the scene declares an action.

Readers that bypass `Sample::prepare` on ordinary artwork must call
`Sample::check_performance` during validation. For each referenced source
call `Sample::placement_inputs` with the immediate placement's
`Sample::saved_inputs` and the original host values. Pass the merged list
to `Sample::prepare` for this source only. Include the saved input and
the host list in the prepared sample's cache identity. A nested reference
receives the original host list and its own saved input.

## Sampling a document

1. Parse the scene with `roxmltree` and check the reader's schema. The reader
   owns element and attribute placement, track eligibility and resource checks.
   A `morph-target` carries properties of its parent. Leave those checks to
   the evaluator. The [painted module](src/painted.rs) provides separate mesh,
   warp, clip and draw-order checks for the reader to invoke.
2. Use `validate(&doc)` to check a rig without sampling it. To sample, call
   `Sample::new(&doc, time, &sets)` directly. It checks the declarations,
   resolves IK at Base and binds skins to the authored rest pose before
   applying host values. `None` selects Base, which always reads the
   authored weights. Host assignments apply at timed samples, including
   time zero. For a timed sample,
   `seconds("1/3s")` and `frame_time("8", &rate("24")?)` select the same
   exact instant. Host assignments take the form `blink=1` or
   `blink=0@0f,1@2f,0@4f`.
3. Read a property with `scalar`, `color` or `string`. Use `transform` for a
   local affine map, and multiply a group's opacity by `pose_opacity`.
   `points` and `path_data` already include morphs and skinning. The reader
   applies placement, attachments and any enclosing warp, then paints the
   geometry. Format sampling errors with `diagnostic(node, &error, instant)`
   to preserve the declaring element's source location.
4. Use `sample.at(time)` to seek or sample inline content on its own clock.
   This shares the skin bindings, checked tracks and cached spring and pose
   steps. Keep a sample on one thread and use nodes from the same source.
   Rebuild it when the source, frame rate or host assignments change. Each
   referenced document has its own bindings and caches.

The preview uses `Sample::prepare` to check its schema in document order and
report recoverable skin errors in best-effort mode. For a referenced scene
it sets `root_document` to `false`, so host assignments for other documents
are ignored. The reader resolves files, loads images and fonts, maps sequence
clocks and produces the output pixels.

## Reuse during sampling

Preparation indexes each property's targets and animations in source order,
along with morph names, spring outputs and chain membership. Contours that
share a bone reuse its local and world transforms and morph weights for one
exact instant. Base and time zero are distinct. A seek replaces those results.
Both bones and any dependent chains reuse an IK chain's solved turns at
that instant, including during Base validation and skin binding. During
spring replay a separate cache holds just the current step's IK solutions,
so replay leaves the sampled frame's turns intact.

Spring chains can read the same inputs while replaying from different reset
points. The [replay cache](src/sample/memo.rs) keeps successful input weights
and local transforms by node and absolute simulation step. It allocates only
the pages touched and uses one presence bit per step. Each of the two tables
holds up to 8 MiB of values per prepared rig and clears when it needs
another page at capacity. Evicted values are computed again.
The pre-spring pose used by IK bypasses both
tables. The limits cover these reusable inputs only. The simulation still
retains the states of the spring and pose steps it has evaluated.

A first visit advances every required step. During a [bone replay](src/sample/spring.rs),
fixed ancestor maps and the bone's fixed kinematic pose can be read once
per run. Animated scales, targeted transforms and chain rotations still
affect each step. A [spring that writes weights](src/sample/physics.rs)
binds the coefficients of each input once. Its first link reads the
changing weights. Each further link takes its pivot from the previous
link's tip at that same step, even when the caller seeks directly to the
last link.

## Checks

Run from `ncf/`. The evaluator tests run independently. For the full
workspace, complete the [preview setup](../../tools/ncf-preview/README.md#first-build)
from the repository root first. The preview embeds fonts at compile time.

```sh
cargo test --locked -p ncf-motion
cargo test --locked --workspace
```

The [API tests](tests/evaluation.rs) check a host-controlled skin, a backward
seek and a diagnostic before painting. The [performance tests](tests/performance.rs)
check overlapping fades, action clocks and a helper following a spring.
The [preview checks](../../tools/ncf-preview/README.md#checks)
also exercise [conformance scenes](../../conformance/README.md) through the CLI.
