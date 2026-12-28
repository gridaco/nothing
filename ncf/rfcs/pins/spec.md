# Pins

**Deferred proposal for NCF Level 1, written against the [review draft](../../spec/README.md).** [Attached drawables](../attached-drawables/README.md) was chosen instead. A drawable can state where one of its lines sits relative to its parent or a sibling. The statement is called a pin. This chapter defines boxes, pins, the order in which they resolve, and how the result meets the transform. Its rules have run in the [reference resolver](engine/ncf_layout.py) against the [cases](cases/), and it says so where one has not. A document with no pins evaluates exactly as it does today.

## The model

1. Every `shape`, `group` and `sequence` has a **box**: an axis-aligned rectangle in its own coordinates, derived from its content.
2. A **pin** places one line of that box against one line of its parent or of a sibling, with a gap.
3. On one axis, one pin places the box. Two edge pins make a **slot**: a drawable whose size is omitted takes the slot's size, and any other sits in the middle of it.
4. `parent` is the nearest enclosing box that has a size. A group without a size is never the parent. A pin on such a group moves the children it carries.
5. **Layout runs before the transform.** It adds one translation, ℓ, in front of the existing transform, and never reads `translate`, `pivot`, `scale`, `skew`, `rotate` or `opacity`.
6. Layout is sampled like any other value. Keying a pin, a size or the copy moves everything pinned downstream. Keying a transform moves one picture. A key on a pin is itself a pin.
7. Every document has exactly one result. A pin that cannot be evaluated is ignored and reported, and the rest resolves by the same rules.

```xml
<scene width="1280" height="720" frame-rate="24">
  <shape id="title" right="96" top="80" pivot-x="50%" pivot-y="50%">
    <text text-anchor="end" font-family="PT Serif" font-size="64">Right aligned&#xA;on the right</text>
    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
    <animate attributeName="scale-x" fill="freeze">
      <key frame="0" value="0.8" ease="linear"/>
      <key frame="12" value="1"/>
    </animate>
  </shape>
  <shape id="rule" left="title" right="title" top="title.bottom 16">
    <rect height="4"/>
    <fill><paint><solid color="#FFC23DFF"/></paint></fill>
  </shape>
</scene>
```

The title's right edge is 96 inside the canvas and its lines end there. The rule is as wide as the title and 16 below it. Change the copy and both follow. The title scales in about the middle of its box, and the rule does not move while it does.

## Boxes

A box is a pair of intervals, one per axis, in the drawable's local coordinates.

| Drawable | Box |
| --- | --- |
| `shape` with `rect` | `x` to `x + width`, and `y` to `y + height`. |
| `shape` with `circle` or `ellipse` | The center plus and minus the radius on each axis. |
| `shape` with `line`, `polyline`, `polygon` or `path` | The tight bounds of the contour, including curve extrema. |
| `shape` with `text` | Across: the widest line's advance, or the `inline-size` when the text has one, positioned at `x` by `text-anchor`. Down: from the first baseline minus the ascent to the last baseline plus the descent, using the text element's own face and size. |
| `group`, inline `sequence` | On an axis where it has a size: 0 to that size. Otherwise the union of its children's placed boxes. [Which children](#what-parent-means) depends on whether the group is pinned. |
| `sequence` with a source | The source's canvas at the origin. A referenced scene with no canvas behaves as a group with no size. |
| `scene` | 0 to its `width` and `height`, or to the caller's viewport. |

A `boolean` has the bounds of its resulting region, and footage has its native display size. The resolver evaluates neither, so those two boxes are stated here and have not run. Strokes, shadows, filters, masks, opacity and transforms do not change a box. Geometry coordinates `x`, `y`, `cx` and `cy` default to 0. A `group` or `sequence` may state `width` and `height`, each independently, as nonnegative keyable scalars.

A drawable with nothing to measure has no box. An empty group and a placement of sound are the two cases. It takes no part in a union, and a pin that names it reads a zero box at its origin.

A box also offers **lines**. Across: `left`, `center-x`, `right`. Down: `top`, `center-y`, `bottom`, `baseline` and `last-baseline`. A percentage names a share of the box's extent on the pin's axis, so `0%`, `50%` and `100%` are the start, center and end. A baseline belongs to text. A group offers the highest first baseline and the lowest last baseline of the text it holds, which does not depend on the order of its children. A box that holds no text has both baselines on its bottom edge. The parent offers no baseline.

## Pins

