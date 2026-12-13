# Draw order

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A drawable can paint at a place in the stack other than its place in the tree. `order` is a number on a shape, mesh, sequence or group. Within one *scope*, drawables paint from the lowest order to the highest. A brow can ride the face's warp and still paint over the bangs, and a side lock can pass behind the face when the head turns, by a target on its order.
[Painted meshes and warps](painted-meshes.md) · [Shape keys](shape-keys.md) · [Spatial composition](spatial.md) · [Cases](../conformance/draw-order/)

## Brows over the bangs

```xml
<group>
  <morph id="turn">…</morph>
  <group id="face">
    <shape order="0">…skin…</shape>
    <shape order="2">…brow…</shape>
  </group>
  <group id="hair">
    <shape order="1">…bangs…</shape>
    <shape order="-1">…far lock…
      <morph-target morph="turn" order="3"/>
    </shape>
  </group>
</group>
```

The groups only place their content, so all four shapes sort together. The brow paints over the bangs though it lies in the face group. The lock's order is −1 + 4w for the weight w of `turn`. It paints behind the skin at rest, passes it at w = 0.25, and paints over everything from w = 0.75.

| Change or sample | Expected result |
| --- | --- |
| w = 0 | Skin, lock behind it, bangs, then the brow on top. |
| w = 0.5 | The lock's order is 1, equal to the bangs'. It comes later in the document, so it paints over them, under the brow. |
| w = 1 | The lock paints over the brow. |
| Add `opacity="1"` to the hair group | The hair group composites, so it is one unit with order 0. Its shapes sort only among themselves. |
| Add `order="1"` to the face group | Refused. The face group composites nothing, so it has no order of its own. |

## Scopes and members

A *scope* is the scene, the content of an inline sequence, or a group that composites. A group *composites* when it has any of these:

- an authored `opacity`: an attribute, a track or a target, even `opacity="1"`;
- a `blend-mode` other than `pass-through`, as an attribute or a track;
- a `mask`, [`clip`](clips.md), `filter` or `backdrop-filter`
- membership in a [pose](poses.md) part.

A group that composites nothing is *open*. A warp is always open. The test reads the source, so it never changes from one sample to the next.

The *members* of a scope are its drawable children, and the drawable children of each open group or warp among them, recursively. A shape, a mesh, a sequence and a group that composites are each one member. A shape's attached drawables stay with the shape and keep their own order. [Attached drawables](attached-drawables.md#order-and-compositing)

## The order attribute

| Owner | Value |
| --- | --- |
| `shape`, `mesh`, `sequence`, a group that composites | Any finite number. Defaults to 0. Keyable. |

`order` is a scalar. Keys interpolate as usual, and a morph target may set it, a driven or combined morph's included. [What a driven or combined morph may set](correctives.md#what-a-driven-or-combined-morph-may-set)

A static `order` takes effect only in a document with
[rig syntax](README.md#rig-syntax-and-host-attributes). For example, give
an enclosing group `id="layers"` or animate `order`. A qualified attribute
such as `host:order` stays metadata. Preserve it on unrelated edits.

## Painting a scope

1. Sample each member's `order` at the scope's time, after its tracks and targets.
2. Sort the members by order, lowest first. Equal orders keep document order.
3. Paint each member in turn, as it would paint in its place in the tree. It takes the transforms and warps of the open groups above it. Those groups composite nothing else, so nothing else of theirs applies.

A scope in which no member authors `order` paints in document order. A document without `order` paints exactly as before.

Draw order never changes what a member's blend mode reads: the scope's picture so far. It changes no transform, no deformation and no clock.

## What is reported

A strict reader refuses a document with any of these conditions. Report each at the `<` of the element.

| Condition | Message |
| --- | --- |
| Order on an open group or a warp | `a <group> that composites nothing has no order; its drawables sort by their own` |
| Order inside a `plane` | `order is not part of the spatial trial` |
| Bad value | As for any scalar and its tracks. |

## Editing

| Gesture | Source patch |
| --- | --- |
| Paint a part over another | Its `order`, above the other's. No element moves. |
| Switch a part's place with a parameter | A `morph-target` on its `order`. The switch happens where its order passes the other's. |
| Keep a set of parts together | Make their group composite, and give the group an order. |

## Vocabulary

| Kind | Owner | Name | Meaning |
| --- | --- | --- | --- |
| attribute | `shape`, `group`, `sequence`, `mesh` | `order` | Draw order among the members of the scope. |

## Outside this chapter

1. **A unit that composites nothing.** A set of parts is kept together only by a group that composites. An explicit marker, such as Live2D's draw-order group, is the alternative.
2. **Order across a sequence.** An inline sequence is its own scope, as its clock is its own.
3. **Spatial trial.** Planes paint by depth.

## Design evidence

**Precedent.** Live2D Cubism gives every art mesh a draw order, 0 to 1000, higher in front, separate from the deformer tree. Draw order can take keyforms on parameters, like a shape. Equal values fall back to the parts list. A part marked as a draw-order group sorts its content locally and sorts as one layer by its own value. [About draw order](https://docs.live2d.com/en/cubism-editor-manual/draworder/) · [Draw order group](https://docs.live2d.com/en/cubism-editor-manual/drawing-order-group/)

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| A group that composites is a unit. | Every group open, its opacity applied to each drawable. | A group's opacity composites its content once in Level 1. A group that is faded, masked or blended stays one picture, as a Live2D draw-order group does. |
| Open or unit is read from the source. | Composite only while opacity is below 1. | A fade from 1 to 0.9 would otherwise move parts in the stack. |
| Any number, blended by targets; the sort reads the blended value. | Integers, or held values only. | A target switches the order where its value passes another's: a clean step at a weight the author can read. Live2D blends draw order between keyforms too. |
| Ties keep document order. | Ties refused, or by element type. | Without `order`, the document paints as before. |
| `order` on an open group is refused. | Inherited by its drawables. | An order that changes nothing would hide a mistake. |

**What ran.** The [case](../conformance/draw-order/01-sandwich.nothing) checks the sandwich by pixels at four weights and both refusals. [Scopes](../conformance/draw-order/02-scopes.nothing) tests isolation and ties. [Host fields](../conformance/draw-order/03-host-fields.expect) checks when sorting takes effect. The [example](../rfcs/rig-primitives/draw-order.nothing) paints a head from meshes in three warps. Its brows ride the face warp and paint over the bangs, and each side lock passes behind the face as its side turns away.
