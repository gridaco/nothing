# RFC 0016 — Programmable paint and effects

**Proposed for review.** This defines a direction for N4 and the evidence
needed for a future NCF proposal. It authorizes no syntax or changes to
existing pictures. [Rendering research](../research/video-editor/rendering-pipeline.md#shader-contract)
· [Precedents](../research/video-editor/scripted-graphics-precedents.md)
· [First comparison #208](https://github.com/gridaco/nothing/issues/208)
· [Renderer proposal #154](https://github.com/gridaco/nothing/issues/154)

## The promise

An artist writes a grain pattern once. They use it in a shape's fill,
in a stroke on another shape and as a finish on an assembled title.
When the title moves, its grain travels with it. Adjusting the finish
on the title leaves the fill alone. A direct seek and an export of
the same revision agree.

**Unify the meaning of a sample first.** Each operation has an owner,
a clock, a coordinate system, declared inputs, an output extent and a
color rule. The renderer owns coverage, scheduling, isolation, resource
binding and compositing. Authors supply functions at defined positions
in that order. A common function can serve multiple positions through
adapters with different inputs.

The [NCF goal](../../../ncf/README.md) and [open work](../../../ncf/TODO.md)
distinguish shader paint from custom effects. N4 already shares its
[frame renderer](../../engine/README.md) between inspection and export.
Private WGSL trials demonstrate useful operations. They do not define a
portable effect in a saved scene. The [current vocabulary](../../../ncf/spec/README.md#source-and-names)
requires diagnostics for unknown elements and leaves host attributes
inert. A host attribute that quietly changes pixels would violate that rule.

## Where the program runs

| Role | Reads | Returns | Who owns coverage? |
| --- | --- | --- | --- |
| Paint | Local coordinate, typed controls and permitted paint inputs | Color for one position in an ordered paint stack | The renderer combines paints and applies the fill or stroke coverage once. |
| Source filter | The isolated local picture of a shape, group or active sequence, or the preceding filter's output | A replacement source image | Existing source alpha already carries painted edges. The owner mask and opacity remain downstream. |
| Backdrop operation | Earlier painting in the enclosing scope at the owner's position | A modified background for that owner | The established backdrop and owner coverage rules govern replacement. |
| Spatial material | Surface coordinates and explicitly provided geometric and lighting data | A surface response for a declared rendering method | Spatial visibility and shading determine the sample. This requires a separate capability. |

For grain strength g between zero and one, multiplying a premultiplied
sample by g scales both RGB and alpha. In a fill, grain can leave a
separate outline solid. As a source filter on the whole shape it affects
both. A final-frame pass cannot recover that distinction. Branching on
the primitive's name inside an effect would also prevent reuse.

Follow [paint order](../../../ncf/spec/graphics.md#evaluating-a-shape),
[source and backdrop filters](../../../ncf/spec/filters.md) and
[compositing](../../../ncf/spec/spatial.md#compositing-and-coverage).
Geometry masks still read geometry. A visual mask reads the painted result.
An identity-valued source filter may skip arithmetic but must preserve the
isolation established by the declaration.

## What the host and author exchange

| Boundary | Proposed rule |
| --- | --- |
| Definition | Stable reference, interface revision, role, required capabilities and implementation digest. A bundled finish and a project finish use the same descriptors. Resolve all dependencies before accepting an exact result. |
| Controls | Named, typed inputs with units, defaults, domains and animation rules. The owner stores values and tracks. The inspector and Python use the same description. A definition cannot edit the film. |
| Sample | Explicit owner time and optional deterministic seed. Resolve time exactly in the host. Document rounding when converting to shader numbers. An NCF placement filter sees parent time. A filter inside its source sees mapped source time. |
| Coordinates | Declare origin, axes, units, pixel centers, local-to-target map, crop origin and sampling scale. The first profile uses owner-local units, x right and y down, evaluated at mapped pixel centers. Allocation and tile origins are invisible. |
| Surface | State dimensions, extent, precision, channel encoding, primaries, alpha convention, edge behavior and permitted value range. Name each additional image, matte or backdrop input. |
| Footprint | Distinguish the output area from the input areas needed to compute it. A blur may read beyond a tile. A shadow may extend the output. Temporal reads need explicit source times and boundary behavior. |
| Result | Return a defined color or surface, or a diagnostic with owner, definition, phase, failing input or shader location and sample where applicable. Preserve diagnostics on cache hits. |

### Color compatibility

Adopt high-precision internal surfaces with explicit conversions. Existing
NCF uses **encoded sRGB** for layer blend functions and **premultiplied
linear sRGB** for Gaussian filtering. One pipeline can honor both.
Decode straight RGB before premultiplying in linear light. Converting back
requires reversing that order. Define transparent black at zero alpha.
Never apply a transfer curve to alpha.

For example, half-opaque white over opaque black gives an encoded channel
of 0.5 under the existing source-over rule. Linear-light blending followed
by encoding gives approximately 0.735. A global switch would change
existing films. Treat any new blend behavior as a separate compatibility
decision with old and new reference pictures.

### Initial execution profile

Use a small, stateless **point source filter** in a trusted local trial.
The host supplies a single premultiplied linear-sRGB sample, the local
position and a finite, animatable amount in [0, 1]. Output has the same
extent and association. The kernel may only attenuate the input in this
first test. No neighbor reads, history, storage writes or arbitrary
bindings. The host supplies the entry point and resource layout. WGSL is
the first implementation language to test. Keep device handles, buffer
layouts and painter internals private.

Validate the declared interface, shader and actual pipeline separately.
Use an explicit trust decision for project code, bounded resources and
cancellable work. Successful compilation alone establishes neither a
runtime cost bound nor permission to execute untrusted code. Keep general
untrusted execution out of this trial.

Missing code, unsupported roles, mismatched types and failed compilation
must identify the cause. Preserve source text. Keep the prior accepted
picture visible on failed reload, clearly identified with its old revision.
Never report a bypassed effect as a successful exact render. A host
without the capability needs a diagnostic or an explicitly supplied and
identified rendition. Any new saved spelling needs a reader compatibility
decision and cases in both readers, including the standalone preview.

### Reuse and invalidation

Cache compiled programs by implementation and dependencies, interface,
specializations, backend and device compatibility. Cache pictures by
effective program, sampled controls and inputs, relevant time and seed,
coordinate mapping, bounds, scale, color and fidelity. A moving local
pattern can reuse its source when local sampling is unchanged. A backdrop
also depends on earlier painting. Changing shader bytes at an unchanged
path invalidates the program and dependent pictures. A downstream finish
edit can reuse the [accepted source take](0015-scripted-sources.md).

## Evidence that separates the decisions

1. **Source filter.** Use the [dry-ink study](../../fixtures/projects/creator/dry-ink.wgsl)
   as a comparison. Apply a project-defined and bundled version to a
   painted shape, a footage sequence and an isolated mixed group. Move,
   crop, scale and slip the inputs. Check the two clocks, grain registration,
   translucent edges and mask application. With amount zero, a Multiply
   child still sees the isolated group as its destination.
2. **Shader paint.** Use the same grain calculation in a fill and a
   separate stroke, then on a second geometry. Keep a solid outline above
   a grainy fill. Check transforms, fractional edge coverage and overlapping
   paints. Only this proof addresses paint across primitives.
3. **Failure and replay.** Seek A → B → A, reopen cold, change the shader
   at its path, break it and restore it. Compare full-quality preview
   with pre-encode export at the same revision, size, device, profile
   and sample. Require identical results on a pinned deterministic path.
   Across backends, set tolerances in advance and inspect differences
   separately for edges, interiors, text and alpha.
4. **Geometry migration.** Measure a bounded draw list carrying geometry,
   transforms, glyph positions, paint and scopes through the current
   painter first. Compare a tile-binned coverage implementation on zoomed
   curves, thin strokes, small text, brush crossings, masks, large
   coordinates and many overlapping layers. Record memory, transfers
   and cold and warm frame cost against the same scenes. Retiring a painter
   requires compatibility and performance evidence beyond a working filter.

The [wgpu proposal](https://github.com/gridaco/nothing/issues/154) also
asks who rasterizes vectors and glyphs. Keeping glyph layout behind a
distinct interface and qualifying coverage incrementally lets that work
proceed alongside programmable effects. If exposing a correct isolated
source forces a full-scene readback per owner, bring the painter boundary
forward. A faster final-frame effect cannot substitute for correct ordering.
