## Pin one box to another

Every `shape`, `group` and `sequence` has a box. A shape's box is the bounds of its geometry. For text that is the block its lines occupy: as wide as the widest line, or as its `inline-size`, and from the ascent of the first line to the descent of the last. A group with a `width` and `height` has that box at its origin. A group without them has the area its children cover. With no pins, a box sits where its own coordinates put it. Geometry coordinates (`x`, `y`, `cx`, `cy`) default to 0.

A pin places one line of a box against a line of its parent or of a sibling. A box has the lines `left`, `center-x`, `right`, `top`, `center-y`, `bottom` and `baseline`. Write a pin as an attribute on the `shape`, `group` or `sequence` element itself, beside its `translate-x`, and name it after that element's own line. A geometry element such as `rect` or `text` never carries a pin: the shape owns its place, so the place survives a change of geometry. Give an element an `id` so that its siblings can name it.

```xml
<shape id="title" right="48" top="40">
  <text font-family="PT Serif" font-size="40">Title</text>
  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
</shape>
<shape left="title" top="title.bottom 8">
  <rect width="120" height="4"/>
  <fill><paint><solid color="#FFC23DFF"/></paint></fill>
</shape>
```

The title's right edge is 48 inside the parent's right edge and its top is 40 below the parent's top. The bar's left edge is on the title's left edge, and its top is 8 below the title's bottom. Three more pins: `left="title.right 24"` starts 24 after the title, `baseline="title"` shares its baseline, and `center-x="0"` centers in the parent.

The value is `[reference] [gap]`, separated by a space. Either part can be omitted.

- The reference is a sibling's `id`, or `parent`. Omitted, it is the parent. Add `.` and a line to choose a line of the reference, as in `title.right`. With no line named, the pin uses the line of its own name. A line can also be a share of the reference's extent, as in `parent.50%`.
- The gap is a number, 0 when omitted. It is the space on the named side of this element. `left="24"` puts the left edge 24 to the right of the reference line. `right="24"` puts the right edge 24 to the left of it. `top="24"` puts the top edge 24 below it, and `bottom="24"` puts the bottom edge 24 above it. So a positive gap always separates, on either side, and a negative gap overlaps. For `center-x`, `center-y` and `baseline`, a positive gap moves the element right or down.

One pin on an axis places the box and keeps its size. `left` with `right`, or `top` with `bottom`, makes a slot between the two lines. A `rect` whose `width` is omitted, an `ellipse` whose `rx` is omitted, a `text` with no `inline-size`, or a group with no `width`, takes the slot's size. Text wraps to it. An element that keeps its own size sits in the middle of the slot. Use either edge pins or a center pin on an axis, never both.

`parent` is the nearest enclosing box that has a size: the scene, or a group that states a size or fills a slot. It is resolved on each axis separately. A group without a size is never the parent, whether or not the group is pinned. A pin to `parent` inside it reaches the scene, or the next group out that has a size.

To place several elements as one, put them in a group without a size. Leave one of them unpinned on that axis, pin the others to it or to each other, and pin the group. The group's pin moves them together. An element pinned to `parent`, or to a sibling that is, is not carried by the group: it stays where the parent puts it, and it is left out of the pinned group's box. The box of a group that is not pinned is the area all its children cover.

```xml
<group center-x="0" top="80">
  <shape id="plate" left="word -16" right="word -16" top="word -8" bottom="word -8">
    <rect corner-radius="20"/>
    <fill><paint><solid color="#FF5A36FF"/></paint></fill>
  </shape>
  <shape id="word">
    <text font-family="PT Serif" font-size="24">NEW</text>
    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
  </shape>
</group>
```

The word is not pinned. The plate fits it with 16 and 8 of padding, and paints first because it comes first. The group is centered and 80 from the top as one piece. Two elements cannot each be pinned to the other on the same axis.

A baseline belongs to text. `baseline="title"` puts this text's first baseline on the title's. A group has the baselines of the text inside it. A box with no text uses its bottom edge. `baseline="380"` with no reference puts the baseline 380 below the parent's top.

Layout runs before transforms. `translate-x`, `translate-y`, `scale-x`, `scale-y`, `skew-x`, `rotate` and `opacity` belong to a shape, group or sequence. They change the picture and never the box, so an animated transform never pushes a neighbour. To make neighbours follow a change, key a layout value: a pin, a size, a font size, or the copy. A key on a pin is itself a pin: a new gap, another line, or another sibling. Between two keys the pinned line travels from one position to the other.

```xml
<shape id="mark" left="one" right="one" top="one.bottom 6">
  <rect height="4"/>
  <animate attributeName="left" fill="freeze">
    <key frame="0" value="one" ease="linear"/>
    <key frame="12" value="two"/>
  </animate>
  <animate attributeName="right" fill="freeze">
    <key frame="0" value="one" ease="linear"/>
    <key frame="12" value="two"/>
  </animate>
</shape>
```

The mark slides from under `one` to under `two` and takes each one's width on the way. `value="track.50%"` moves a pin halfway along `track`, and `value="24"` changes only the gap. `pivot-x="50%"` and `pivot-y="50%"` put the pivot at a share of the box.

A reference can name a sibling or the parent and nothing else. A pin that names no sibling, or that is part of a cycle, is ignored and reported. Paint order is document order and has no effect on layout, so a plate can come first in the file and still be pinned to a label that comes after it.
