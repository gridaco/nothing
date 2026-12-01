## Attach a drawable to a shape

Write a `shape`, `group` or `sequence` inside a shape to attach it to that shape's geometry. The outer shape is its **host**. One locator on the attached drawable names the point of the host where its origin sits. Draw the attached drawable around its own origin: a dot is `<circle r="6"/>`, and an arrowhead points along +x.

```xml
<shape translate-x="40" translate-y="60">
  <path d="M 0 80 C 60 0 140 0 200 80"/>
  <stroke stroke-width="2"><paint><solid color="#8A93A6FF"/></paint></stroke>
  <shape along="0.5">
    <circle r="6"/>
    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
  </shape>
  <shape vertex="1" orient="auto">
    <polygon points="-4,-6 10,0 -4,6"/>
    <fill><paint><solid color="#FFC23DFF"/></paint></fill>
  </shape>
</shape>
```

The dot is halfway along the curve. The arrowhead is on the path's second vertex, its end, and faces the way the curve arrives.

Use one kind of locator on a drawable.

- `u` and `v` are shares of the width and height of the host's bounds. `u="0"` is the left edge, `u="1"` the right, `v="0"` the top and `v="1"` the bottom, so `u="1" v="0"` is the top-right corner and `u="0.5" v="0.5"` the middle. Each is optional. Leave one out and the drawable stays at 0 on that axis: the host's origin, which is not the edge of its bounds when a `rect` has an `x`. Every geometry has bounds, without its strokes.
- `along` is a share of the contour's length: 0 is its start and 1 its end. A closed contour wraps, so 1.25 is a quarter of the next lap, and a key from 0.75 to 2.75 is two laps. It uses the start and direction a stroke's `trim` uses: a `rect` starts at its top-left corner and a `circle` at its rightmost point, both clockwise.
- `vertex` counts the points the author wrote, from 0, so inserting a point renumbers the ones after it: the points of a `polyline` or `polygon`, the two ends of a `line`, the start of a `path` and the end of each of its commands. `vertex="1.5"` is halfway from vertex 1 to vertex 2. A `rect`, `circle` and `ellipse` have no vertices, and text has no contour, so use `u` and `v` there.

`orient="auto"` turns the drawable about its point to face the contour, so that its +x axis points the way the contour leaves the point. On a whole `vertex` it faces halfway through the corner, as an SVG marker does. It needs `along` or `vertex`. Angles are clockwise on screen, as `rotate` is.

The drawable's own transform comes after the locator. `translate-x` and `translate-y` are the offset from the point, and `rotate` adds to the facing. With `orient="auto"` the offset turns too: `translate-y="-12"` stays 12 to the left of the direction of travel. To keep something upright beside a turning drawable, attach it to the same host with the same locator and no `orient`. An attached text places itself around its origin with its own `x`, `y` and `text-anchor`. The host's transform carries everything attached to it.

The scene is the host of drawables that are inside no shape, and its bounds are the canvas. A title 48 from the right edge and 40 from the bottom is

```xml
<shape u="1" v="1" translate-x="-48" translate-y="-40">
  <text x="0" y="0" text-anchor="end" font-family="PT Serif" font-size="40">Title</text>
  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
</shape>
```

Text can be a host. Its bounds are the box of its lines: as wide as the widest line, from the top of the first line to the bottom of the last. Keep the text's `x` and `y` at 0 and move its shape, so that the shape's origin is on the baseline. Then `u="1"` with no `v` is the end of the line on its baseline, which is where a unit, a caret or the next word goes.

```xml
<shape translate-x="120" translate-y="230">
  <text x="0" y="0" font-family="PT Serif" font-size="110">128</text>
  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
  <shape u="1" translate-x="12">
    <text x="0" y="0" font-family="PT Serif" font-size="44">km</text>
    <fill><paint><solid color="#FFC23DFF"/></paint></fill>
  </shape>
</shape>
```

A `group` has no geometry. Drawables inside a group are attached to the shape the group is in, or to the scene, and the group's transform then moves them. Wrapping drawables in a plain group changes nothing.

Paint order is document order. A drawable written before the host's geometry element paints beneath the host. One written after it paints above. The host's `fill` and `stroke` are its own paint wherever they are written. The host's `opacity` and `mask` apply to the host and everything attached to it as one picture. A mask's source shape can take a locator too: its host is the shape that owns the mask.

A locator is an ordinary number, so it takes keys. Give a keyed locator a base value. Three things move independently.

- Key the host's geometry, such as a `width`, the `points` or the copy, and every point on it moves with everything attached.
- Key a locator and one drawable travels over the host.
- Key a transform and that drawable moves with what is attached to it.

```xml
<shape along="0" orient="auto">
  <polygon points="-4,-6 10,0 -4,6"/>
  <fill><paint><solid color="#FFC23DFF"/></paint></fill>
  <animate attributeName="along" fill="freeze">
    <key frame="0" value="0" ease="linear"/>
    <key frame="48" value="1"/>
  </animate>
</shape>
```

A reader reports two kinds of locator on one drawable, and `along` or `vertex` on a host that has no contour or no vertices. The drawable then stays at its parent's origin. `orient="auto"` without `along` or `vertex` is reported and turns nothing. A value past the end of an open contour is reported and uses the end.

An attached drawable names one point. It cannot take its size from its host, and it cannot name a sibling.
