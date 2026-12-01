# rframe

`rframe` is the resolved render contract: the visual facts a producer states
after it has finished resolving its own source, in the form the renderer
consumes. A producer says _what is on the canvas_; this crate is the vocabulary
it says it in.

Everything here is derived. A `Frame` is a viewport and a checked painter-order
stream of nodes and resolved effect scopes. Each node carries an identity, a
transform into frame space, one geometry in local space, that geometry's exact
bounds, a paint stack and an optional stroke. There is no document, no cascade,
no source syntax and no element — those belong to whoever produced the frame.

```text
producer (e.g. websem, from SVG)
    -> rframe::Frame          <- this crate: resolved facts, backend-free
    -> n0                     <- the one consumer: private drawlist and painter
```

## What it holds

| Module   | Ownership                                                                                                                                               |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `frame`  | `Frame`, `FrameNode`, `Geometry`, leaf paint stacks or checked repeating vector programs, their post-paint alpha factor, and product identity           |
| `path`   | `PathData` — checked absolute commands, fill rule, tight bounds solved once                                                                             |
| `stroke` | `Stroke` — centred width, cap, join, miter limit, optional checked dash pattern, and finite `f64` `outset`                                              |
| `scope`  | Resolved effect scopes: isolated opacity, combined group blend/opacity, geometric clipping, or image filtering                                          |
| `clip`   | `ClipPath` — bounded path unions intersected in layers, with resolved transforms, conservative bounds, and an explicit anti-aliased or hard edge policy |

Two details are load-bearing enough to state here. A node's `bounds` is the
**geometry's** box, never the ink's: a stroke paints outside it, so a consumer
that needs covered area inflates by `Stroke::outset()`. And a resolved value is
resolved — a stroke that would paint nothing is `None` rather than a stroke with
zero width, so no consumer re-derives "is this visible".

A `PaintStack` holds either its admitted `cg` leaves or one checked repeating
vector program; the two meanings cannot be mixed. It has one source-neutral
`PaintAlphaFactor`. Each leaf's own alpha materializes first; on a pattern, the
tile program's composite materializes first. The factor then modulates that
entry before coverage and source-over. On a multi-leaf stack it applies
independently to every entry without changing their order. It is deliberately
not opacity over the stack's composite and creates no layer — that
byte-distinct group meaning is a `Scope`. Identity is the default, and zero
resolves the complete stack to no paint. Because a `Stroke` owns the same
`PaintStack`, fill and stroke cross the contract with one meaning and no
source-specific duplicate field.

`ScopeEffect::Blend(ScopeBlend)` states one isolated group's final blend and
opacity. Its children paint in order against transparent black. The completed
group's premultiplied color and alpha receive the opacity once, then blend and
composite source-over into the enclosing backdrop in one final operation.
Fill/stroke overlap is already part of that completed group. A separate outer
opacity scope around a blend scope states a different nesting and backdrop;
it is not an equivalent spelling of combined blend and opacity.

`ScopeEffect::Opacity(ScopeOpacityGroup)` states ordinary isolated opacity.
`ScopeOpacityGroup::new(opacity)` takes the existing checked `ScopeOpacity`
factor. Its children paint in order against transparent black; the completed
source's premultiplied color and alpha receive the factor once before normal
source-over composition. `opacity()` returns that exact factor. A group cannot
be used as `ScopeBlend`'s optional opacity: `ScopeOpacity` stays numeric, so a
blend has only its own source declaration. Ordinary opacity retains its own
effect variant and does not become an explicit normal blend.

`IsolatedSourceDomain::new(rect, source_to_stream)` checks one strictly positive,
already-enclosed source-local rectangle and its map into the containing item
stream. Both `ScopeOpacityGroup::with_source_domain(domain)` and
`ScopeBlend::with_source_domain(domain)` attach this complete source declaration
to their existing boundary. Their `source_domain()` returns it; both ordinary
constructors leave it absent, making no completeness assertion. Attachment adds
no nested scope or extra final operation. `BlendSourceDomain` and
`BlendSourceDomainError` remain compatibility aliases for `IsolatedSourceDomain`
and `IsolatedSourceDomainError`; the numerical checks are unchanged.

The source materializes against transparent black over the declared domain
before that boundary's final opacity/blend. Contribution discovery and local
enclosure have already happened. A consumer must preserve that domain rather
than reconstruct it from surviving paint, conservatively enlarge it, or enclose
contributors after mapping. Its transparent margins can distinguish sources
with identical painted nodes. `rect()` and `source_to_stream()` preserve the
supplied facts exactly, including when different declarations have the same
final enclosing box. The map targets frame space in a frame and tile-local
coordinates in a repeating program. It never becomes an inherited transform
for the enclosed nodes. Nested declarations stay with their existing boundary
and completed source; the checked stream remains the only composition order.

This declaration supplies no paint, changes no geometry or gradient paint box,
and introduces no clip. A hard clip specifies coverage and cannot substitute
for a complete source domain. Output clipping remains separate. The declaration
carries no host view, device grid, layer allocation, or cache policy; current-view
mapping and device enclosure remain execution work. A consumer must refuse a
declaration it cannot honor rather than silently ignore it. Domain equality
does not remove the enclosing backdrop dependency.

Construction proves numerical usability, not producer completeness: the local
rectangle must have finite members, positive extents, and finite, strictly
ordered endpoints in `f32`. The map must have a finite determinant and a
supported finite affine inverse, and
the mapped corners and their enclosing box must remain finite and positive.
The existing affine inverse's small-determinant refusal applies. No integer
coordinate rule or enclosure algorithm is imposed on the source's unit system.
Empty domains are refused; a domain never makes an empty opacity or blend scope
meaningful.
Producer-only laws, including independent illustration construction, live in
[`tests/blend_source_domain.rs`](tests/blend_source_domain.rs) and
[`tests/opacity_source_domain.rs`](tests/opacity_source_domain.rs).

