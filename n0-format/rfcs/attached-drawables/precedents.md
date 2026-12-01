# Precedents for attached drawables

**One authoring question for all of them:** a line has four points and the artist keys two of them. What has to be written so that a dot stays on each point and an arrowhead stays on the end, facing the line?

The SVG marker pages were read on 2026-12-01. The other entries are from memory of each tool's documented behaviour and are marked so. Check them before citing them in the chapter.

| System | A point of a geometry is named by | What sits there | Follows an animated host | Faces the contour |
| --- | --- | --- | --- | --- |
| SVG marker | Role: first vertex, every middle vertex, last vertex | One shared definition per role | Yes | `orient="auto"` |
| CSS motion path | Distance along a path | The element itself | The path is a property of the mover | `offset-rotate: auto` |
| After Effects, nulls from paths | Vertex index, or progress along the path | A null that other layers are parented to | Yes, through generated expressions | Trace Path offers it |
| Blender | Vertex, or a factor or length along a curve | An instance or a child object | Yes | Tangent output, or Follow Curve |
| CAD sketch constraints | A constraint between two entities | Any sketch point | Solved together | Tangent is another constraint |
| Illustrator pattern brush | Role along the path: start, side, corner, end | A tile, bent to the path | Not animated | Always |

## SVG marker (read)

A `<marker>` is defined once and referenced from `marker-start`, `marker-mid` and `marker-end`. The start applies to the first vertex, the end to the last, and the middle to every vertex between. `refX` and `refY` name the point of the marker that lands on the vertex. `orient` is `auto`, `auto-start-reverse` or an angle. `markerUnits` defaults to `strokeWidth`, so a marker scales with the stroke. A marker can take the shape's paint through `context-fill` and `context-stroke`.
[marker](https://developer.mozilla.org/en-US/docs/Web/SVG/Reference/Element/marker) · [marker-mid](https://developer.mozilla.org/en-US/docs/Web/SVG/Reference/Attribute/marker-mid)

- **Taken:** the owner is the shape. The marker's own coordinates decide which part of it lands on the point, so no second "self point" is needed for known geometry. `orient="auto"`.
- **Left:** the shared definition and its `url()` reference. Level 1 is flattened, so each place owns its drawable inline. That also removes SVG's limits: one middle vertex cannot be addressed alone, and a marker cannot be keyed per place.
- **Left:** scaling by stroke width. A stroke width here belongs to one of several strokes.

## CSS motion path and SMIL (memory)

`offset-path` gives an element a path, `offset-distance` a position along it, `offset-rotate` whether it faces the path, and `offset-anchor` the point of the element that rides it. SMIL's `animateMotion` does the same with `rotate="auto"`. SVG `textPath` has `startOffset`.

- **Taken:** distance along a contour as one animated number.
- **Left:** the path as a property of the mover. Here the path is a shape in the scene, so several drawables share it and it can be drawn, keyed and edited once.

## After Effects: Create Nulls From Paths (memory)

The panel offers three scripts. *Nulls Follow Points* makes a null on each path vertex. *Points Follow Nulls* makes the vertices follow nulls. *Trace Path* makes one null travel the path with a Progress control. Layers are then parented to the nulls. Parenting carries position, rotation and scale. It does not carry opacity.

- **Taken:** both addresses, by vertex and by progress. Artists use them for different jobs.
- **Noted:** the indirection. Each attachment costs a null and an expression. Nesting says the same thing with neither.
- **Open:** a null gives position without the host's rotation when the artist wants that. The sketch has no such option.

## Blender: geometry nodes, vertex parents, Follow Path (memory)

*Instance on Points* places an instance on every point of a geometry. *Curve to Points* makes points by count or by length and outputs a tangent and a rotation. *Sample Curve* reads a position and tangent at a factor or a length. Outside nodes, an object can be parented to a vertex, and a Follow Path constraint places it at an offset factor along a curve.

- **Taken:** factor along a curve and a point by index are separate inputs. The tangent is an output the placement can use or ignore.
- **Left:** one definition instanced on many points. The document stays explicit. A generator writes the copies.

## CAD: geometric constraints (memory)

A sketch states relations between entities: coincident, point on curve, midpoint, tangent, concentric, equal. A solver satisfies them together. A sketch can be under-constrained, fully constrained or over-constrained, and a solver can jump between solutions when a driving dimension changes. Onshape's mate connectors offer attachment frames at inferred points of a part, such as a face center or a vertex, with no declaration.

- **Taken:** points a geometry already has can be attached to without declaring them first.
- **Left:** relations in both directions. A solver is where "over-constrained" and solution jumps come from, and an animated scene would cross those states between keys. Here the dependency runs one way, from host to attached drawable, so it is evaluated and never solved.

## Illustrator: pattern brush (memory)

A pattern brush has up to five tiles: side, outer corner, inner corner, start and end. The side tile repeats along the path. Fit options stretch the tiles, add space between them, or adjust the path. Tiles bend with the curve.

- **Noted:** roles along a path generalise SVG's start, middle and end with a repeated run.
- **Left:** repetition and bending. An attached drawable is placed rigidly, once. A repeat count is a possible later addition and bending is a different operation.