A pin is an attribute on a `shape`, `group` or `sequence`, named after that drawable's own line. The shape owns its place, so a geometry element never carries a pin and the place survives a change of geometry. A drawable that siblings refer to carries an `id`, unique among its siblings. An id starts with an ASCII letter or underscore and continues with letters, digits, hyphens and underscores. `parent` is reserved.

```
pin        = reference [ space gap ] | gap
reference  = ( id | "parent" ) [ "." line ]
line       = "left" | "center-x" | "right" | "top" | "center-y" | "bottom"
           | "baseline" | "last-baseline" | number "%"
gap        = number
```

| Pin | Meaning | With no line named |
| --- | --- | --- |
| `left="R g"` | The left edge is at the line of R plus g. | R's `left` |
| `right="R g"` | The right edge is at the line of R minus g. | R's `right` |
| `top="R g"` | The top edge is at the line of R plus g. | R's `top` |
| `bottom="R g"` | The bottom edge is at the line of R minus g. | R's `bottom` |
| `center-x="R g"`, `center-y="R g"` | The center is at the line of R plus g. | R's center |
| `baseline="R g"` | The first baseline is at the line of R plus g. | R's `baseline`. For the parent, which has none, its `top`. |

The gap is the space on the named side, so a positive gap separates on either side and a negative gap overlaps. `right="48"` is 48 inside the parent's right edge. `right="title.left 12"` ends 12 before the title. `left="title -16"` starts 16 outside the title's left edge. An omitted reference is the parent, and an omitted gap is 0. A pin reads a line of its own axis only. `baseline="150"` puts the baseline 150 below the parent's top, which is what a free text's `y="150"` already says.

A reference names a sibling or the parent and nothing else. Siblings are the drawable children of one `scene`, `group` or `sequence`. This is what keeps every pin inside one coordinate space, and it means a subtree can be moved or duplicated without breaking or capturing a pin inside it.

## Placing one axis

Resolve each axis of each drawable on its own.

1. **Choose the pins.** If the axis has `left` or `right` (`top` or `bottom`), those place it. Otherwise a center pin does. Otherwise, down, a `baseline` pin does. A pin that loses is ignored and reported. The choice is made from the attributes that are written, so it does not change when one of them fails to resolve.
2. **No pin.** The box stays where its coordinates put it. ℓ is 0.
3. **One pin.** The box keeps its size. ℓ moves the named line onto its target.
4. **Two edge pins.** They make a slot from L to R.
   - If the drawable's size on this axis is omitted and it can take one, its size is R − L, or 0 when the slot is negative, and it starts at L.
   - Otherwise it keeps its size and its center goes to the middle of the slot.

| Drawable | Takes a slot's size when |
| --- | --- |
| `rect` | `width` or `height` is omitted |
| `ellipse` | `rx` or `ry` is omitted. The radius is half the slot. |
| `text` | Across only, when `inline-size` is omitted. The slot becomes the wrap width and `text-anchor` aligns the lines inside it. |
| `group`, a `sequence` with no canvas | `width` or `height` is omitted |
| everything else | never |

A size is therefore stated once. A rectangle between two pins omits its width. A rectangle with a width and two pins is a different layout, centered between them, and is equally valid. An omitted `rect` or `ellipse` size with no slot is 0 and is reported.

## What `parent` means

Resolve this per axis. `parent` is the nearest enclosing box that has a size on that axis: the scene, or a group or placement that states that size or takes it from a slot. Such a group is a **frame**, and its box runs from 0 to its size.

A group without a size is never the parent. A pin to `parent` inside it reaches past it to the frame. A group used for shared opacity, a mask or a shared transform is therefore not a layout scope, and its children still pin to the canvas. The existing rule that a referenced scene without dimensions uses its enclosing viewport is this rule.

What such a group's own box is, and what a pin on it moves, follow from one definition. A drawable **leans on the frame** when it is pinned to `parent`, or pinned to a sibling that leans, or is a group with no size and no pin that holds something that leans.

| The group, on this axis | Its box | A pin on it |
| --- | --- | --- |
| Has a size, stated or taken from a slot | 0 to that size | Places the frame. Everything inside pins to it. |
| Has no size and no pin | The union of all its children | |
| Has no size and is pinned | The union of the children that do not lean | Moves those children as one. The children that lean stay with the frame. |

To place several drawables as one, leave one of them unpinned on that axis, pin the others to it or to each other, and pin the group. A group is pinned when it carries a pin attribute on that axis, whether or not the pin resolves, so a reference that stops resolving never changes which children a group carries. A pinned group whose children all lean has nothing to move, and that is reported.