`ScopeBlend::new(mode, opacity)` takes `ScopeBlendMode::{Normal, Multiply,
Screen}` and `Option<ScopeOpacity>`. `mode()` and `opacity()` return those
facts unchanged. `None` means opacity 1; `Some` reuses the finite, strictly
between-zero-and-one `ScopeOpacity` check. Zero opacity resolves to no emitted
group. In particular, `Normal` with `None` **retains isolation**; a group whose
children should paint directly into the enclosing backdrop has no scope.
`ScopeOpacity::new` still rejects both 0 and 1. To construct an ordinary opacity
effect, wrap that factor in `ScopeOpacityGroup::new` before passing it to
`ScopeEffect::Opacity`; read the factor through the group's `opacity().get()`.

The scope-specific blend enum admits only these three functions. Reusing all
of `cg::BlendMode` would admit modes beyond this contract; reusing
`FilterBlend` would confuse a group joining its enclosing backdrop with two
explicit filter inputs. Leaf paints remain normal-only. Additive composition
(including plus-lighter), backdrop-preserving group opacity, arbitrary
compositing operators, and configurable backdrop initialization are not part
of this scope. Source producers must guard unsupported operations at ingress.
No layer allocation, backdrop copy, cache policy, or authored tree is implied.
An unchanged group can produce a different blended result when its enclosing
backdrop changes; equality of group facts does not remove that dependency.

The existing `FrameItems` validator checks blend scopes using the same balance,
non-empty-content, and combined scope/mask depth rules as other effects
(`MAX_SCOPE_DEPTH = 64`). Repeating programs retain checked immutable item
streams and their separate `MAX_PATTERN_DEPTH = 8` bound. Validation preserves
the supplied painter order and opaque owners. Independent diagram construction
and mixed-scope, mask, and repeating-program laws live in
[`tests/blend_contract.rs`](tests/blend_contract.rs).

`Stroke::outset()` widens only the arithmetic for that derived,
direction-free bound. The resolved width and miter limit remain exact `f32`
facts, while every stroke admitted from finite members has a finite `f64`
outset. The square-cap case is rounded outward by one representable step so the
helper never understates the mathematical bound.

## Anti-goals

- **Not an authored source.** It cannot express a document, a selector, a
  cascade, an element or an attribute. A producer resolves those away first.
- **Not a file format.** Provisional, internal and breakable by design; nothing
  serializes it and there is no round-trip promise. The repository's serialized
  format is `gfbs/grida.fbs`.
- **Not a renderer.** The crate is backend-free, and a test locks that: no Skia,
  no canvas, no paint call can enter it.
- **Not a source enclosure resolver.** An isolated source domain is a complete
  producer declaration. Numerical validation cannot establish completeness or
  recover non-painted contributions. Geometry bounds, damage bounds, clips,
  host views, device grids, and allocation hints cannot stand in for that fact.
- **Not a second engine's contract.** It has exactly one consumer. The
  source-neutrality claim is checked by a canary that feeds the kernel from a
  second, independent producer (`crates/n0/tests/glyphless_canary.rs`) — the
  contract is neutral because two producers prove it, not because it says so.

## Boundaries

The vocabulary is deliberately narrower than SVG or CSS. Its ordinary leaves
are solid, linear-gradient, and radial-gradient paints. A gradient is a
self-contained normal-blend color ramp with intrinsic gradient-local geometry
and affine placement in the painted geometry's box. A radial leaf may retain
an explicit ordered start/end circle pair, including exterior centers and
zero/equal/reversed radii, without renormalizing those six resolved scalars.
Absence preserves the original centered unit-circle form; the
[paint amendment](../../../docs/wg/feat-painting/paint-model.md#amd-radial-circles)
states that boundary. The alternative pattern value is likewise resolved: one
bounded immutable `FrameItems` program in tile-local coordinates, one positive
tile extent, one finite tile-to-consumer transform, and no lookup key or
resource handle. A paint that still _references_ an authored pattern, image
resource, or unresolved context-paint relationship remains inexpressible here.
Source-level
context paint is not a new render fact: a producer must select and fully rebase
its eventual no-paint, leaf, or pattern result before this boundary, without
carrying the context relation or its reference-box ownership into the frame.
Beyond paint: one stroke width and an optional immutable dash cycle. The cycle
is an even-length sequence of finite non-negative local-space intervals paired
with one finite local-space phase. Construction canonicalizes the phase modulo
the positive cycle; positive phase advances into the cycle, and the same phase
restarts at every contour. Source units, percentages, and authored odd-list
repetition resolve before this boundary; the node, rather than the dash cycle,
owns the transform. Path-length calibration remains inexpressible here rather
than being ignored or approximated. Geometry is rect, ellipse or path.
A geometric clip reuses that vocabulary after its source has resolved every
resource lookup and coordinate system: one layer unions contributors, and
layers intersect. Its edge policy is one resolved raster fact: ordinary
coverage is anti-aliased by default, while a producer may explicitly require a
hard boundary. It carries no URL, element, paint, alpha mask, backend path, or
source reason for that policy; text/raster fallback and image-backed masks
remain inexpressible. Groups as authored first-class nodes are likewise absent.
A producer that meets one of those boundaries must refuse or declare it rather
than lower it into something this contract cannot hold.

Why this shape is chosen, and where the renderer joins it, is recorded in
[docs/wg/consolidation/n0-join-point.md](../../../docs/wg/consolidation/n0-join-point.md).
