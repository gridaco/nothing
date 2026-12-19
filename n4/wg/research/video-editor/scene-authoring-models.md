# When a script changes a scene

Which object owns the edit, which values follow it and what can a script
read back at another time? Blender exposes several distinct answers in
one Python module. Other systems make individual choices especially clear.
The [animation and rendering survey](scripted-graphics-precedents.md)
covers the wider path from a drawing to a published shot.

## Blender through four operations

The spelling `import bpy` says little about the lifetime of a document.
Blender exposes the application through an [embedded interpreter](https://docs.blender.org/api/5.0/info_overview.html)
and can also be [built as an importable module](https://docs.blender.org/api/5.4/info_advanced_blender_as_bpy.html).
The latter still edits a single blend file at a time. A file may contain
several scenes.

| Operation | Blender mechanism | What must be known |
| --- | --- | --- |
| Create a drawing and place it twice | Create a mesh, create two objects referencing it, link the objects into a collection. [Linked duplicates](https://docs.blender.org/manual/en/5.0/scene_layout/object/editing/duplicate_linked.html) | Which data is shared. The objects have separate transforms. An Action can also be shared independently of the mesh. |
| Invoke an editor command | An operator under `bpy.ops` checks whether it can run in the supplied context. [Operator polling](https://docs.blender.org/api/current/info_quickstart.html) | Some commands depend on the active object, mode or viewport. Holding a valid mesh reference alone cannot establish that context. |
| Discover how a property behaves | [RNA](https://developer.blender.org/docs/features/core/rna/) describes types, properties, defaults, functions and runtime access. Much of the Python surface is generated. | The same descriptions serve animation, interface controls, overrides and Python. An individual property's current value cannot answer whether it is animatable or writable. |
| Inspect the result of motion and modifiers | Request the [dependency graph](https://docs.blender.org/api/5.2/bpy.types.Depsgraph.html), then use `evaluated_get` on the original object. | The result belongs to the evaluated scene and view layer. An [update can invalidate evaluated references](https://docs.blender.org/api/5.2/bpy.types.Context.html). Retain copied values or reacquire the evaluated object. |

```text
object A with keys and a modifier ──────→ shared mesh
object B ───────────────────────────────→ shared mesh
object B's Copy Location constraint ────→ object A

scene + view layer + time → dependency graph → evaluated objects
```

Both objects initially reference the same mesh. Modifiers can still
produce different geometry for each use.

### A background test in Blender 5.3.0

In a factory-startup background process, create a four-vertex mesh
and link objects A and B to it. Set their local x positions to 1 and 5.
All construction uses direct data access. The operation snippets below
assume these objects already exist.

```python
a.data.vertices[0].co.y = 2
assert b.data.vertices[0].co.y == 2
b.data = b.data.copy()
b.data.vertices[0].co.y = 3
assert a.data.vertices[0].co.y == 2
```

The transforms stayed independent. The first vertex edit reached both
objects. After copying just the mesh for B, a second edit affected B
alone. In the same process, `bpy.ops.object.mode_set.poll()` returned
false with no active object and true after making A active. RNA reported
the location property as writable and animatable.

Give A an Array modifier with count 2 and no vertex merging. Key its
x at 1 on frame 1 and 6 on frame 11. Give B a Copy Location constraint
targeting A on x only. Clear the active object and seek in the order below.

```python
for frame in (11, 1, 11):
    scene.frame_set(frame)
    graph = bpy.context.evaluated_depsgraph_get()
    ea, eb = a.evaluated_get(graph), b.evaluated_get(graph)
    assert ea.original == a and eb.original == b
    print(a.location.x, b.location.x, eb.matrix_world.translation.x,
          len(a.data.vertices), len(ea.data.vertices))
```

| Frame | A original location x | B local x | B evaluated world x | A mesh vertices | A evaluated vertices |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 11 | 6 | 5 | 6 | 4 | 8 |
| 1 | 1 | 5 | 1 | 4 | 8 |
| 11 | 6 | 5 | 6 | 4 | 8 |

Two distinctions matter. First, A's original object retained the source
mesh while the modifier produced additional vertices. Second, the keyed
location read from that same original object changed when the scene
clock moved. An original ID identifies the data owner. It does not
guarantee a time-independent read of every field. B's local input and
evaluated world position also answer different questions.

This is one unsaved scene and three endpoint samples. The experiment
did not exercise file reload, simulated motion or concurrent graphs.

## Where other systems draw the line

### Building a network and evaluating it

[Houdini's object model](https://www.sidefx.com/docs/houdini/hom/hou/Node.html)
allows a program to create nodes and connect inputs. A [Python geometry
node](https://www.sidefx.com/docs/houdini/hom/pythonsop.html) runs inside
that network. Houdini copies the first input geometry into the node's
output before the script runs. The script can mutate this copy. SideFX
warns against setting node parameters during that evaluation because
doing so breaks dependencies. The same language serves both tasks, with
different destinations for writes.

[Core Animation](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/CoreAnimationBasics/CoreAnimationBasics.html)
offers another split. The model tree holds target values. A presentation
layer exposes values in flight. Reading a moving object's position for a
hit test and editing its destination address different objects.

### Holding a relationship and measuring a point

[Blender Geometry Nodes fields](https://docs.blender.org/manual/en/5.0/modeling/geometry_nodes/fields.html)
describe computations that take their meaning from the consuming geometry
and domain. Capturing a field evaluates it and retains the result as an
attribute. Reading position before and after a deformation can therefore
produce different coordinates for the same point.

[Rhombus Pict](https://docs.racket-lang.org/rhombus-pict/rebuild.html)
makes the issue visible in very little code. A finder can locate a
subpicture. Extracting the coordinates as numbers loses the derivation.
If a label's width changes, a connector built only from those numbers
has no record of the link. A retained finder or explicit rebuild inputs
can keep that relationship. Pict also distinguishes [findable children
and replaceable dependencies](https://docs.racket-lang.org/rhombus-pict/identity.html).
Something can influence reconstruction without being a visible child
of the current picture.

### Preserving an edit across reuse and regeneration

| Edit | Mechanism | Counterexample |
| --- | --- | --- |
| Reorder labels | [D3 data joins](https://d3js.org/d3-selection/joining) can match data and elements by a key instead of the default index. | Insert a label at the front. Matching by position assigns the old first element to the new label. Duplicate keys also have defined enter and exit behavior. |
| Adjust one use of a composition | [After Effects Essential Properties](https://helpx.adobe.com/after-effects/desktop/motion-graphics/essential-properties/essential-properties.html) exposes selected properties to the containing composition. Pull restores linkage. Push writes the change to the source. | A local color change and a new shared default can look identical in one preview. They affect different siblings. |
| Keep a shared asset and local edits in different files | [OpenUSD's references tutorial](https://openusd.org/release/tut_referencing_layers.html) places a sphere twice and overrides different properties in the referencing layer. The [stage edit target](https://openusd.org/release/api/class_usd_stage.html) determines where authoring goes. | The value visible in the composed scene need not have been authored in the referenced asset. |

### Writing a sequence and asking for a frame

In [Reanimate's scene implementation](https://github.com/reanimate/reanimate/blob/master/src/Reanimate/Scene/Core.hs),
`fork` leaves the author's local cursor in place while recording the
duration reached by the parallel branch. `waitOn` advances to the
longest participating end. Its [animation combinators](https://github.com/reanimate/reanimate/blob/master/src/Reanimate/Animation.hs)
also distinguish holding, looping and dropping the shorter of two
parallel animations. At 1.5 seconds into a three-second pan, a one-second
gesture could be held at its last pose, halfway through another cycle,
or absent. The choice is visible.

[Elliott and Hudak's Fran](https://conal.net/papers/icfp97/) distinguishes
values that vary over time from occurrences that carry information. A
recorded button press at time t and the resulting held expression are
different kinds of data. A later seek may need the expression at the
requested instant without performing the original action again.