No box is read by anything that helped to make it. A frame's size never comes from its children, and the children that lean on a frame are left out of any box that a pin places against it. That is why no group can depend on itself.

A mask's source shape pins to the box of the drawable it masks, and reads that drawable's lines, baselines included. It adds nothing to that box.

## Order of evaluation

1. Sample every property at the requested instant.
2. Resolve the horizontal axis for the whole tree, then the vertical axis. A text's height depends on its wrapped width. No width depends on a height.
3. Within one sibling list, place a drawable after the siblings it is pinned to. Sibling order in the file has no effect.
4. A frame knows its box before its children are placed. A group without a size places its children first. If it is pinned, it places the children it carries, is placed itself, and then places the children that lean, now that the frame's position is known in its coordinates. Each drawable is placed once per axis.
5. Compose the transform. For a local point `v`, layout offset `ℓ`, translation `d`, pivot `p`, rotation `R`, shear `K` and scale `S`, the point in the parent is

   `ℓ + d + p + R × K × S × (v − p)`.

   ℓ is the only new term. `pivot-x` and `pivot-y` also accept a percentage, a share of the drawable's own box, so that a pivot can be placed on a box whose size is not written anywhere.

A drawable pinned to a sibling reads the sibling's placed box: its local box moved by ℓ, before the sibling's transform. Whether a placement is active is not a layout input. Its contents are sampled at their mapped source time at every instant, inside its interval or outside it, so a neighbour pinned to it does not jump when it starts or ends.

This gives `translate-x` and `translate-y` one meaning: a displacement of the picture from where layout put it. A shape moved into position by a translation has its box at the place it was moved from. Write a static position with geometry coordinates or a pin when anything should attach to it.

## Animation

Layout is a function of the values sampled at one instant, so a seek and a play agree. An author chooses who feels a motion by choosing the property that carries it.

| Key this | And |
| --- | --- |
| A pin, a size, a geometry coordinate, a font size, a line height, the copy | The box changes, and everything pinned to it follows. |
| `translate`, `scale`, `rotate`, `skew`, `pivot`, `opacity` | One picture changes. No box moves. |

A key on a pin is a pin, in the same grammar. A number alone is a new gap on the base's reference and line. A key may also name another line, or another sibling. Each key is resolved as a pin at the sampled instant, and between two keys the eased fraction blends the two positions. A progress bar's end can travel along its track, and a highlight can travel from one tab to the next and take each one's width on the way.

What a pin can refer to is structure, and structure does not change over time. Every reference in every key must resolve, and all of them count when cycles are found, at every instant. For the same reason a track on a size (`width`, `height`, `rx`, `ry`, `inline-size`) needs an authored base: whether a size is stated decides what takes a slot and what is a frame. Layout has no memory, so there are no implicit transitions.

## Every document has one result

| The source says | The result |
| --- | --- |
| A reference that names no sibling, the drawable itself, or an id shared by two siblings | The pin is ignored. |
| Pins that form a cycle on one axis, counting every sibling a keyed pin names | Every pin on the cycle is ignored. |
| A line of the other axis, as in `left="a.top"`, or a baseline of the parent | The pin is ignored. |
| An edge pin and a center or baseline pin on one axis | The edge pins place the axis. |
| A value that is not `[reference] [gap]`, or a gap that is not finite | The pin is ignored. |
| A pin on a geometry element | It is ignored. |
| A key that is not a pin, or that names something that does not resolve | The pin's tracks are ignored and its base stands. |
| A track with fewer than two keys or with times that do not increase | The track is ignored at every instant. |
| A track on a pin or on a size with no authored base | The track is ignored. |
| A `rect` or `ellipse` size omitted with no slot | The size is 0. |
| A size that is not a finite number | It is read as omitted. |
| A slot that ends before it starts | The size is 0 at the slot's start. |
| A pinned group without a size whose children all lean on the frame | Its pins move nothing. |
| A placement states a size and its source has a canvas | The source's canvas is the box. |
| A scene that places itself | The placement has no content. |
| The id `parent`, or an id that is not an id | No pin can name that drawable. |

Each row is reported at its source location. The table is the result a best-effort reader draws, and it is the same in every implementation. Deleting or renaming a target is an ordinary edit, so a dangling reference and a cycle are states an editor passes through and has to draw. Whether a strict reader refuses them is the Level 1 policy for any invalid value. The resolver places each drawable once per axis. It never iterates and never fails.

## Flex and grid

Level 1 should have this one layout primitive. A row or column with a gap, padding, `justify-content` of start, center or end, and `align-items` of start, center, end or baseline is already a set of pins, with a stated or hugging size on each axis. The [lowering check](engine/flex.py) writes each such container as a frame, a cluster for the run of items and a plate for the padding, and compares the result with a direct flex computation.

