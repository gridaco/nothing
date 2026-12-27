# Source filters, backdrop filters and box shadows

A shape, group or sequence can own one optional `filter`. At [Level 2](#on-a-camera) a camera can own one as well. Its children form an ordered list of named image operations. The first operation receives the assembled local picture. Each subsequent operation receives the entire preceding result. Operations may repeat, and an empty list returns its input. The filter occupies no drawing slot among the owner's children.

```xml
<shape>
  <rect anchor-u="0" anchor-v="0" offset-x="16" offset-y="12" width="64" height="40" corner-radius="6"/>
  <box-shadow dx="0" dy="5" spread="1" sigma="3" color="#00000060"/>
  <fill><paint><image href="./mark.svg"/></paint></fill>
  <box-shadow inset="true" dx="1" dy="2" sigma="1" color="#20103060"/>
  <filter>
    <inner-shadow dx="2" dy="2" sigma="1" color="#10305080"/>
    <blur sigma="1"/>
    <drop-shadow dx="6" dy="0" sigma="2" color="#10305080"/>
  </filter>
</shape>
```

For a shape, start with attached drawables written before the geometry. Assemble outer box shadows, fill, inset box shadows and strokes, then the attachments written after the geometry. [Attachment order](attached-drawables.md#order-and-compositing) For a group, assemble its children on transparency. For an active sequence, obtain its sampled picture. A nonempty source filter establishes this isolated input even on a pass-through owner and even for a sampled identity operation. Filter the resulting image in the owner's local coordinates, apply the owner's mask and opacity once, then transform and composite into the parent. A filter can extend pixels outside the original geometry. The scene viewport and any enclosing clips still apply. On a referenced sequence, the source scene clips its own picture before the placement filters it. Sound is independent of these operations. [Spatial composition](spatial.md#compositing-and-coverage) · [Sequence clocks](sequences.md)

## Backdrop blur

A shape, group or sequence may own one `backdrop-filter` in addition to its source `filter`. It contains exactly one `blur`. Its nonnegative `sigma`, default zero, and its animation use the ordinary blur units and owner clock. Both filter declarations are properties of the drawable. Their XML positions do not determine their evaluation order.

At the owner's paint position, take the accumulated image **D** in its parent paint scope at the sampled instant. At the scene root this includes the background and earlier drawables. Inside an isolated owner it includes earlier painting in that picture. An unfiltered pass-through owner also exposes its enclosing backdrop to its contents. Inside a referenced scene the read starts with that scene's own background. A backdrop filter on the *placement* reads the enclosing scope. An inactive sequence contributes nothing. Sampling a standalone scene requires only its declared inputs.

Compute **F** by Gaussian convolution of D in premultiplied linear sRGB, including alpha, using the owner's local coordinates. The full local-to-picture map carries the kernel into picture space, including camera zoom and nonuniform scale. Clamp samples at a finite scene viewport edge. Empty parts of an isolated scope are transparent. The kernel may read past the edge of the affected geometry or mask. An allocation or tile edge introduces no sampling boundary.

For a shape, let **g** be coverage of its sampled filled geometry, including holes, independently of fill paint, stroke, shadow and attachments. For a group or sequence, require an explicit owner mask and use **g = 1**. A missing required mask, a duplicate backdrop filter, or any operation list other than one blur requires a diagnostic. Let **w** be its mask coverage (default one) times its opacity. Keep the existing source compositing behavior throughout the owner:

1. Form the adjusted background **A = mix(D, F, g)** in premultiplied linear sRGB.
2. Convert A to premultiplied encoded sRGB. Draw the owner onto A according to its [layer blend mode and source scope](spatial.md#compositing-and-coverage) to obtain **C**.
3. Replace the destination with **mix(D, C, w)** in that same premultiplied encoded space. Apply w once to all four channels.

A zero sigma gives the ordinary source compositing result. A transparent panel can blur through its geometry. Its source shadow can extend beyond that geometry. A geometry mask or boolean operand reads only geometry. When rendering a mask's visual source, evaluate it in its own transparent scope.

In the [panel case](../conformance/backdrop/panel.nothing), resize one rectangle to move the tint and blur boundary together. Edit the blur's sigma to soften the plate, or edit the separate source shadow to move the panel's shadow. CSS also gives a drawable a backdrop effect and an independent source effect. SVG 1.1 exposes image inputs on individual graph primitives. An After Effects adjustment layer gives the effect its own position in the layer stack. The panel edit needs one geometry owner and two independently editable effects. [CSS backdrop filters](https://drafts.fxtf.org/filter-effects-2/#BackdropFilterProperty) · [SVG filter inputs](https://www.w3.org/TR/SVG11/filters.html#FilterPrimitiveInAttribute) · [After Effects adjustment layers](https://helpx.adobe.com/after-effects/desktop/work-with-layers/create-layers/creating-layers.html)

## Operations

| Operation | Meaning |
| --- | --- |
| `blur` | Convolve premultiplied linear-sRGB color and alpha with a normalized, isotropic Gaussian. Source blur samples transparent black beyond the input. Backdrop blur uses its scope’s sampling boundary. |
| `drop-shadow` | Blur the **input alpha**, offset it by `dx` and `dy`, and multiply it by the alpha of `color`. Tint with that color's RGB. Composite the original input over this shadow in linear sRGB. The next operation sees both. |
| `inner-shadow` | Tint the **preceding image** along the inside of its alpha silhouette, including around holes. Preserve its alpha at every pixel. Positive `dx` shades the left inside edge of an opaque vertical bar. |

For an inner shadow, let `A` be the input alpha and `B` its Gaussian blur offset by `(dx, dy)`, with zero beyond the input before convolution. Set `q = color.alpha × (1 − B)`. For input premultiplied linear-sRGB color `P` and straight linear shadow color `C`, output `((1 − q) × P + q × A × C, A)`. A fully transparent input stays transparent. A translucent region can receive tint throughout, even with zero blur and offset. The next operation receives this whole image.

All Gaussian blurs, including box shadows, take the same nonnegative `sigma` in local units. Zero copies the input to the blur stage. A zero-sigma shadow has a sharp edge. `dx` and `dy` are finite signed local lengths, right and down positive. These three lengths default to zero. Each shadow requires an explicit `color="#RRGGBBAA"` in encoded sRGB. Convert colors to the working space for filtering. Offsets, spread, sigma and color can each own an ordinary property track. A placement's filter samples on the placement's parent clock, and filters within its source sample on the source clock. [Property animation](animation.md)

## Shaders

**Level 2, provisional.** The format owner reviews these rules once they have seen them work, and may still change them. [Status](README.md#shaders)

A `shader` is one operation in a `filter`. A function that the author wrote computes its result, and the scene gives the function its values. It stands anywhere in the list and may repeat, like the named operations.

```xml
<filter>
  <shader href="./ripple.wgsl">
    <param name="height" value="5"/>
    <param name="phase" value="0">
      <animate attributeName="value">
        <key frame="0" value="0" ease="linear"/>
        <key frame="96" value="18"/>
      </animate>
    </param>
  </shader>
  <drop-shadow dx="0" dy="4" sigma="3" color="#10203060"/>
</filter>
```

A backdrop filter takes no shader. On `shader` and `param`, every unqualified attribute must be defined for that element. [Source and names](README.md#source-and-names)

### The shader file

`href` is a static local reference to one UTF-8 file whose name ends in `.wgsl`, ignoring ASCII case. Resolve it relative to the file that declares it, including inside a placed scene. A document reader can check the reference without opening the file.

The file is written in WGSL and declares a function named `effect`. [WGSL](https://www.w3.org/TR/WGSL/)

```wgsl
fn effect(p: vec2f, color: vec4f, height: f32, phase: f32) -> vec4f {
    return source(p + vec2f(height * sin(p.y / 9.0 + phase), 0.0));
}

fn reach(height: f32, phase: f32) -> f32 {
    return height;
}
```

The first two inputs are a point and the color of the picture there. They go by position, so the file may give them other names. Every input after them is a [control](#controls). The function returns the color to paint at the point.

The file may declare functions, constants, structures, aliases and private variables of its own. A private variable starts from its declared value at every point. An entry point, a binding, an `override`, a workgroup variable, a barrier, a derivative and `discard` are errors.

A reader supplies two functions, [`source` and `bounds`](#what-the-function-works-with). So a function, constant, structure, alias or private variable of the file can't have one of these names. A variable inside of a function and an input of a helper still can. Names that begin with `nothing_` are reserved for what a reader supplies in the future. A file can't use one anywhere, not even for a variable inside of a function, an input or a member.

### Controls

Each `param` gives one control its value. `name` is static and says which one. A control written `f32` takes a finite number that single precision can hold. One written `vec4f` takes a color, `#RRGGBBAA` in encoded sRGB. No other type can be a control. The order of the `param` elements means nothing.

The scene gives every control a value. A control without a `param`, a `param` that names no control and a value of the other kind are errors that name the control. So is a second `param` of the same name.

A name is whatever WGSL allows for an input. It begins with a letter or an underscore and goes on with letters, digits and underscores. Letters outside ASCII count, as in `두께`. A single underscore, a name that begins with two of them, and the keywords and reserved words of WGSL are errors. The names `p`, `color`, `source` and `bounds` are errors as well, because a shader finds the point, the color there, the picture and its box under them. So is every name that begins with `nothing_`. [WGSL identifiers](https://www.w3.org/TR/WGSL/#identifiers) · [Reserved words](https://www.w3.org/TR/WGSL/#keyword-summary)

`value` takes ordinary property tracks on the clock of the filter's owner. A number interpolates like any scalar and a color like a `solid` paint's. Every key gives the same kind of value as the base. A [morph target](shape-keys.md) can't set a control. [Property types](animation.md#property-types-and-exceptions)

### What the function works with

- **Points.** On a shape, group or sequence, a point is in the owner's local units, x to the right and y down. The result moves, turns, stretches and grows with the drawable. On a camera see [below](#on-a-camera).
- **Zero.** Points count from the owner's local origin, which is where `translate-x` and `translate-y` put it. A rectangle, circle or ellipse lies around that point, unless its geometry has an offset or another anchor. A placed scene has it in its top left corner. Numbers in the geometry don't move it, such as `x` and `y` of a text or the points of a path. So to take a shader along with a word, move the shape, or a group around it. Left of zero and above it, points are negative. Build a pattern with `fract` or `floor`, because `%` keeps the sign and leaves half of it out.
- **Colors.** `color`, what `source` returns and every color control are premultiplied linear sRGB, as in every other operation. The result is read the same way. Its alpha is limited to 0 to 1 and each of its other values to 0 to that alpha. A value that isn't a number counts as 0. No color can be brighter than its alpha, so a glow covers what is behind its owner and doesn't light it. For one that adds light, paint it on a layer of its own with `blend-mode="screen"`.
- **Nearby points.** `source(q)` returns the color of the same input at the point `q`. Between samples the colors change evenly. Past the input's edge it is transparent, and on a camera the edge of the frame goes on. A point that isn't a number has no color. `source(p)` is `color`. The input reaches past the frame wherever the drawable does. A reader may hold that part with less detail than what is in view.
- **The box.** `bounds()` returns the left edge, the top edge, the width and the height of the box around the picture that the function receives, as a `vec4f` in the units of the point. [The table below](#where-it-paints) says what that box holds. What earlier steps added counts, and what this shader's own `reach` adds doesn't. On a camera it is the frame. So `(p - bounds().xy) / bounds().zw` goes from 0 to 1 across the box, whatever its size. The box follows the artwork, and an arm that stretches out makes it wider. To hold it still, draw a rectangle with a transparent fill under the artwork.
- **Time.** There is no clock and no memory of another frame. A shader moves because a control has keys, so jumping to a frame gives what playing to it gives. Where one needs a clock, give a control linear keys from the first frame to the last.
- **Random numbers.** Make them from whole numbers, as in [mist](../examples/shaders/recipes/mist.wgsl). WGSL leaves the last digits of `sin` and similar functions to each graphics card, and the usual `fract(sin(x) * 43758.5)` shows only those. The same frame then has other grain on another computer.
- **Edges.** An edge that the function makes from its point, such as the rim of a printed dot, comes out as smooth as the edge of a shape. It needs no softening by hand. An edge made from a color is as fine as the input.

### Where it paints

A shader paints inside a box and nowhere else. This is the smallest box along the owner's own axes that holds everything the owner has painted before this operation. It follows from what is drawn, never from which pixels happen to show.

| Painted before | What the box holds |
| --- | --- |
| A fill or a stroke | Its exact outline after every transform in between. A stroke counts with its width, caps, joins, trim and brush, and text with its glyphs. The paint's color makes no difference, even when it is transparent. |
| A mesh | Its triangles. |
| A placed scene or film | Its whole frame. |
| A blur | The box before it, larger by three `sigma` on every side. |
| A shadow | A drop shadow and an outer box shadow add the box of the caster, larger by three `sigma` on every side and moved by the offset. Their color makes no difference either. An inset box shadow adds the geometry it lies in, and an inner shadow nothing. |
| A shader | The box it paints in, with its reach. |
| A backdrop blur | The geometry or the mask that limits it. |
| A mask or a clip | What is common to its own box and the box of what it covers. An inverted clip takes nothing away. |

The filter of a child is measured along the child's own axes, and its box then counts as a rectangle that is transformed with the child. A drawable with an opacity of 0, a placement that isn't active and a shape without paint add nothing. The viewport doesn't limit the box. If nothing was painted, there is no box and the shader paints nothing. Artwork without any width or height counts as nothing, such as the fill of a straight line. To set the box by hand, draw a rectangle with a transparent fill under the artwork.

To paint past the box, as an outline does, the file declares a second function, `reach`. It takes every control of `effect`, also those it doesn't use, in any order. It returns, as an `f32`, how far to go on all four sides, in the owner's units. The distance is finite and at least 0. It is worked out once for the whole picture and before the box is known, so `reach` can call neither `source` nor `bounds`. Go a unit further than the effect needs, and the box never cuts its soft edge.

### On a camera

A `camera` may own one `filter` with any of these operations. The first one receives the finished picture of the camera's own scene, with its background, after the view and any focus blur. The result fills the frame in its place. Only the camera that the scene selects at that instant applies. In a placed scene its own camera's filter works on its picture before the placement does.

The point is in viewport units from the top left corner of the frame, whatever the camera shows. A zoom doesn't change the size of what a shader draws. `sigma`, `dx` and `dy` are in the same units. Every operation repeats the edge of the frame beyond it. The frame is the box, so `bounds()` begins at 0, 0 and gives the size of the viewport, and `reach` adds nothing here.

To give a whole film one look, link the same file from the camera of each scene.

### Mistakes and trust

An evaluating reader reports a missing or unreadable file at the `shader`, a mistake in the file with the file's name, line and reason, and a mistake about a control with the control's name. A reader that can't run shaders reports the `shader`. It never leaves one out silently. A preview may keep its last good picture beside the message. An export stops. [Diagnostics](README.md#diagnostics-and-evidence)

A shader is a program. A reader runs those of a project only after its user or its caller has agreed. Checking a document runs nothing and needs no consent.

### What a shader cannot do

A shader in a `filter` repaints a finished picture. It never moves shapes. It has no access to a fill or a stroke by itself, to what is behind its owner, to earlier frames, to another picture or to a blurred copy. A reader may refuse one that takes too long or too much memory, naming its file.

All of this is said of shaders in a `filter`. One that moves the points of a shape or paints a surface would be a kind of its own, with rules of its own. How a shader meets a group with depth is undecided.

The function follows SwiftUI, where a color effect receives a position, a color and then the author's own arguments, and a layer effect may also read nearby points. A distance past the edge and the box have their precedents in the same place, `maxSampleOffset` and `boundingRect`. [Color effects](https://developer.apple.com/documentation/swiftui/view/coloreffect%28_:isenabled:%29) · [Layer effects](https://developer.apple.com/documentation/swiftui/view/layereffect%28_:maxsampleoffset:isenabled:%29) · [Arguments](https://developer.apple.com/documentation/swiftui/shader/argument)

In the [lake](../examples/shaders/README.md), one shader ripples a mirrored placement and another turns the whole frame to dusk. Six [recipes](../examples/shaders/README.md#recipes) show stripes, noise with a clock, how dark a color looks, a negative, an outline and a glow. [Conformance cases](../conformance/README.md#shaders)

## Outer box shadows

A shape with rectangle geometry may own any number of `box-shadow` children. Each uses the same sampled, untransformed rectangle, including its used corner radii. The caster is opaque geometry even where the rectangle's fill is transparent. The default `inset="false"` draws the outer shadows behind the fill. Paint shadows of the same kind in document order, later over earlier.

1. Expand the rectangle outwards on each side by `spread`, a signed local length with default zero. A negative value contracts the caster. A zero-area original or collapsed caster casts no shadow.
2. Keep square corners square. Add the spread to each other used radius, floor it at zero, and apply the rectangle's proportional fit rule to the resulting radii. [Rectangle corners](graphics.md#rectangle-corners)
3. Blur the caster coverage with `sigma`, offset by `dx` and `dy`, and tint as for a drop shadow. Exclude the original rounded rectangle's interior from the result, including when the shape has no fill. Each box shadow samples its own caster independently.

## Inset box shadows

With `inset="true"`, the same rounded rectangle defines an opening in an opaque plane. Start from the used corner radii and resize the opening using the outer-shadow rules above with the sign of `spread` reversed. Positive spread makes the inner band thicker. Blur the opening coverage, shift it by the authored offsets, and tint its complement with the shadow color. Clip the result to the original rounded rectangle. A collapsed opening shades the entire original rectangle. A zero-area original draws nothing.

Paint inset shadows above the fill and below every stroke. An unfilled rectangle can therefore show an inset shadow. Its opacity comes from geometry and shadow color. In contrast, an image `inner-shadow` preserves the alpha of its input. The `inset` boolean accepts the discrete hold tracks used by other enumerated properties.

A geometry mask or boolean operand reads geometry alone. An alpha or luminance mask reads the rendered shape, including its shadows and filter. [Mask coverage](graphics.md#mask-on-a-shape)

For interchange, copy an isotropic SVG Gaussian standard deviation or CSS filter blur length to `sigma`. A CSS box shadow with blur radius 16 uses a reference Gaussian with sigma 8. CSS lists the foremost box shadow first, so reverse its list when mapping overlapping shadows. Verify spread and corner geometry on import. [CSS shadow blurring](https://www.w3.org/TR/css-backgrounds-3/#shadow-blur) · [CSS filters](https://www.w3.org/TR/filter-effects-1/#FilterFunctions)

[Layer filters](../examples/layer-filters.nothing) · [Inner shadows on geometry and image alpha](../examples/inner-shadows.nothing)
