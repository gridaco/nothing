# Multidimensional parameter interpolation

**Open for discussion · 14 December 2026.** [RFC #198](https://github.com/gridaco/nothing/issues/198)
follows [character and rig motion #195](https://github.com/gridaco/nothing/issues/195).
The first question concerns two axes. The XML below is a candidate for an
[authoring trial](trial.md). Both readers continue to use the existing rules.

**[Study results and visual replay](study.md).** The receiving agent found
all seven drawing owners in two ordinary scenes. With a shared input remap,
moving the new column changed one number. The study recommends a grid
editor that writes Level 1 and defers new syntax.

## The second edit

An artist draws a head looking left, forward and right at three elevations.
The face, ears, fringe and back hair share the same nine directions. The
artist inserts a view a quarter of the way from center to right and changes
only the far ear in the upper drawing. They hand the scene to another artist.

Can the second artist identify all the layers sharing that column, move the
column to a third of the turn, and keep the ear correction and an unrelated
blink? What survives if the only thing exchanged is the `.nothing` source
and its ordinary media?

Repeat the edit on a map folding along two creases. The paper, printed route
and shadow share the folds. A successful design should explain both edits.
Depth estimates, a 3D skull, landmark placement, drawing missing artwork and
automatic generation of poses belong in authoring tools. A pose here means
a sampled property value. The [pose element](../../spec/poses.md) selects
parts and has different semantics.

## Existing evidence

The earlier portrait trial in `ncf/rfcs/rig-primitives/portrait/` deferred
grid syntax. Its 63-point warp used six drives and nine products. A change
to the neutral drawing or to one diagonal took one point-pair edit in either
case. The [rig studies](../rig-primitives/studies.md) also cover sparse
corrections. Keep those cheap when only one combination needs attention.

There are two useful precedents. [Cubism's XY tutorial](https://docs.live2d.com/en/cubism-editor-tutorials/xy/)
shows an artist generating the four diagonals and refining them together
with the axis drawings. [Harmony's Grid Wizard](https://docs.toonboom.com/help/harmony-27/premium/reference/dialog-box/grid-wizard-dialog-box.html)
assigns poses to a point controller across selected layers and saves their
values in a separate file. These workflows motivate the handoff test.
The interpolation rule below is a proposal for NCF.

## Three ways to keep the drawings

1. **Ordinary NCF.** Give each stop on an axis a [drive](../../spec/correctives.md)
   whose value is one at that stop and zero at every other stop. Multiply
   each horizontal weight by each vertical weight with `combine`. Share
   the resulting morphs across owners. Each [target](../../spec/shape-keys.md)
   contains the absolute drawing at weight one.
2. **Authoring SDK.** Generate that same source. Recognize the arrangement
   on reopen, show the table, and patch only the intended values. Try
   mapping the stops to consecutive indices in one drive per axis before
   forming weights. This already lets a breakpoint move in one place.
   Record what the tool needs to retain beyond the document.
3. **Direct table.** Declare the axes once and put each drawing on its
   property owner. Identify rows and columns by stable names so inserting
   a stop leaves the addresses of existing drawings intact. Test if the
   explicit relationship improves editing or diagnostics enough to justify
   new format vocabulary.

For an m × n table the first recipe needs m + n drives and m × n products
once per shared grid, plus m × n drawings per participating property.
The third proposal still stores the same drawings **and** an explicit
basis. Inserting a column requires n new drawings per participating
property in all three approaches. Count that cost separately from wiring.

## A candidate to test

This sample shows just the positive quadrant of the nine views. A dot
marks the point being edited. Positive pitch looks up. The separate
`blink` offset moves the dot four pixels down at full weight.

```xml
<scene width="96" height="64" frame-rate="24">
  <group>
    <morph id="turn" min="0" max="1"/>
    <morph id="pitch" min="0" max="1"/>
    <morph id="blink" min="0" max="1"/>
    <morph-grid id="view" x-morph="turn" x-at="0 1" x-keys="center right"
               y-morph="pitch" y-at="0 1" y-keys="level up"/>
    <group translate-x="40" translate-y="40">
      <grid-target grid="view" column="center" row="level" translate-x="40" translate-y="40"/>
      <grid-target grid="view" column="right"  row="level" translate-x="56" translate-y="40"/>
      <grid-target grid="view" column="center" row="up"    translate-x="40" translate-y="24"/>
      <grid-target grid="view" column="right"  row="up"    translate-x="56" translate-y="24"/>
      <morph-target morph="blink" translate-y="44"/>
      <shape>
        <circle r="3"/>
        <fill><paint><solid color="#241A36FF"/></paint></fill>
      </shape>
    </group>
  </group>
</scene>
```

Change only the last `grid-target` from (56, 24) to (64, 16).

| Turn | Pitch | Blink | Before | After |
| ---: | ---: | ---: | --- | --- |
| 1 | 1 | 0 | (56, 24) | (64, 16) |
| 1 | 0 | 0 | (56, 40) | (56, 40) |
| 0.5 | 0.5 | 0 | (48, 32) | (50, 30) |
| 0.5 | 0.5 | 1 | (48, 36) | (50, 34) |

### Run the same edit today

The [equivalent Level 1 scene](dot.nothing) uses four drives and four
products. From `ncf/`, run the last row with the [standalone preview](../../tools/ncf-preview/README.md).

```sh
target/release/ncf-preview rfcs/parameter-grids/dot.nothing --frame 0 \
  --set turn=0.5 --set pitch=0.5 --set blink=1 --png -o target/dot.png
```

In a copy, change only the `right-up` target to `translate-x="64" translate-y="16"`
and repeat. The standalone preview and N4 headless CPU reproduced the four
rows before and after the edit using the existing recipe. Both strict
readers rejected the candidate XML at `morph-grid`.

## Proposed evaluation

- A grid on a group reads two distinct resolved morph weights using the
  [usual scope walk](../../spec/shape-keys.md#reaching-a-morph). A bounded
  [parameter](../../spec/parameters.md) is one possible input. Each axis
  has at least two strictly increasing finite stops, each paired with a
  unique name on that axis. Grid IDs share the document ID space. A grid
  contributes no paint or independently keyable output.
- A target reaches its grid by the same group and timeline rules. Each
  participating property has one absolute value per address, one grid and
  an explicit basis. Use the restrictions for [combined targets](../../spec/correctives.md#what-a-driven-or-combined-morph-may-set).
  Match the basis topology. Preserve ordinary morph offsets on the same
  property. A direct track on that property conflicts with the grid.
- Clamp each input to its outer stops. Within the enclosing cell, normalize
  each coordinate by its own interval length. At fractions u and v, blend
  the four drawings with weights (1−u)(1−v), u(1−v), (1−u)v and uv.
  At a stop use the exact drawing on that axis. This selects values in
  parameter space before any [spatial warp](../../spec/painted-meshes.md).
- Follow the [corrective evaluation order](../../spec/correctives.md#evaluating).
  Compute weights at stage 4, then apply the grid result minus the basis as
  one offset at stage 5. Sum ordinary offsets and apply the property's
  [range rule](../../spec/shape-keys.md#range) once. This preserves the
  blink when the artist edits the neutral drawing. Base uses the same
  rules with Base inputs.
- Reject missing, duplicate or unknown addresses, mismatched counts,
  illegal targets, scope crossings and cycles. Report the source owner
  and the affected address where available. Keep candidate names local
  to the new elements. Test [older documents with host fields](../../spec/README.md#rig-syntax-and-host-attributes)
  and export ordinary NCF for readers that lack the new elements.

For basis B and drawings D, the products w sum to one. Consequently
`B + Σ wᵢ(Dᵢ − B) = Σ wᵢDᵢ`. The ordinary recipe reproduces the proposed
interpolation in real arithmetic. Check numeric precision separately.
The drawing grid provides no guarantee that a particular set of drawings
will look like a convincing rotation.

## Decision

Keep the recipe if editors can recover the intended relationship reliably
at reasonable cost. Provide an SDK helper if the burden is construction.
Consider syntax if a recurring edit loses information or becomes fragile
when the source changes hands. Require a reproducible example, a measured
comparison and a compatibility review before any change to the contract.
Higher dimensions, sparse tables, scattered samples and curved interpolation
remain separate questions.