Pins cannot divide free space among siblings or choose between lines. That rules out `flex-grow`, `flex-shrink`, wrapping, `space-between` and its relatives, and stretching to the tallest sibling inside a run. They also cannot align in two dimensions at once, as a table does, because a column's widest cell needs a group and a row's shared baseline needs a reference across groups. Those answer a question a flattened scene rarely asks, because the document already states its sizes and its viewport. A producer that starts from flex can resolve the distribution and write the pins that keep the relations it wants.

The seam for a later container algorithm is one sentence. On an axis that a container owns, it assigns its children's boxes and they carry no pins there. Everything else in this chapter holds: the transform still applies afterwards, siblings outside still pin to the container's box, and a child's pins on the other axis still work.

## Vocabulary

| Kind | Owner | Name | Meaning |
| --- | --- | --- | --- |
| attribute | `shape` `group` `sequence` | `id` | Names the drawable among its siblings. |
| attribute | `shape` `group` `sequence` | `left` `center-x` `right` `top` `center-y` `bottom` `baseline` | A pin: `[reference] [gap]`. |
| attribute | `group` `sequence` | `width` `height` | The box on that axis. Omitted, the box follows the children or a slot. |

Changes to existing chapters: `x` and `y` on `rect` and `text`, and `cx` and `cy` on `circle` and `ellipse`, default to 0. A `rect` may omit `width` or `height`, and an `ellipse` `rx` or `ry`, when a slot supplies it. `pivot-x` and `pivot-y` accept a percentage of the drawable's box. The proposed [authoring guide entry](guide.md) teaches all of this in about 1,000 words.

## Design evidence

**Precedents.** Rive, Unity, Godot, Android and Apple resolve layout on boxes that have not been transformed and apply rotation and scale afterwards about a pivot. Qt's one documented example agrees. Rive states the composition as `T(layout) · T(x, y) · pivot · R · S`, which is rule 5. Qt limits an anchor to the parent or a sibling, which is the reference rule. Android centers a fixed-size view between opposing constraints, and Qt, Figma, Unity and Godot resize one, which together are rule 3. Figma constraints skip groups and CSS skips ancestors that are not positioned, which is rule 4. CSS `anchor()` inside `right` uses the same sign as the gap here. [Precedent study](precedents.md)

**The duplication this avoids.** Figma stores `x`, `y`, `width` and `height` beside a constraint that says how to update them. Here the source stores causes only. A position is a coordinate or a pin. A size is stated or taken from a slot. Nothing resolved is written back.

**Alternatives considered.**

| Question | Chosen | Alternative, and why not |
| --- | --- | --- |
| Names | `left` `right` `top` `bottom` `center-x` `center-y` `baseline` | `u` and `v` beside `x` and `y`. They are short and they carry the right idea, that a coordinate from the far edge is an alternative authority and not an extra fact. They read as texture coordinates, and they have no word for a center, a baseline or a sibling. |
| Where a pin is written | On the drawable | On the geometry, beside `x` and `y`. One of the five test authors did this unprompted. It would read well, but a shape keeps "its place in the scene" when its geometry is replaced, and groups and placements have no geometry. |
| Value | `[reference] [gap]` in one attribute | A pair such as `left="24"` with `left-to="title.right"`, a child `<pin>` element, or a CSS-like `anchor()` expression. Each keeps a key's value a plain number. Each costs a second name or a level of nesting for every relation. A pin is a structured value instead, and Level 1 already defines how those key. |
| Gap sign | Space on the named side | A coordinate offset, so that an inset from the right is negative. Unity and Godot do this. Authors already expect `right: 48px`. |
| Reference scope | Parent and siblings | Any element. Lines of a rotated or scaled cousin have no single meaning, and a reference across a parent breaks when a subtree is copied. |
| Cycles | Ignore every pin on the cycle | Ignore the pin that closes it in file order (the first prototype did this), or require targets to come earlier in the file as CSS does. Both make layout depend on paint order. |
| Fixed size in a slot | Center | Keep the start edge, as CSS does. Centering gives "between these two" a spelling and makes the three-fact case a layout and not a conflict. |
| What a group without a size offers its children | Nothing. `parent` reaches the frame. | A zero box at the group's origin once the group is pinned, which is the CSS containing-block rule and was the first design. `top="0"` then meant the group's top, and every other pin against the group collapsed. One pin added to a fading HUD sent its safe line to the origin, and a component placed by one pin wrapped its text at zero width. An independent review found both. |
| Keys on a pin | A key is a pin, and positions blend | A key that carries a gap, or a line of the same reference, which was the first design. It could not move a highlight from one tab to the next. |
| A group's baseline | The highest first baseline of the text inside | Its bottom edge, or its first child's baseline. The first hides the text, so a chip cannot sit on a sentence's baseline. The second depends on the order of the children. |
| Does layout read a transform | Never | Read `translate` only, or read the painted bounds. Then a word sliding in pushes its neighbours, and a rotation changes sizes on every frame. |
| Layout over time | Sampled values only | A tween from the previous box, as Rive has. It depends on playback history. |

