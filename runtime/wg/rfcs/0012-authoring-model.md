# RFC 0012 — The authoring model under the editor

**Status** — The six decisions and the answers to the [questions](#questions-to-settle) were accepted November 29, 2026, with the recommended defaults. One name is still open: what `<animate attributeName>` becomes. The first milestone is built: a layer is moved, turned and scaled in the picture through the transform of decision 1. [What it built and where it stops short](../todos/editor.md#e1--move-turn-and-scale-a-layer-in-the-picture--built) On November 30, 2026 the plan changed: the format is expected to change more than once, so each later milestone is built as a first slice on today's format, behind [layers that outlast a format](#layers-that-outlast-a-format), and the changes to the format these decisions call for wait for that change.

Nothing has never shipped a film format. The editor has so far rewritten lines of an index. The next step writes inside artwork: a position, a rotation, a colour, a key. Every such edit passes through the layer model, so the model has to be right first. This proposal records what a review of the model found, and proposes six decisions. The transform gets the most room, because it is the one value that is authored in one form and drawn in another.

## What the review found

Six findings block property editing and are marked **first**.

| | Finding | Where |
| --- | --- | --- |
| **first** | There is no value or property type. Nine separate mechanisms hold keys, with three easing vocabularies. What can be keyed is an accident: a rectangle's `x` can, `position` cannot, and no colour can. | [Layer model](../../engine/src/graphics.rs), [channels](../../engine/src/render/channels.rs), [poses](../../engine/src/render/affine.rs), path keys (`c2b8bce08:runtime/engine/src/render/curve.rs`) |
| **first** | One property has several homes and names. Rotation is `transform.rotation_degrees` when constant and `channels.rotation` when keyed. A keyed position is another property, `translate-x`. Opacity has no constant form. | XML reader (`39af076a:format/src/xml.rs`) |
| **first** | The render model is a flat film that predates the format. The reader flattens the composition tree into shots, overlays and sounds. A composition is not a picture: it cannot sit on V2, be scaled or faded, or take an effect. | [Index reader](../../engine/src/project/composition.rs) |
| **first** | A use carries only an interval, a track, a target and an in-point. Clip level, opacity, position, speed and fades have no home. | [Row grammar](../../engine/src/project/rows.rs) |
| **first** | Nothing has identity. A row's address is `track:name@start` and changes on every move. A layer is a path of child indexes. | [Addresses](../../engine/src/inspect.rs) |
| **first** | Three syntaxes and two layer vocabularies. XML is transcoded to JSON under other names and then read. Positions in the text are dropped, so nothing can be written back in place. | XML reader (`39af076a:format/src/xml.rs`) |
| | One struct holds every layer kind, and effects have four mechanisms. | [Layer model](../../engine/src/graphics.rs) |
| | The same types are the file vocabulary, the render input and the cache key. | [Project model](../../engine/src/project.rs) |
| | Time has several units and clocks. Rows and keys count frames, a sound detail counts samples at the engine's fixed 48 kHz, and a `<video>` reads another clock than its siblings. | [Sound clip](../../engine/src/export.rs) |
| | The artwork XML borrows SVG names with other meanings. | XML vocabulary (`39af076a:format/spec/sequence-xml.md`) |
| | No file carries a version. | [Current timeline version policy](../../../timeline/spec/README.md#timeline-format-version) |
| | Every edit rereads and reparses the whole film. This is not measured on a long film. | [Editor session](../../engine/src/editor/mod.rs) |
| | Colour is 8-bit sRGB bytes at every level, and text colour has no alpha. | [Layer model](../../engine/src/graphics.rs) |

## Decision 1 — The transform

### The problem

A layer is drawn through an affine matrix. Nobody authors a matrix. A person turns a layer by 30 degrees, an agent writes `rotation="30"`, and a key eases a rotation over two full turns. Those are statements about rotation, and a matrix cannot hold them:

- A rotation of 0 and one of 720 are the same matrix. So are a rotation of 180 and a scale of −1 on both axes.
- A matrix at a scale of zero has lost its rotation.
- Easing between two matrices is not easing between two rotations.

Handles in the picture work the other way. A drag is a change to the drawn matrix, and it has to be written back as authored values. The format therefore needs both directions to be exact, and it needs a rule for which authored values a drag changes.

### What other tools do

| Tool | What is stored | Note |
| --- | --- | --- |
| Lottie | Anchor, position, scale, rotation, skew and skew axis. The matrix is built in a fixed order: anchor, scale, skew, rotation, position. | Position may be split into separately keyed x and y. [Transform](https://lottie.github.io/lottie-spec/latest/specs/helpers/#transform) |
| After Effects, Premiere | Anchor point, position, scale and rotation. Position is where the anchor point lands. | From memory. Adobe's help pages refuse automated reading. |
| CSS | `translate`, `rotate` and `scale` as their own properties, then a `transform` list, about a `transform-origin`. The origin defaults to the middle of an HTML box and to `0 0` in SVG. | The origin does not change what position means. [Rendering model](https://drafts.csswg.org/css-transforms-1/#transform-rendering) · [Individual transforms](https://drafts.csswg.org/css-transforms-2/#individual-transforms) |
| GSAP | `x`, `y`, `rotation`, `scale`, `scaleX`, `scaleY`, `skewX`, `skewY` and `transformOrigin`, as separate values. They are applied in one fixed order whatever order they are written in. | The origin defaults to the middle of the element and takes pixels, percentages or keywords. For SVG, `smoothOrigin` records offsets so a changed origin does not make the element jump. A rotation may name its direction: `_short`, `_cw` or `_ccw`. [CSSPlugin](https://gsap.com/docs/v3/GSAP/CorePlugins/CSS/#transforms) |
| CSS, interpolation | A matrix is decomposed into translation, scale, angle and a remainder before it is eased. | [Decomposing a 2D matrix](https://drafts.csswg.org/css-transforms-1/#decomposing-a-2d-matrix) |
| Figma | The matrix. `x`, `y` and `rotation` are read from it, and `rotation` returns −180 to 180. The matrix has unit axes: size is a separate value. Skew can be set through the matrix and is not shown in the panel. | No pivot is stored. Figma has no keys. [relativeTransform](https://developers.figma.com/docs/plugins/api/properties/nodes-relativetransform/) · [rotation](https://developers.figma.com/docs/plugins/api/properties/nodes-rotation/) |
| OpenUSD | An ordered list of operations. A common profile limits it to translate, pivot, rotate, scale and the inverse pivot, in that order. | [Common API](https://openusd.org/release/api/class_usd_geom_xform_common_a_p_i.html) |
| glTF | Either a matrix or translation, rotation and scale. A node that animation targets carries the separate values and no matrix. | From memory of the specification. [Transformations](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#transformations) |

Three things recur. Tools that animate store separate values in a fixed order, and derive the matrix. Tools that store the matrix have no keys. And two families differ on the pivot. In After Effects, Premiere and Lottie the position is where the anchor lands. In CSS, GSAP and OpenUSD the position places the origin, and the pivot only says what the layer turns about.

### The five values

A layer's transform is five values. Each is a [property](#decision-2--values-and-properties): a constant or keys.

| Name | Type | Unit | Default | Allowed |
| --- | --- | --- | --- | --- |
| `position` | pair | pixels of the parent | `0 0` | any finite number, fractions included |
| `pivot` | pair | pixels of the layer, or a share of its box | `0 0` | any finite number |
| `rotation` | number | degrees, clockwise on screen | `0` | any finite number, more than a full turn included |
| `skew` | number | degrees, as `skewX` in CSS and SVG | `0` | more than −90 and less than 90 |
| `scale` | pair | a factor, where 1 keeps the size | `1 1` | any finite number, zero and negative included |

In text, a pair is two numbers, and `scale="1.5"` is short for `scale="1.5 1.5"`. The matrix is derived from the values at a frame:

```text
M = T(position) · T(pivot) · R(rotation) · K(skew) · S(scale) · T(−pivot)
```

Points are columns and y points down. A layer is scaled, skewed and rotated about its pivot, and its origin is then placed at `position`. Scale, skew and rotation come in Lottie's order with its skew axis at zero. The pivot is the CSS, GSAP and OpenUSD kind: `position` means the same whatever the pivot is.

The matrix is never written in a file and never eased. A value between two keys is eased in its own unit, so a rotation from 0 to 720 turns twice.

### Why skew is in the set

Position, rotation and scale cannot hold every matrix a layer can end up with. Three ordinary actions leave a layer skewed:

- A layer is moved out of a group that is scaled more on one axis than the other.
- Several layers at different angles are scaled together.
- An SVG or a Lottie file with a skew is imported.

After Effects has no skew on a layer, and a layer there jumps when it leaves such a parent. With one skew angle the five values hold every 2D affine matrix, so each of these actions is exact. A layer that is never skewed never mentions it.

### From a matrix back to values

`decompose(matrix, hint)` returns the five values of a matrix. The hint is the layer's values before the edit.

1. The pivot is kept from the hint.
2. The first column of the matrix gives the rotation and the scale on x. The second column, turned back by that rotation, gives the skew and the scale on y.
3. One matrix can be written two ways: a rotation with a scale, or that rotation plus 180 with both scales negated. While the picture is not mirrored against the hint, both scales keep their signs. A turn of any size is then a change of rotation alone.
4. When the picture is mirrored against the hint, one axis has flipped. The way whose rotation is nearer the hint says which.
5. The rotation is taken on the turn nearest the hint, so turns add up.
6. A value the matrix does not determine is kept from the hint: the rotation at a scale of zero on x, and the skew at a scale of zero on y.

Without a hint, as for an import, the hint is the default values.

These hold, and are checked on thousands of random cases each by [a script](0012-transform-check.py):

| Guarantee | Meaning |
| --- | --- |
| Values survive their own matrix | `decompose(compose(v), v)` is `v` for any values, including several turns, flips, skew and a scale of zero. |
| Any matrix is rebuilt | `compose(decompose(m))` is `m` for any matrix that is not flat. |
| A pivot alone does not move a plain layer | A layer that is not turned, skewed or scaled has the same matrix under any pivot. |
| A pivot moved with its correction keeps the picture | Reading a matrix back with another pivot changes `position` only. |

### An edit in the picture

Every handle is one rule. A gesture is an affine change `G` in the pixels of the picture. For a layer with matrix `M` under a parent whose matrix to the picture is `P`, both at the playhead:

```text
M′ = P⁻¹ · G · P · M
values′ = decompose(M′, values)
```

The editor core computes this. The host sends the pointer and the handle it holds. What each gesture changes follows from the rule and needs no cases of its own:

| Gesture | `G` | Values that change |
| --- | --- | --- |
| Move | A translation | `position` |
| Turn about any point | A rotation | `rotation` by exactly the angle, and `position` |
| Pull a side or corner handle | A scale along the layer's own axes about the opposite handle | `scale` and `position` |
| Pull a handle through the opposite side | The same, with a negative factor | The scale of that axis changes sign. The rotation stays. |
| Scale several layers together | One scale about the middle of the selection | Each layer's `position` and `scale`, and `skew` and `rotation` for a layer at another angle |
| Move a layer to another parent | None. `M′ = Q⁻¹ · P · M` for the new parent `Q` | Whatever keeps the picture |

The script checks each row. Under a parent that keeps shapes, a turn leaves scale and skew alone. Twelve turns of 150 degrees end five full turns on. A random edit under a random parent lands on the matrix asked for.

Three rules complete it:

- **Only what changed is written.** A value that moved by less than a billionth of its size keeps its text.
- **A keyed value takes a key at the playhead.** A constant value stays a constant. This is how After Effects treats a property with keys. Moving a whole keyed path at once is a later intent.
- **A gesture writes round numbers.** A position goes to a hundredth of a pixel, an angle to a hundredth of a degree and a scale to four decimals. A typed value is kept as typed.

A layer whose parent is flat at the playhead, at a scale of zero, has no handles there.

### The pivot

The pivot is the point a layer turns, skews and scales about. It does not say where the layer is: `position` places the layer's origin. A layer that is not turned, skewed or scaled looks the same whatever its pivot is. This is the CSS, GSAP and OpenUSD family, and it is what Nothing has today.

The other family is After Effects, Premiere and Lottie, where `position` is where the anchor lands. The studies split evenly, three tools on each side, and both families round-trip equally well. One converts to the other by adding the pivot to the position. **Decided November 29, 2026: the pivot.**

Through the editor the two families behave the same, because an intent keeps the picture and corrects what else must change. They differ for a writer who changes the text directly:

- **A plain layer needs no arithmetic.** To grow a title from its middle, a writer adds a pivot and keys the scale. In the anchor family the position must be rewritten as well, and so must every key of a keyed position. On a turned or scaled layer both families need the same correction.
- **An editor's change rewrites fewer values** on a plain layer. With two writers on one file, the smaller change is the safer one.
- **Existing films keep their meaning.**

It gives up two things:

- **The readout of the video tools.** In After Effects and Premiere a clip's position is the point it turns about, usually its middle. Here it is the layer's origin.
- **Centring by position.** In the anchor family a title with its anchor at its middle stays centred on its position when its copy changes. Here a title grows from its origin, so centring a text needs an alignment property of its own.

**A share of the box.** A pivot may be written in pixels or as percentages of the layer's own box: `pivot="50% 50%"` is its middle. CSS and GSAP take both, and After Effects and Lottie take pixels only. A share matters for text. The width of a line depends on its font and its copy, so an agent cannot know the middle of a title without measuring it, and a pivot in pixels goes stale when the copy changes. The box is the layer's own bounds at that frame, before masks and effects. The cost is that the transform of such a layer depends on its layout, and that the pivot of a keyed shape moves with it. A group and a path keep a pivot in pixels. The default stays `0 0`, as in SVG, so a layer without a pivot reads as it does today. This is [question 6](#questions-to-settle).

**Moving the pivot of a turned layer** moves its picture. An intent moves the pivot and corrects `position` so the picture stays, as `smoothOrigin` does in GSAP and the Pan Behind tool does in After Effects. It is the same reading back: the matrix is kept and decomposed with the new pivot. The correction is exact at every frame while rotation, skew and scale are constant. Where one of them is keyed it is exact at the playhead only, and the reply says so.

### Size and scale

Some layers have a size of their own and some only a scale. A handle changes the one a person expects:

| Layer | A side or corner handle changes | Because |
| --- | --- | --- |
| Rectangle | `width` and `height`, and `position` | A stroke and a corner radius keep their size, as in Figma |
| Text | `width`, the wrap width | The glyphs keep their size |
| Image, video, SVG, path, group, a placed composition | `scale` | They have no size to change |

The core has both edits, and the request names one. The kit maps a handle to the table above. A host that wants After Effects' behaviour asks for `scale` everywhere.

### Zero and negative scale

Today a scale must be more than zero, so a layer cannot grow from nothing and cannot be mirrored. Both are everyday motion design. Any finite scale is allowed. A layer that is flat at a frame draws nothing, is not picked, and has no handles there.

### Whole pixels

A position is a number, where today it is a whole number of pixels with a fractional `translate` on top. The painter keeps what it does now for a layer on whole pixels at a quarter turn: it draws on the pixel grid without resampling. Snapping a drag to whole pixels is a choice of the editor and not a limit of the format.

### What changes from today

| Today | Proposed |
| --- | --- |
| `position` in whole pixels, with `translate-x` and `translate-y` keys added on top | `position`, a pair, constant or keyed |
| `pivot` in pixels | `pivot` in pixels or as a share of the box. Its meaning stays. |
| `rotation` as an attribute, or a `rotation` channel, never both | `rotation`, constant or keyed |
| `scale`, or `scale-x` and `scale-y`, each as an attribute or a channel, more than zero | `scale`, a pair of any finite numbers |
| `<motion>` keys that carry x, y, scale and opacity together | Removed. Each value has its own keys. |
| No skew | `skew` |

A converter rewrites existing films: a `translate` joins its `position`, and channels become keys of the value they belong to.

## Decision 2 — Values and properties

Everything an editor can change is a **property**: a named value of one type, which is a constant or keys.

| Type | Written as | Used for |
| --- | --- | --- |
| number | `12.5` | sizes, angles, opacity, levels |
| pair | `120 80` | position, pivot, scale, sizes |
| colour | `#rrggbb` or `#rrggbbaa`, straight sRGB | fill, stroke, text, lights |
| text | characters and named spans | copy |
| path | SVG path data | contours and masks |
| choice | a word from a fixed list | blend, cap, join, fill rule |
| file | a path | images, fonts, footage, sound, shaders |

- **One key type.** A key is a frame, a value and the easing that leaves it.
- **One easing type.** `linear`, `hold`, `steps(n)` and `cubic(x1 y1 x2 y2)`. The two y controls may leave 0 to 1, so a value can overshoot. Between two keys the default is `linear`. Each form is in at least two of the tools studied, as the table below shows.
- **One home and one name.** A property has the same name whether it is a constant or keyed. Opacity becomes an attribute. The first key is added to the property where it is.
- **A pair is keyed whole or split.** `position` takes keys of pairs, or `position-x` and `position-y` take keys of numbers, never both. Lottie does this.
- **One table describes every property:** its name, type, range, default and whether it can be keyed. The reader, the inspector and the documentation are made from it. Every numeric and colour property can be keyed unless the table says why not.
- **Numbers are 64-bit in the model.** The painter may narrow them.
- **Colour is one type with alpha everywhere**, text included. A keyed colour is eased in linear light.

The nine key mechanisms of today become this one. Reveal by character count and a wipe become keyed numbers.

### What the tools studied do

| | Lottie | CSS | GSAP | After Effects | Here |
| --- | --- | --- | --- | --- | --- |
| When a key is | A frame number | A percentage of the duration | Seconds, or a percentage | A time on the layer's clock | A frame |
| Easing between two keys | A cubic through two handles, whose y is not clamped. A hold flag. | `cubic-bezier()` with x in 0 to 1 and any y, `steps()`, and `linear()` through many points | Named families in `in`, `out` and `inOut`. A custom ease from path data or four numbers. | Handles in a graph, and hold | `linear`, `hold`, `steps(n)`, and `cubic` with any y |
| Where easing is written | On the key the interval leaves | On the key the interval leaves | On the tween or key that arrives | On each key | On the key the interval leaves |
| Easing when none is written | None. Every key carries handles. | `ease` | `power1.out` | Linear | `linear` |
| A bounce or an elastic | More keys | `linear()` with many points | A named ease | More keys, or an expression | More keys for now. [Question 8](#questions-to-settle) |
| Repeating | Not in the properties read | An iteration count, and `alternate` | `repeat` and `yoyo` | An expression | Not yet |
| Time inside a nested unit | A start time, a time stretch and a time remap on a precomposition | None | Nested timelines, each with a `timeScale` | Stretch and remap on a precomposition | A use has an in-point. Speed is a later property of a use. |
| Placing one thing after another | Absolute | A delay | A position parameter: after the last, at a label, or by an offset | Absolute | Absolute intervals. Closing a gap is a ripple edit. |
| A value relative to the current one, or spread over many targets | No | No | `"+=30"` and `stagger` | No | No. A file holds values, and a relative change is an edit. |

Three of four tools write easing as a cubic and count keys on a fixed clock, and Nothing does the same. The tools disagree on the easing of an interval that states none, so Nothing takes the plainest, which is linear. Where a tool stands alone, as GSAP does with relative values and CSS does with percentages, Nothing does not follow it.

Read at the source: [Lottie properties](https://lottie.github.io/lottie-spec/latest/specs/properties/#easing-handle) and [layers](https://lottie.github.io/lottie-spec/latest/specs/layers/#precomposition-layer), [CSS easing](https://drafts.csswg.org/css-easing-2/#cubic-bezier-easing-functions) and [animations](https://drafts.csswg.org/css-animations-1/#keyframes), which are editors' drafts, and GSAP's [eases](https://gsap.com/docs/v3/Eases/), [keyframes](https://gsap.com/resources/keyframes/) and [position parameter](https://gsap.com/resources/position-parameter/). The After Effects column is from memory.

## Decision 3 — The structure of a film

- **The model keeps the tree.** A composition has tracks, a track has clips, and a clip places artwork, media or another composition. The flat list the painter walks is derived from the tree and cached.
- **Authored and resolved values are separate types.** The authored tree is what the files say, with the place of each node in its text. The resolved tree has paths, clocks and track switches applied. Nothing is injected into a file's values on the way in.
- **A composition is a clip like any other.** It can sit on any picture track and carry its own properties. It is drawn apart from the rest when it has a transform, an opacity or an effect, and in place otherwise.
- **V1 is a track.** A gap is the absence of a clip. Cameras, 3D scenes and footage are limits of what a clip holds, and no longer of the track it is on.

This is the largest change and lands in two parts. The tree and the split of authored from resolved come with deleting and copying things, which need them. A composition on any track follows on its own.

## Decision 4 — Properties of a use

A row gains a block of its own, indented beneath it as camera cuts are today. It holds properties under the same names and in the same value grammar as artwork.

```text
[0,56) V2 transmission in 8
  opacity 0.8
  position 480 270
  scale
    key 0 0.9 cubic(0.2 0 0 1)
    key 12 1
[0,128) A1 score
  level -6
```

A use has the five values of a transform, an opacity, and for a sound a level in decibels. Speed, fades and transitions take the same form later. The pivot of a use defaults to the middle of its picture, `50% 50%`, so a clip turns and scales about its middle as it does in every video tool. Its position defaults to `0 0`. A level leaves the sound's detail file.

The alternative is to write the index in XML, which gives one syntax for everything and gives up the readable index. This is [question 3](#questions-to-settle).

## Decision 5 — Identity

Every row and every layer may carry an `id`: a short token, unique in its file, that says nothing about where the thing is. A name stays a label for people.

- A thing with an id is addressed by it: the path of a use through its compositions, then the id.
- A thing without one is addressed by its place, for one revision, as today.
- The editor writes an id the first time it edits a thing. An agent may write its own.
- A selection, an undo step, a review of an agent's change and a reference from one layer to another use ids.

Ids are not required, so a film written by hand stays short. This is [question 4](#questions-to-settle).

## Decision 6 — The source text

- **One vocabulary.** The names in the XML are the names in the model, the inspector and the wire. The JSON layer vocabulary is retired.
- **The reader keeps positions.** XML is read straight into the authored tree with the byte range of every element and attribute, so an edit rewrites one value and leaves the rest of the file as written.
- **Media is placed directly.** A row names a movie or a sound file. The one-line JSON details for footage and sound go away, and a source's starting point is the row's in-point, in frames. Built in E2: a row names the file with its extension, in double quotes where its path has a space. The details still open until a sound's level has a home on the row. [Format](../../../timeline/spec/README.md#media-in-a-row)
- **Frames are the unit of time in every file**, at the rate in the header. Samples leave the format. A film has one rate, and changing it is a tool's job.
- **One clock rule.** Every layer reads the clock of its parent, a `<video>` included.
- **Every file states a version:** `composition 1 fps 24/1 size 960x540`, and `<sequence version="1">`.
- **A name shared with SVG means what it means in SVG.** `<animate attributeName>` holds keys in another shape than SMIL and should be renamed. This is [question 5](#questions-to-settle).

## Layers that outlast a format

The format of a film will change, and more than once. The decisions above say what a film is made of. This section says where each part of that lives, so that a change of format is a change to one module.

| Layer | Knows | Changes when |
| --- | --- | --- |
| The model | Kinds of layer, value types, the property table, keys and easings, what a file states of a property, addresses and edits | A concept changes |
| The format | Which element is which kind, which attribute holds which property, how a value is written, which defaults are left out, where each thing is in the text | The format changes |
| The editor core | What a gesture or a typed value means, as edits | An editing rule changes |
| The wire and the kit | A property's description and its typed value, and one field for each value type | A value type is added |

- **The format is three functions.** `read` gives an artwork file as the model sees it. `apply` changes the text by a list of edits and leaves every other byte. `create` writes a new file. A new format replaces these and keeps their shape. They are a module and not a trait, because one format is read at a time. [Model](../../format/src/model.rs) · Format (`39af076a:format/src/xml/authored.rs`)
- **A property is a row of the table.** The editor names it by what it is. Its name is the name on the wire, in the pane and, today, in the file, as decision 6 says. Only the format writes that spelling, and a test holds the two names equal until a format chooses otherwise.
- **The model holds typed values and the format owns their grammar.** `#rrggbbaa`, `120 80` and a scale written as one factor are the format's.
- **What a file states is one of four things:** a written value, the default, keys, or a value held with a reason. A key is a frame of the layer's clock, a value of the property and an easing. The format decides what keys look like in the text, so the kind of key can change without the editor changing. Today a position's keys are two tracks counted from the position the layer states, and only the format knows it.
- **An edit to keys names the whole list.** The editor says which keys a property has, and the format changes the text by the difference: a value or an easing of a key that stays, a key put in beside its neighbours, a key taken out. A format with another kind of key writes the same list its own way.
- **An edit is also what history keeps and what is made again.** A session writes as it goes beside other writers of the same files. An edit names a layer and a value, so it can be made again on a file that changed underneath it, and taken back without taking back what someone else wrote. A copy of a file can do neither. A value cleared to its default is an edit for that reason. [Writing as it goes](../../spec/editor-session.md#writing-as-it-goes-beside-another-writer)
- **The editor core never touches the text of artwork.** The gestures of E1, the removal of a layer and the file a drop creates go through edits. A check reads the source and fails when the editor spells a property or an element, or when anything but the format parses artwork. Check (`39af076a:engine/tests/format_seam.rs`)
- **An address is the model's.** It is a layer's place among its siblings today and its id once the format writes one. Only the format turns it into a place in a text.
- **Tests are split by what a change of format rewrites.** The tests beside the format compare bytes and are rewritten with it. The tests of the editor ask through its requests and open films that are files, which a converter reaches. Films (`39af076a:engine/tests/films/README.md`)

What this does not cover:

- **The index.** The row grammar and the ripple and overwrite rules are in one file, and the editor writes rows as text when it brings media in. It gets the same split when rows gain ids and properties.
- **The painter's reader.** The painter is still fed by the older reader, which turns XML into the JSON vocabulary. It is replaced when the format changes, since it would be rewritten then anyway. Until then a test holds the two readers to the same values on every example.
- **Another kind of format.** A film that is a script, a node graph or a binary store changes the model too.

## Order of work

No decision is built on its own. Each lands inside a milestone that ends in something a person can do in the editor, and only as far as that milestone needs. [Editing milestones](../todos/editor.md#editing-milestones)

| Decision | Lands in | With this for a person |
| --- | --- | --- |
| 1 · The transform | E1, built | Move, turn and scale a layer in the picture |
| 6 · The source text: positions kept | E1, built | The file changes by the values that moved |
| 6 · Media placed by a row, frames only | E2, built | Bring media in by browsing and dropping |
| 6 · One clock rule | E4 | A value is keyed on the clock of its parent |
| 2 · Values and the property table | E3, a first slice built | See and change a value of a layer |
| 6 · One vocabulary and a version | With the format change | A value has one name wherever it is written |
| 2 · One kind of key | E4, a first slice built on today's tracks | Animate a value and choose its easing |
| 5 · Identity | E5 | A selection stays on the same thing through an edit |
| 3 · The film kept as a tree | E5 | Delete, duplicate, copy and add |
| 4 · Properties of a use | E6 | Give a clip its own look and level |
| 3 · A composition on any track | E7 | Use a composition like any clip, and open it |

## Proofs

| Claim | Test |
| --- | --- |
| The transform rules hold | [0012-transform-check.py](0012-transform-check.py), and the same properties in Rust beside [the values and the reading back](../../engine/src/editor/transform.rs) |
| An edit in the picture lands where the pointer is | A headless edit (`39af076a:engine/tests/editor_transform.rs`) on a turned child of a scaled group, compared with the matrix asked for |
| A converted film is the same film | Every frame of Signal Atlas before and after conversion |
| A property edit changes only its value | The bytes of a detail before and after, outside the value. Checked in the format module (`39af076a:format/src/xml/authored.rs`) and [the writer under it](../../format/src/ncf/source.rs). |
| An id survives a move | A selection held across a slide, a reorder and an outside edit |

## Questions to settle

All eight were answered November 29, 2026.

| | Question | Answer |
| --- | --- | --- |
| 1 | **Pivot or anchor.** Does `position` place the origin, as in CSS, GSAP, OpenUSD and Nothing today, or say where the anchor lands, as in After Effects, Premiere and Lottie? | The pivot. A change to it in the text touches one attribute on a plain layer, and existing films keep their meaning. [What it gives up](#the-pivot) |
| 2 | **Skew.** Keep it in the set, or leave it out and accept that a layer can jump when it leaves a parent? | Keep it. |
| 3 | **Properties of a use.** An indented block under the row, or an index in XML? | The block. |
| 4 | **Ids.** Optional and written by the editor on first edit, or required in every file? | Optional. |
| 5 | **SVG names.** Rename `<animate attributeName>`? | Rename it. The new name is open. Proposed: `<keys property="rotation">`, which holds `<key>` elements as the block under a row holds `key` lines. |
| 6 | **A pivot as a share of the box.** Allow percentages, or pixels only? | Allow them for a layer that has a box. The default is `0 0` for a layer and the middle for a use. |
| 7 | **A keyed colour.** Eased in linear light or in sRGB? | Linear light. |
| 8 | **A bounce and an elastic.** No single cubic holds either. | More keys for now. No named or drawn easing in the first version. |
