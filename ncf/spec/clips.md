# Clips

**Level 1.** Ratified on 2026-12-14 with [character and rig motion](README.md#character-and-rig-motion).

A `clip` shows a drawable only where other meshes have paint. Each mesh it names counts where it is at that sample, after its own morphs, skin and warps, wherever it sits in the tree. An iris that looks about stays inside its eye white while the two ride different warps, and the iris carries no copy of the eye.
[Painted meshes and warps](painted-meshes.md) · [Graphics](graphics.md) · [Draw order](draw-order.md) · [Cases](../conformance/clips/)

## An iris inside its eye

```xml
<warp x="60" y="40" width="280" height="340" columns="4" rows="4" points="…">
  <mesh id="eye-whites" href="eye-whites.png" points="…" triangles="…"/>
  <mesh href="irises.png" points="…" triangles="…">
    <morph-target morph="look" points="…"/>
    <clip by="eye-whites"/>
  </mesh>
</warp>
```

| Change or sample | Expected result |
| --- | --- |
| `look` at 0 | The irises sit inside the whites. The clip cuts nothing. |
| `look` at 1 | The irises move 12 px. Each is cut at its white's rim. |
| The whites move on another warp | The cut follows the whites where they are. |
| `opacity="0"` on the whites | The whites are hidden. The clip still cuts by their paint. |
| `invert="true"` | The irises show only outside the whites. |
| `by` names a group | Refused. A clip names meshes. |

## The clip element

A `shape`, `group` or `mesh` has at most one `<clip>`. It has no children and takes no track.

| Attribute | Value |
| --- | --- |
| `by` | Required. One or more mesh IDs separated by whitespace. Static. |
| `invert` | `true` shows the drawable where the meshes have no paint. Defaults to `false`. Static. |

A mesh takes an `id` in the one ID space of groups, cameras and morphs. Each mesh a clip names is a mesh of the clip's document on the same timeline: the same nearest enclosing inline sequence, or none. It is outside any `<mask>`, and is not the clip's own mesh.

## Coverage

At a sample, a source mesh covers what its texture's alpha covers, at the mesh's sampled points after its morph targets, skin, placement, groups, warps, the enclosing transforms and the camera. Two or more sources join as paint over paint: a + b − ab. With `invert`, the coverage is 1 minus that.

The coverage ignores the source's `opacity`, its pose, its `blend-mode`, its `order` and its own clip. A source need not be painted, and a source at opacity 0 still clips.

The drawable is painted as without the clip, then multiplied by the coverage at each point, before the drawable's opacity and blend. A drawable with a `<mask>` and a clip is multiplied by both. A group with a clip [composites](draw-order.md#scopes-and-members).

For example, a [pass-through shape](../conformance/clips/03-pass-through.nothing)
with a red Multiply fill over `#3388AA` still sees that blue backdrop.
At full clip coverage it paints `#330000`. At half coverage the result is
`#334455`. [Compositing and coverage](spatial.md#compositing-and-coverage)

## What is reported

A strict reader refuses a document with any of these conditions. Report each at the `<` of the clip, except the count, which is reported at the drawable.

| Condition | Message |
| --- | --- |
| Two clips | `expected at most one clip` |
| No `by` | `missing required attribute by` |
| Empty `by` | `a clip names at least one mesh` |
| Unknown or not a mesh | `no mesh has id "eye"` · `"eye" names a <group>, not a <mesh>` |
| Named twice | `mesh "eye" is named twice` |
| Its own mesh | `mesh "eye" cannot clip itself` |
| In a mask | `a clip cannot be inside a <mask>` · `mesh "eye" is declared at 4:7 inside a <mask>` |
| Across a sequence | `mesh "eye" is declared at 4:7, across a sequence boundary` |
| Bad invert | `invalid invert="yes"` |

## Editing

| Gesture | Source patch |
| --- | --- |
| Keep a part inside another | `<clip by="…"/>` on the part, and an `id` on the other. |
| Clip by several parts | More IDs in `by`. |
| Cut a hole where a part is | `invert="true"`. |
| Hide the clip's source | `opacity="0"` on it. The clip still cuts. |

## Vocabulary

| Kind | Owner | Name | Meaning |
| --- | --- | --- | --- |
| element | `shape` `group` `mesh` | `clip` | Shows the drawable only where the named meshes have paint. |
| attribute | `clip` | `by` | The mesh IDs. |
| attribute | `clip` | `invert` | Shows the drawable where they have no paint. |
| attribute | `mesh` | `id` | Names the mesh. |

## Outside this chapter

1. **Shapes as sources.** A clip names meshes, as Live2D's clipping names art meshes. A shape's coverage would need its own map into the clipped space.
2. **Soft edges and thresholds.** The coverage is the texture's alpha as sampled. A threshold or feather is not defined.
3. **Sources on other timelines.** A source inside another sequence has no sample at the clip's instant.

## Design evidence

**Precedent.** In Live2D Cubism an art mesh lists the IDs of the art meshes that clip it, separated by commas. A mask keeps its own keyforms and deformers. Translucent areas of the mask pass their opacity to the clipped mesh, but the mask mesh's own opacity does not count, so a mask at 0 % still clips. An inverted mask shows the clipped mesh outside the mask. [Clipping mask](https://docs.live2d.com/en/cubism-editor-manual/clipping-mask/) · [Invert mask](https://docs.live2d.com/en/cubism-editor-manual/invert-mask/)

**Decisions.**

| Decision | Alternative | Why this one |
| --- | --- | --- |
| Name the sources by ID. | Copy the source into a `<mask>`. | A copy needs its own morphs, warps and keys kept in step with the source. A name reads them. |
| The source's opacity, pose and order do not count. | Coverage after opacity. | Live2D rigs hide masks at 0 %, and an eye that blinks shut still has its white's shape. |
| Sources join as paint over paint. | Sum, or maximum. | Two overlapping masks give the coverage of the two painted together. |
| Meshes only. | Any drawable. | It matches Live2D and keeps one coverage rule: the texture's alpha. |
| Clip on a shape, group or mesh. | Mesh only, as Live2D. | An eye's iris and highlight can be clipped as one group. |

**What ran.** The [case](../conformance/clips/01-across-warps.nothing) clips a shape in one branch by a hidden mesh that a warp carries in another, and checks it by pixels at three positions, inverted, and with three refusals. [Union](../conformance/clips/02-union.nothing) checks how multiple sources contribute to one clip. The [example](../rfcs/rig-primitives/clips.nothing) keeps the irises inside the eye whites as they look about on the turning head, and the bang shadow on the face.