**Learnability.** Ten fresh authors, on a small and a mid-sized model, were given the Level 1 guide and the guide entry and nothing else. Seven of eight scenes written from a brief resolve as briefed with no diagnostics. The eighth has every pin on the geometry element. Readers gave the resolver's numbers for 30 of 36 questions about a scene, and the six misses came from one sentence the guide lacked, about which children count toward a pinned group's box. Each shortfall was fixed in the guide and confirmed by authors who had not seen the earlier wording. [Results](README.md#learnability) · [Their scenes](authors/)

**What ran.** [33 cases](cases/) with expectations that hold under an arithmetic text measurer and a real face. One of them is the Level 1 draft's own moving card restated with pins, checked against the numbers the draft publishes for it and then on a wider canvas. [Randomized documents](engine/fuzz.py), most of them wrong on purpose, each sampled at Base and at two frames, for eight properties: nothing raises and every box is finite, resolution is deterministic, no transform moves a box, sibling order moves no box, every pin that was kept holds exactly, a subtree resolves the same under an equal frame or a plain group, a pinned group shifts what it carries by one offset and leaves in place what is pinned to the parent alone, and a dangling pin on a plain group moves no drawable inside it. [Random flex containers](engine/flex.py) against their lowering.

**Review.** An independent reviewer was given the spec, the guide and the resolver, and asked to break them. It reproduced ten findings by running code. Six were faults in the resolver, such as a spline-eased key that read the wrong line on its own frame, and inputs that raised. Four changed this chapter: the meaning of `parent` inside a group without a size, what a key on a pin may name, what a group's baseline is, and how much of the table above was missing. Its reproduction scenes now resolve as the chapter says. One finding is recorded and not fixed, as open question 9.

## Open questions

1. **Reading a sibling's painted box.** A pin could opt in to a sibling's box after its transform. It stays acyclic, because a transform never reads layout. No case has needed it: grouping, or keying a layout value, covers "follow". It is the one place rule 5 could later bend.
2. **A keyed place inside a slot.** A drawable centered in a slot cannot travel from one end of it to the other. Android calls this bias. It would be one keyable number from 0 to 1 per axis.
3. **Fit.** A slot can already give a placement a box on both axes. How its picture fits that box, to contain it or to cover it, is a rule about paint, as `preserveAspectRatio` is for an image paint, so it needs no width that reads a height. A box whose height follows its width can be ordered. A box whose width follows its height cannot, under the order above.
4. **More lines on text.** Cap height and x-height for optical alignment. The end of the last line for an inline continuation, which Nothing uses today. The extent of the lines of a wrapped text: its box is its slot or its `inline-size`, so a plate cannot fit the widest line of a wrapped caption.
5. **Which ascent and descent.** The text chapter names baselines and line height and no font-wide metrics. The prototype uses `hhea`.
6. **Minimum and maximum sizes.** A slot can shrink a paragraph to nothing. No clamp is proposed.
7. **Direction.** `left` and `right` are physical. `text-anchor` is relative to `direction`. Right-to-left text and boolean operands were not exercised.
8. **Id scope.** Unique among siblings is the minimum this chapter needs. A wider use of `id` may want document scope. Duplicating a drawable beside itself duplicates its id, and pins that name it stop resolving until one is renamed.
9. **Ordering lines instead of boxes.** A plate written as `left="40" right="label -20"` around a label written as `left="plate 20"` is a cycle between two boxes, and both pins are ignored. Line by line it is not a cycle: the plate's left edge, then the label, then the plate's right edge. Ordering lines would accept it. It needs a rule for what a drawable's other edge depends on when one of its two pins is ignored, and it would let one ignored pin create a new cycle. Today the plate is pinned around the label, and the label is placed on its own.
10. **Connectors.** A line from a label to a moving point has one end on each of two drawables. A `line` or `path` never takes a slot, and a slot spans one axis.
