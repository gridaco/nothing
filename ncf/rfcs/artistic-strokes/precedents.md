# Precedents for brushed strokes

A brushed stroke draws artwork along a route. This study asks how published standards, file formats, papers and tools define artwork along a line, and what they say it shows while the line is drawn on over time. The survey comes first, in the sources' own terms. [The chapter against the sources](#the-chapter-against-the-sources) then reads the brush chapter rule by rule. [Brush strokes](../../spec/brush-strokes.md) · [Decision record](README.md) · [gridaco/nothing#167](https://github.com/gridaco/nothing/issues/167)

## Findings

1. **Paint standards paint areas.** SVG, PDF, CSS and the HTML canvas fix a pattern to the page, and a stroke shows the part of it that the stroke covers. None of them lays artwork along a line.
2. **Line artwork belongs to the stroke.** OGC nests a line graphic in its stroke, bends it with the line and reads the middle row of an image as the line. CSS fits an image to a border, and SVG stretches text along a path by distance along it and offset across it.
3. **Stretch is the first fit, and its model was published in 1993.** The initial value of the CSS fit is `stretch`. The skeletal stroke papers define the box and the map that drawing tools ship as an art brush.
4. **No ratified standard defines artwork stretched along an arbitrary stroke.** The SVG Working Group resolved to add a width profile, sketched a brush element and deferred patterns along a stroke to a later module. It specified none of them.
5. **Corners, folds and a changing length each have more than one published answer.** The 1993 paper gives three joints for the artwork and a deformation model that avoids folds. A paper of 2010 names stretching and tiling as the two simple policies for a line whose length changes, with the cost of each.
6. **Most brushes are stamps.** Brush formats count spacing in tip sizes and store a seed. The texts that place copies along a line start at a written offset and state what happens at the ends.
7. **Line artwork is usually a picture.** Every standard that names line artwork takes an image. Artwork limited to outlines appears once, in a working group sketch that chose it for the cost of the alternative.
8. **In animation the brush holds as a gesture.** Five passages of brush-heavy animation, mirrored privately in motion, needed no change to a stretch rule. They lacked tone in the artwork, a clock that holds on a step, a seed, a rough edge on a shape, width and ends along a stroke, and reuse. [Five passages in motion](#five-passages-in-motion)

## Scope and method

**Questions.** Each text was read for seven things.

1. Where artwork along a line is attached: to the paint, the stroke, the geometry or an object of its own.
2. How the artwork is fitted to the length of the line.
3. What units its size and its spacing use.
4. What happens at a corner, in a tight bend and where the line crosses itself.
5. What happens at the ends, on a line too short for the artwork and on a line whose length changes.
6. What the artwork is, and where its color comes from.
7. How a random result is made to repeat.

**Sources.** The drawing tools were collected in the issue's draft, and the chapter was built beside them. The standards, formats and papers were read afterwards, to test the chapter against sources it was not built from: ratified standards first, then drafts and working group records, published formats and shipping interfaces, and papers. Each row gives the standing of its text, because the texts nearest to a brush never left draft.

**Reading.** Each statement was checked against the linked text on the date given. Tools were read on 2026-12-06. Standards, formats and papers were read on 2026-12-11. Statements are paraphrased. [Limits](#limits) says which texts were read in part and which were named and not read.

**Out of scope.** How a brush is spelled, how a renderer builds a mark, and brushes driven live by a pen.

## Sources

### Paint on the area of a stroke

| Text | Standing | What it defines |
| --- | --- | --- |
| SVG 1.1, paint servers | W3C Recommendation, 2011 | A stroke is painted with a color, a gradient or a pattern. A pattern's tile is placed in user space or in the bounding box of the element. A stroke painted this way must equal the stroked shape converted to a path and filled with the same paint. [Gradients and patterns](https://www.w3.org/TR/SVG11/pservers.html) · [Stroke properties](https://www.w3.org/TR/SVG11/painting.html#StrokeProperties) |
| PDF 1.7 | ISO 32000-1:2008 | A pattern is fixed to the page. Its matrix maps pattern space to the default coordinate space of the page, so transformations made in the page's content do not move it. A tiling cell is repeated at fixed intervals to fill an area, and stroking and filling paint with it alike. An uncolored tiling pattern is a stencil that the current color is poured through. The one thing laid along a path is the dash pattern, with an array and a phase in user space units. [PDF 32000-1:2008](https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/PDF32000_2008.pdf) |
| CSS Fill and Stroke 3, `stroke-image` | First Public Working Draft, 2017 | Stroke images are laid out as background images are, in a positioning box, and the stroke geometry cuts them out. [Stroke paint](https://www.w3.org/TR/fill-stroke-3/#stroke-paint) |
| HTML canvas, `strokeStyle` | Living Standard | A pattern is anchored at the origin of the coordinate space and repeated across it, whatever path is stroked. [Canvas patterns](https://html.spec.whatwg.org/multipage/canvas.html#dom-context-2d-createpattern) |
| Qt `QBrush` and `QPen` | Shipping interface | A brush is the fill pattern of a shape. A pen has a brush, which fills the strokes the pen generates. [QBrush](https://doc.qt.io/qt-6/qbrush.html) · [QPen](https://doc.qt.io/qt-6/qpen.html) |

### Artwork fitted along a line

| Text | Standing | What it defines |
| --- | --- | --- |
| OGC Symbology Encoding 1.1, `GraphicStroke` | Implementation Specification 05-077r4, 2006 | A `Stroke` holds a `GraphicFill` or a `GraphicStroke` beside its SVG stroke parameters. The text names three kinds of stroke: a solid color, a fill pattern over the line's area, and a repeated linear graphic that is bent around the curves of the line. The graphic is an image in any format or a named mark. The line runs through the graphic between two hot-spots. In an image with no markup that is its middle pixel row, from the first column to the last. `InitialGap` and `Gap` space the copies, in pixels unless a unit is given. The text says nothing about corners or the end of the line. [Specification](https://docs.ogc.org/is/05-077r4/05-077r4.pdf) · [Schema](https://schemas.opengis.net/se/1.1.0/Symbolizer.xsd) |
| SVG 1.1 `textPath`, `method="stretch"` | W3C Recommendation, 2011 | Glyph outlines become paths, and their end points and control points are moved onto the perpendiculars of the path, which stretches and warps the glyphs. `startOffset` is a distance along the path or a percentage of its length. [Text on a path](https://www.w3.org/TR/SVG11/text.html#TextPathElement) |
| CSS Backgrounds and Borders 3, `border-image` | Candidate Recommendation Draft, 2024 | Offsets slice an image into four corners, four edges and a middle. The edges and the middle are fitted by `border-image-repeat`: `stretch`, `repeat`, `round`, which rescales until whole copies fit, or `space`, which spreads whole copies apart. The initial value is `stretch`. A width written as a plain number is a multiple of the border width. [Border images](https://www.w3.org/TR/css-backgrounds-3/#border-images) |
| SVG Working Group, border brushes | Agenda page of a 2013 meeting, last edited 2013-02-06. A sketch that never became a specification. | A `brush` element set as the paint of a stroke, modeled on CSS `border-image`, with `corner` and `side` children. The stroke width scales the brush. Its content is paths in solid colors, because deforming images and gradients along a path was judged too hard. [Border brushes](https://www.w3.org/Graphics/SVG/WG/wiki/F2F/Sydney_2013/Agenda/border_brushes) |
| SVG 2 requirements | Working group record, last edited 2014-01-31 | Under variable stroke width, the group resolved that SVG 2 shall include it. Under skeleton frames, a pattern along the stroke beyond dashes, it resolved to leave them out of SVG 2 and to work on them in a separate module. A comment calls a skeleton with a variable width more editable and more easily animated than a flattened path. The painting chapter of SVG 2 and the stroke and marker drafts of 2015 define no brush and no width profile. [Requirements input](https://www.w3.org/Graphics/SVG/WG/wiki/SVG2_Requirements_Input) · [SVG 2 painting](https://www.w3.org/TR/SVG2/painting.html) · [SVG Strokes](https://www.w3.org/TR/svg-strokes/) |
| Esri CIM, `CIMPictureStroke` | Published specification, version 3 | A stroke that draws a line with a repeating image file in a raster format. A tint colors the whole image, and a white tint keeps the image's own colors. [CIM symbols](https://github.com/Esri/cim-spec/blob/main/docs/v3/CIMSymbols.md) |
| MapLibre style specification, `line-pattern` and `line-dasharray` | Published specification | A line is drawn with an image from the sprite. Dash lengths are counted in line widths. [Layers](https://maplibre.org/maplibre-style-spec/layers/#line) |
| CSS Fill and Stroke 3, `stroke-dash-justify` and `stroke-dash-corner` | First Public Working Draft, 2017 | A dash pattern is stretched or compressed until it repeats a whole number of times, and a dash can be pinned to every vertex. [Stroke dashing](https://www.w3.org/TR/fill-stroke-3/#stroke-dashes) |
| AutoCAD linetype definitions | Vendor documentation of a file format | A dash pattern is fitted to each line so that the line starts and stops on a dash, lengthening the first and the last. A line too short for one pattern is drawn solid. A shape embedded in the pattern is never trimmed. [Simple linetypes](https://help.autodesk.com/view/OARX/2024/ENU/?guid=GUID-EF1DF0A9-2088-487C-8085-16FEE6425405) · [Shapes in linetypes](https://help.autodesk.com/view/OARX/2024/ENU/?guid=GUID-AF0613E6-5C8B-47F0-800C-8B2524BF2015) |

### Copies placed along a line

| Text | Standing | What it defines |
| --- | --- | --- |
| SVG 1.1 `marker` | W3C Recommendation, 2011 | Markers sit on the vertices of a path. `markerUnits` defaults to `strokeWidth`, so a marker's size follows the stroke. `orient="auto"` turns it to the path. [Markers](https://www.w3.org/TR/SVG11/painting.html#Markers) |
| SVG Markers, `marker-pattern` | First Public Working Draft, 2015 | A pattern of markers and gaps repeats along the whole length. A gap is a length, a number or a percentage of the path's length. A repeated marker that lands on a vertex faces the direction of the path there. [Repeating markers](https://www.w3.org/TR/svg-markers/) |
| Skia `SkPath1DPathEffect` and Android `PathDashPathEffect` | Shipping interface | A shape is replicated along the stroked path every `advance`, starting at `phase`. A copy is translated to its position, rotated to the path, or morphed, which transforms each of its points so that it bends with the path. [Sk1DPathEffect.h](https://github.com/google/skia/blob/main/include/effects/Sk1DPathEffect.h) · [PathDashPathEffect](https://developer.android.com/reference/android/graphics/PathDashPathEffect) |
| Esri CIM marker placements | Published specification, version 3 | Copies along a line by a template of marker and gap lengths, with an offset along the line and five rules for the ends: no constraint, a marker on the end, a full gap, a half gap, or a fit that adjusts the gaps. Other placements put a marker only on the extremities, at ratio positions or on vertices. Random sizes store a `seed`. [CIM symbols](https://github.com/Esri/cim-spec/blob/main/docs/v3/CIMSymbols.md) |
| MapLibre style specification, symbols on a line | Published specification | `symbol-spacing` is the distance between two symbol anchors, in pixels. `icon-color` applies only to single-channel icons. [Layers](https://maplibre.org/maplibre-style-spec/layers/#symbol) |

### A brush as a stored object

Most brushes in use are of this kind. The [stamp placement study](#drawing-tools) reports that more than nine in ten brushes in popular paint programs are stamp brushes.

| Text | Standing | What it defines |
| --- | --- | --- |
| W3C InkML | W3C Recommendation, 2011 | The one W3C standard with a `brush` element. A brush is a named set of properties that a trace references and another brush can inherit: width, height, color, transparency, tip shape and raster operation. The text leaves brush geometry and rendering to the application. [Brushes](https://www.w3.org/TR/InkML/#brushes) |
| Wacom Universal Ink Model | Open format and library | A vector brush applies a polygon at each point of a spline. A raster brush has a spacing, a scattering along the normal, a rotation mode, shape textures as PNG pictures, a tiled fill texture and a blend mode. A stroke names its brush by URI, carries a size at each point, stores a random seed and stores the parameters at which its spline starts and ends. [Brush model](https://github.com/Wacom-Developer/universal-ink-library/blob/main/uim/model/inkdata/brush.py) · [Stroke model](https://github.com/Wacom-Developer/universal-ink-library/blob/main/uim/model/inkdata/strokes.py) |
| Google Ink brush family | Open source format | A brush is a tip and a paint. A particle is emitted every `particle_gap_distance_scale` times the brush size. A texture is tiled in stroke space or stamped on each particle. A texture that winds along a continuous stroke is listed in the source as work to do. `self_overlap` says whether a stroke that crosses itself accumulates opacity or is covered once. The covered-once value cannot be combined with stamped textures. [brush_family.proto](https://github.com/google/ink/blob/main/ink/storage/proto/brush_family.proto) · [brush_paint.h](https://github.com/google/ink/blob/main/ink/brush/brush_paint.h) |
| MyPaint brush settings | Open format | 65 settings and 18 inputs such as pressure, speed and tilt. Dabs are counted per brush radius. The stock set is 196 presets, each a list of numbers. [brushsettings.json](https://github.com/mypaint/libmypaint/blob/master/brushsettings.json) · [Stock brushes](https://github.com/mypaint/mypaint-brushes) |
| GIMP brush files | Documented format | A `.gbr` file is one picture, a field that says grayscale mask or RGBA, and a default spacing as a percentage of the brush width. The stock set holds 21 pictures, 26 image pipes and 9 brushes described by numbers. None is an outline drawing. [GBR format](https://developer.gimp.org/core/standards/gbr/) · [Stock brushes](https://gitlab.gnome.org/GNOME/gimp-data/-/tree/main/brushes) |

### Trim, width and randomness

| Text | Standing | What it defines |
| --- | --- | --- |
| Lottie specification 1.0.1 | Lottie Animation Community | Shapes, styles and one modifier, Trim Path. A modifier alters the curves of the shapes before it, and a style then draws the result. There is no brush, taper or width profile. [Shapes](https://lottie.github.io/lottie-spec/latest/specs/shapes/) |
| Android `VectorDrawable` | Platform format | A path has `trimPathStart`, `trimPathEnd` and `trimPathOffset` as fractions of its length. Its stroke is a color or a gradient. [VectorDrawable](https://developer.android.com/reference/android/graphics/drawable/VectorDrawable) |
| SVG Working Group, variable width stroke | Proposal page, last edited 2014-04-09 | `stroke-profile-widths` lists widths as percentages of the stroke width, with a second value for the other side of the stroke. `stroke-profile-positions` places them by percentage of the path length, by length or by segment. `stroke-profile-repeat` repeats the profile. [Variable width stroke](https://www.w3.org/Graphics/SVG/WG/wiki/Proposals/Variable_width_stroke) |
| OpenUSD curves | Published schema | A curve carries `widths` with a chosen interpolation. [UsdGeomCurves](https://openusd.org/release/api/class_usd_geom_curves.html) |
| Filter Effects 1, `feTurbulence` | W3C Working Draft, 2018 | `seed` starts a pseudo-random generator, and the specification prints the generator's code with a test value. [feTurbulence](https://www.w3.org/TR/filter-effects-1/#feTurbulenceElement) |

### The literature of the stretch model

| Text | Standing | What it defines |
| --- | --- | --- |
| Hsu, Lee and Wiseman, skeletal strokes. Hsu and Lee, drawing and animation using skeletal strokes. | UIST 1993, read in full. SIGGRAPH 1994, read in abstract. | A picture is drawn around a reference backbone and a reference thickness, which span the unit square of the stroke's coordinates. Applying the stroke lays the backbone along a path by fraction of its length and the thickness along the normal. The path is a polyline or a piecewise cubic spline with a width. A picture is made of points, polygons and splines, or is a sampled image mapped as a texture. The 1993 paper names the plain map along the normal and says its result can wrinkle, overlap or fold back on itself. It replaces that map with a deformation model that compresses the inside of a bend, and then with one that spreads the deformation between the angle bisectors of each segment. It defines miter, bevel and round joints for the picture at a corner. In the round joint, lines along the picture become arcs about the joint. It notes that overlap cannot be removed where a path crosses itself, and should not be. Anchors keep the proportions of chosen features, and reference points split the backbone into sections that stretch separately. Width and shear angle can vary along the path. The 1994 paper proposes the stroke as a basic primitive for drawing programs and page description systems. [UIST 1993](https://doi.org/10.1145/168642.168662) · [SIGGRAPH 1994](https://doi.org/10.1145/192161.192186) |
| Asente, folding avoidance in skeletal strokes | Eurographics SBIM 2010, read in abstract | The model is commonly used to map a scanned natural-medium stroke onto a drawn path. Inside a corner or a tight curve the mapped artwork folds or creases, which the paper calls undesirable. Its method adjusts the skeleton before mapping and does not remove every fold. [Abstract](https://research.adobe.com/publication/folding-avoidance-in-skeletal-strokes/) |
| Bénard, Cole, Golovinskiy and Finkelstein, self-similar texture for coherent line stylization | NPAR 2010, first two pages read | Two simple policies texture a path whose length changes. Stretching fits the texture along the path a fixed number of times, so it deforms with the length and loses its character when stretched too far. Tiling keeps the texture's length, so under animation the texture slides on or off the ends. The paper proposes a self-similar texture to avoid both. [Paper](https://gfx.cs.princeton.edu/pubs/Benard_2010_STF/) |

### Drawing tools

| System | What it shows |
| --- | --- |
| Illustrator brushes | A path takes a brush as part of its stroke. An art brush stretches one piece of artwork along the length of the path. A scatter brush disperses copies of an object along it. A pattern brush repeats tiles and can give corners and ends their own tile. [Adobe brush types](https://helpx.adobe.com/in/illustrator/desktop/paint-and-fill/apply-and-edit-strokes/about-brushes.html) |
| Illustrator art brush options | An art brush scales in proportion, stretches to fit the stroke length, or stretches between two guides so that its ends keep their shape. An Overlap option adjusts joins and folds so that the artwork's edges do not overlap, or leaves them overlapping. Three colorization methods recolor the artwork from the stroke color: tints, tints and shades, and hue shift. [Illustrator reference, page 209](https://helpx.adobe.com/archive/en/illustrator/cc/2015/illustrator_reference.pdf#page=209) |
| Figma file schema | The extracted schema declares a `BRUSH` node, a `strokeBrushGuid` reference and two brush types, `STRETCH` and `SCATTER`. It separately declares variable-width points. Stretch uses in a decoded document carried baked stroke geometry beside their guide and brush reference. A scatter use carried explicit transforms and scatter settings. [Schema](https://github.com/gridaco/grida/blob/main/.ref/figma/fig.kiwi) · [Provenance](https://github.com/gridaco/grida/blob/main/.ref/figma/README.md) |
| Figma Draw | The workshop draws with a stretch brush and with a scatter brush. A detail of a stretch brush gets longer as the line gets longer. A scatter brush adds copies. The scatter brush study shows repeated shapes whose gaps contribute to the shading. [Stretch and scatter on screen](https://www.youtube.com/watch?v=cDUKJubo9y0&t=240s) · [Scatter brush artwork](https://www.figma.com/blog/figma-draw-scatter-brushes/) |
| Inkscape Pattern Along Path | A live path effect keeps a source pattern and a skeleton path and bends one along the other. The pattern can appear once, once stretched, repeated, or repeated and stretched. The effect measures the skeleton by arc length and offsets each pattern point along the skeleton's normal. It changes the geometry, so everything drawn from that path is bent. [Source](https://gitlab.com/inkscape/inkscape/-/blob/710e1ca0e2443882e2a1d5294bc9c5d757bef950/src/live_effects/lpe-patternalongpath.cpp) |
| After Effects write-on | The walkthrough shows a finished letter, a path traced over it, and a trimmed path used as the alpha matte, so that the advancing edge uncovers the lettering. [Write-on walkthrough](https://helpx.adobe.com/il_he/after-effects/how-to/write-on-effect.html) |
| Infinite Canvas brush mode | A tip image supplies opacity and a separate stroke color supplies the ink. [Brush mode](https://infinitecanvas.cc/guide/lesson-025#brush-mode) |
| Stamp placement study | Impressions are placed by cumulative distance along the polyline, so subdividing an unchanged polyline keeps their density. The study reports that more than nine in ten brushes in popular paint programs are stamp brushes. [Stamp placement](https://shenciao.github.io/brush-rendering-tutorial/Basics/Stamp/) |

### Motion, interface and game tools

None of these tools has a brush document. A brush is a few settings on the stroke, and presets belong to the application.

| Tool | What it offers along a stroke | Where it is kept |
| --- | --- | --- |
| After Effects shape layers | No brush. A stroke has a taper with start and end lengths, widths and ease, a wave, a trim and dashes. A taper's length is a share of the path or a fixed length. [Taper](https://helpx.adobe.com/after-effects/desktop/drawing-painting-and-paths/taper-shape-strokes/taper-shape-strokes.html) | On the stroke |
| After Effects paint strokes | Round stamps along a path that stay editable and can be animated: diameter, angle, roundness, hardness, spacing as a share of the diameter, opacity, flow, and an end value for write-on. [Paint strokes](https://helpx.adobe.com/after-effects/desktop/drawing-painting-and-paths/paint-tools-and-paint-strokes/paint-tools-brush-clone-stamp.html) | On each stroke. Presets in a panel set starting values only. |
| Apple Motion | Stamps made from a soft profile or from any image or movie layer. Spacing, width, opacity, color and angle vary along the stroke. Randomness has a written seed. Stamps anchor to the start or to both ends when the length changes, and build up normally or additively. [Style pane](https://support.apple.com/guide/motion/style-pane-controls-motn9f4a08f2/mac) · [Stroke pane](https://support.apple.com/guide/motion/stroke-pane-controls-motn173b5958/mac) | On the shape. Presets are shape styles in the application's library. |
| Rive | No brush. Thickness, feather, trim, dash and scripted effects. [Fill and stroke](https://rive.app/docs/editor/fundamentals/fill-and-stroke) · [Effect groups](https://rive.app/docs/editor/manipulating-shapes/effect-groups) | On the stroke. An effect group shares one stack across many strokes. |
| Cavalry | No brush. A width graph, a gradient along the stroke, dash and trim. A gradient along a trimmed stroke is compressed to the trimmed length or cropped by it. [Shape attributes](https://cavalry.studio/docs/nodes/shapes/common-attributes/) | On the stroke |
| Unity and Godot lines | A picture laid along the line by one mode word, stretch or tile, with a width curve and a color gradient along the line. [Unity line texture mode](https://docs.unity.com/en-us/engine/6000.6/script-reference/unityengine/linetexturemode) · [Godot Line2D](https://docs.godotengine.org/en/stable/classes/class_line2d.html) | On the line |
| Jetpack Compose stamped path effect | A shape repeated along the path, translated, rotated or morphed. [Stamped style](https://developer.android.com/reference/kotlin/androidx/compose/ui/graphics/StampedPathEffectStyle) | On the stroke's path effect |
| GeoServer `LineSymbolizer` | A graphic repeated along the line, after the OGC text. [LineSymbolizer](https://docs.geoserver.org/latest/en/user/styling/sld/reference/linesymbolizer/) | On the stroke |
| Android Ink and Apple PencilKit | Recorded pen points and a named brush. Android's brush has a tip shape, rules that map pressure and tilt to the tip, and texture layers that stamp or tile. [Android Ink brushes](https://developer.android.com/develop/ui/views/touch-and-input/stylus-input/ink-api-brush-apis-views) · [BrushTip](https://developer.android.com/reference/kotlin/androidx/ink/brush/BrushTip) · [BrushPaint](https://developer.android.com/reference/kotlin/androidx/ink/brush/BrushPaint) · [PencilKit stroke point](https://developer.apple.com/documentation/pencilkit/pkstrokepoint-swift.struct) | Android's brush family is a file of its own, which its documentation likens to a typeface. |

## Across the sources

### Where the artwork is attached

| Attached to | Texts | What follows |
| --- | --- | --- |
| The paint of the stroke's area | SVG paint servers, PDF patterns, CSS `stroke-image`, canvas `strokeStyle`, Qt `QPen` | The picture lies on the page and the stroke shows part of it. Bending the line does not bend the picture. |
| The stroke, as a line graphic | OGC `GraphicStroke`, Esri `CIMPictureStroke`, MapLibre `line-pattern`, Unity and Godot lines, Illustrator and Figma | The picture follows the line. OGC keeps a fill pattern as a separate kind of stroke. |
| The stroke's paint, following the line | The SVG group's border brush sketch | One property holds a color or a brush, so a brushed stroke has no paint of its own. |
| The geometry, as an effect | Inkscape's Pattern Along Path, Skia's path effect, Lottie's modifiers | Everything drawn from that geometry is changed. |
| An object held by reference | InkML `brush`, SVG `marker`, Wacom's brush URI, Figma's brush reference, Android Ink's brush family | Many strokes share one brush. |

### How artwork is fitted to a length

| Fit | Texts |
| --- | --- |
| One copy stretched over the whole length | CSS `stretch`, which is the initial value. Skeletal strokes. Illustrator's art brush stretched to fit. Figma `STRETCH`. Inkscape's single stretched copy. The stretch mode of Unity and Godot lines. The stretching policy of the 2010 paper. |
| One copy stretched between protected ends | CSS `border-image-slice`. The anchors and reference points of skeletal strokes. Illustrator's stretch between guides. |
| A tile repeated at its own length | CSS `repeat`. OGC `GraphicStroke`. Esri `CIMPictureStroke`. MapLibre `line-pattern`. Illustrator's pattern brush. Inkscape's repeated copies. The tile mode of Unity and Godot lines. Google Ink's tiled texture. The tiling policy of the 2010 paper. |
| A tile adjusted until whole copies fit | CSS `round` and `space`. CSS `stroke-dash-justify`. Inkscape's repeated and stretched copies. Esri's fitted ending. AutoCAD's alignment. |
| Separate copies at intervals | SVG `marker-pattern`. Skia's path effect and Compose's stamped effect. Esri marker placements. MapLibre symbols. Illustrator's scatter brush. Figma `SCATTER`. Raster brushes in Wacom, GIMP, MyPaint and Google Ink. After Effects paint strokes. Apple Motion. |
| Copies that bend with the line | OGC `GraphicStroke`. The morph style of Skia and Compose. |
| A tip swept along the line, with no artwork | InkML's tip shape. Wacom's vector brush. |

### What the artwork is and where its color comes from

| Artwork | Texts |
| --- | --- |
| A picture | OGC, which takes an image in any format or a named mark. CSS, which takes any image. Esri, MapLibre, Wacom, GIMP, Google Ink, Apple Motion, Unity, Godot and Android Ink. |
| Outlines only | The SVG group's border brush sketch, which kept to paths in solid colors for the cost of deforming pictures. Skia's path effect and Compose's stamped effect, which repeat a path. |
| Outlines or a sampled image | Skeletal strokes |
| Numbers only | InkML, MyPaint, GIMP's brushes described by numbers and After Effects paint strokes |
| Coverage that takes its color from outside | PDF's uncolored pattern, MapLibre's single-channel icons, GIMP's grayscale brushes and Infinite Canvas's brush mode |
| A picture with its own color | PDF's colored pattern, GIMP's RGBA brushes, OGC's external graphics and Esri's pictures |
| A picture with its own color under a tint | Esri's tint and Illustrator's colorization methods |

### Units

| Quantity | Unit | Texts |
| --- | --- | --- |
| Size across the line | The stroke width | SVG `markerUnits`, whose default is `strokeWidth`. The border brush sketch. CSS border image widths written as plain numbers. The variable width proposal. Skeletal strokes. |
| Spacing | An absolute distance | Skia `advance`, MapLibre `symbol-spacing`, OGC `Gap`, Esri's placement template and PDF's dash array |
| Spacing | Tip sizes or line widths | GIMP, as a percentage of the brush width. MyPaint, as dabs per radius. Google Ink, as a multiple of the brush size. After Effects paint strokes, as a share of the diameter. MapLibre `line-dasharray`, in line widths. |
| Spacing or position | A share of the path's length | SVG `marker-pattern` gaps, SVG `startOffset` and the positions of the variable width proposal |

Skia and MapLibre measure spacing from one copy to the next. OGC and Esri measure the empty gap between copies.

### Corners, folds and crossings

| Question | Published answers |
| --- | --- |
| The artwork at a corner | Miter, bevel and round joints for the picture, in the 1993 paper. A separate corner tile, in CSS border images, Illustrator's pattern brush and the border brush sketch. A dash pinned to each vertex, in the CSS dash draft. OGC states nothing. |
| A copy on a vertex | A vertex marker faces the bisector of the corner in SVG 1.1. A repeated marker that lands on a vertex faces the direction of the path in the SVG Markers draft. |
| A bend tighter than half the width | The plain map along the normal, which wrinkles, overlaps or folds back. A deformation model that compresses the inside of the bend, and one that spreads the deformation between the bisectors of each segment. These three are in the 1993 paper. A skeleton adjusted before mapping, in Asente's paper. An option that adjusts joins and folds or leaves them overlapping, in Illustrator. SVG text on a path moves control points and leaves the curve between them to the renderer. |
| A mark that crosses itself | Covered once or accumulated, as a stored value in Google Ink. A stroke equal to its outline filled once, in SVG. The 1993 paper keeps the overlap where a path crosses itself. |

### Offsets, ends and short lines

| Question | Published answers |
| --- | --- |
| Where the first copy starts | OGC `InitialGap`, Esri `offsetAlongLine`, SVG `startOffset`, Skia `phase` and PDF's dash phase |
| How whole copies meet the ends | Esri's five ending rules. CSS `round` and `space`. CSS `stroke-dash-justify`. AutoCAD's alignment. Apple Motion's anchoring of stamps to the start or to both ends. |
| A line too short for one copy | AutoCAD draws it solid and never trims a shape in the pattern. |
| The ends of line artwork | OGC states nothing. No text read gives line artwork a cap. |

### A line whose length changes

| Text | Answer |
| --- | --- |
| Lottie | A trim alters the curve first, and the style draws what is left. |
| Android `VectorDrawable` | A trim on a path whose stroke is a color or a gradient |
| Bénard and others | Stretching refits the texture and deforms it. Tiling keeps its scale and slides it on or off the ends. |
| Cavalry | A gradient along a trimmed stroke is compressed to the trimmed length or cropped by it, as the author chooses. |
| After Effects | A taper's length is a share of the path or a fixed length. A paint stroke has an end value for write-on. Finished lettering is uncovered through a trimmed matte. |
| Apple Motion | Stamps anchor to the start or to both ends. |
| OGC, CSS, Illustrator, Figma and Inkscape | Nothing stated. Their lines do not change length over time. |

No text read applies a trim to artwork stretched along a line.

### Randomness

| Text | How a random result repeats |
| --- | --- |
| Esri CIM | Random sizes store a seed. |
| Wacom Universal Ink | The stroke stores a seed. |
| Apple Motion | Randomness has a written seed. |
| `feTurbulence` | A seed, with the generator's code printed in the specification |

### The word brush

| Meaning | Texts |
| --- | --- |
| A paint | Qt `QBrush` |
| A stored set of properties | InkML |
| Artwork drawn along a path | Illustrator, Figma and the SVG group's sketch |
| A tip with stamping rules | Wacom, Google Ink, MyPaint, GIMP and Android Ink |

Figma's `SCATTER` and Illustrator's scatter brush place copies along the path. Wacom's scattering is a random offset along the normal.

## The chapter against the sources

This part reads the [brush chapter](../../spec/brush-strokes.md) as it stood on 2026-12-11.

### Rule by rule

| Rule | Standing | What the sources say |
| --- | --- | --- |
| A brush belongs to one stroke, and the geometry is left alone. | Published | Drawing tools separate the route from the artwork, so redrawing the mark and changing its route are separate edits. OGC nests the line graphic in its `Stroke`. The SVG group's sketch sets a `brush` element as the stroke's paint. InkML, SVG markers, Wacom and Figma hold a brush by reference, and InkML leaves what it draws to the application. Every motion and interface tool read keeps the brush settings on the stroke. Inkscape and Skia put the effect on the geometry, which bends everything drawn from it. |
| The brush gives coverage and the stroke's paint gives color, laid once in the shape's coordinates. | Published | OGC separates a line graphic from a fill pattern. PDF's uncolored pattern, MapLibre's single-channel icons, GIMP's grayscale brushes and Infinite Canvas take a color from outside. SVG paints a stroke as its outline filled once, with the paint fixed to the page. Each of those formats also has artwork with its own color, which is an open item of the chapter. The SVG group's sketch differs: its brush is the paint. |
| Stretch maps the artwork box onto the piece, with its middle row on the contour. | Published | The skeletal stroke papers define the same box and the same map. Inkscape measures by arc length and offsets along the normal. SVG text on a path, CSS `stretch` and OGC's middle-row rule agree. SVG moves control points and leaves the curve to the renderer. The chapter defines the image of every inked point, which a second reader can be held to. |
| The route and the rule are stored, and no baked outline. | Published as a requirement | The SVG group's record calls a skeleton with a width more editable and more easily animated than a flattened path. Figma's file keeps baked stroke geometry beside its guide and its brush reference. The chapter stores the guide and the rule and no baked result, so an edit to the guide has one answer. |
| The kind is authored and never inferred. | Published | Illustrator, Figma, CSS and the game engines name the fit. Figma Draw shows the two kinds behaving differently under the same edit. The 2010 paper finds that each policy suits different artwork. The chapter takes Illustrator's art kind under its name in Figma's schema, `stretch`. The scatter kind waits in [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184). Illustrator's pattern kind, with its corner and end tiles, is open item 2. |
| The trim selects pieces and the artwork is refitted to each. | Chosen among published alternatives | Lottie alters curves before it styles them, which is the chapter's order. The 2010 paper calls refitting the stretching policy and gives its cost. Cavalry offers refitting and cropping as a choice. No text read applies a trim to artwork stretched along a line. [The three choices](#three-choices-among-published-alternatives) |
| Uncovering a finished mark is a mask. | Published | After Effects uncovers finished lettering through a trimmed matte. Cavalry's crop does the same for a gradient. |
| Coverage is the image of the ink, as a set. | Chosen among published alternatives | The 1993 paper names this plain map and its folds, and replaces it. Asente and Illustrator's option adjust it. No standard defines the image of a folded stretch. Google Ink's covered-once value and SVG's stroke filled once are the set rule. |
| A corner turns the artwork about the vertex. | Chosen among published alternatives | The 1993 paper defines miter, bevel and round joints for the picture. The chapter's turn is the round one on the outside of a corner. No standard states a corner rule. |
| A whole lap is one open piece whose two ends are not joined. Caps and joins have no effect. | No source speaks | OGC is silent on corners and ends, and no text read gives line artwork a cap. The chapter's cases carry both rules. |
| Artwork is a box and its ink. The one accepted file is an SVG file of filled paths. | Narrower than the sources | The SVG group's sketch kept to solid paths because bending pictures was judged too hard. No published text limits line artwork to outlines: OGC takes any image format or a named mark, CSS any image, Esri and Wacom pictures. Since 2026-12-11 the chapter defines artwork apart from its file, so the limit is on the accepted file type and not on what artwork is. |
| Withdrawn trial. `scatter` placed copies every `spacing`, a distance in local units from center to center. | Differs from brush formats | Skia's `advance` and MapLibre's spacing are absolute distances from one copy to the next. The stamp placement study measures along the polyline, so a vertex that does not turn the contour changes nothing. Figma's scatter brush study shows the gaps as part of the look, so the spacing is authored. The SVG Markers draft reads like the trial, with several markers to a pattern and gaps that can follow the length. OGC and Esri measure the empty gap. Brush formats count spacing in tip sizes: GIMP, MyPaint, Google Ink and After Effects. In the trial a copy scales with the stroke width and its spacing does not. |
| Withdrawn trial. `orient="auto"` faced a copy along the contour. | Published | Skia's translate and rotate styles are the two values of `orient`, and the SVG Markers draft faces a repeated marker the same way. The draft drops the bisector rule of vertex markers. |
| Withdrawn trial. Copies started at the start of each piece. | One published answer of two | Lottie trims before it styles, so a dash pattern under a trim starts where the trimmed curve starts. Apple Motion lets stamps anchor to the start or to both ends. |

The chapter uses the word brush as drawing tools do, for what shapes the mark, and keeps `paint` for the color. Copies on the vertices of a path are not a brush. The format writes them as [attached drawables](../../spec/attached-drawables.md), after SVG markers.

### Three choices among published alternatives

| Question | Published answers | The chapter's answer | Why it stays |
| --- | --- | --- | --- |
| The artwork at a corner | Miter, bevel and round joints. A separate corner tile. | The round joint: the artwork column turns about the vertex. | It is the limit of rounding the corner, so a corner radius can reach zero with no jump in the mark. It needs no parameter, where a miter needs a limit and a corner tile needs artwork made for it. |
| Artwork in a bend tighter than half the width | Keep the plain map and its fold. Compress or spread the inside of the bend. Adjust the skeleton first. | The plain map. The fold counts, and a place is covered once. | The image of a set has one answer in every reader and needs no parameter. The published corrections do not remove every fold, and the 1993 paper keeps the overlap where a path crosses itself. |
| Artwork on a line that is being drawn on | Refit it to the length that exists. Keep its scale and let it slide at the ends. Fit it to the whole line and uncover part. | Refit. Uncovering is written as a mask. | The issue's draft took the uncovering answer, and the format owner rejected it in review: a brush draws the stroke that is there. The cost is the published one, that the artwork deforms as the length changes. Keeping the scale belongs to a tiled kind, which is open. [How the draft changed](README.md#how-the-draft-changed) |

### What the sources define and the chapter does not

The last column says where the chapter's open list stands on each. Items 10 to 14 were added to that list from this table. [Outside this chapter](../../spec/brush-strokes.md#outside-this-chapter)

| What they define | Where | In the chapter |
| --- | --- | --- |
| An offset before the first copy. Keying it slides a pattern along the line. | OGC `InitialGap`, Esri `offsetAlongLine`, SVG `startOffset`, Skia `phase`, PDF's dash phase | Open item 10. |
| How whole copies meet the ends, and what a piece too short for one copy shows. | CSS `round` and `space`, the CSS draft for justified dashes, Esri's five ending rules, AutoCAD's alignment, Apple Motion's anchoring | Open item 11. Open item 2 names end tiles. |
| A copy that bends with the line. | OGC `GraphicStroke`, the morph style of Skia and Compose | Open item 2, as a tile. |
| A repeat pinned to each corner. | CSS `stroke-dash-corner`, the corner tiles of CSS border images and of Illustrator's pattern brush | Open item 2 names corner tiles. |
| Protected ends, as slices or anchors. | CSS `border-image-slice`, the anchors and reference points of the 1993 paper, Illustrator's guides | Open item 1. Slices are part of Level 2 as [protected ends](#protected-ends). |
| Artwork with its own color, and a tint over it. | OGC external graphics, PDF's colored patterns, GIMP's RGBA brushes, Esri's tint, Illustrator's colorization | Open item 4, and open item 13 for the tint. Alpha alone is part of Level 2 as [tonal artwork](#tonal-artwork). |
| A stored rule for a mark that crosses itself, once ink can be translucent. | Google Ink `self_overlap`, Apple Motion's build-up | At Level 2, for tonal artwork, the largest tone counts once. For translucent copies, open item 4. |
| A written seed and a fixed generator for anything random. | Esri, Wacom, Apple Motion, `feTurbulence` | Open item 12. Open item 5 names variation. |
| Width along the line, as data on the stroke. | The SVG group's variable width proposal, OpenUSD widths, Figma's variable-width points, the size at each point in ink formats, Esri's tapered effect, the width graphs and tapers of motion tools | Open item 3. Level 2 gives it a form on a brushed stroke. |
| A shaped tip swept along the line. | InkML's tip shape, Wacom's vector brush | Open item 14. |
| Other joints for the artwork at a corner. | The miter and bevel joints of the 1993 paper, Asente's adjustment, Illustrator's option | Decided. The record rejects them for Level 1. |

SVG and Lottie have no brushed stroke, so a converter bakes the mark into a filled path. [SVG interchange](../../spec/brush-strokes.md#svg-interchange)

### Tonal artwork

The [tonal proposal](../../spec/brush-strokes.md#tonal-artwork) of 2026-12-12 reads a picture by its alpha and lets the largest tone count where parts of the mark meet. These texts were read for it on that date.

| Text | Standing | What it defines |
| --- | --- | --- |
| PNG, third edition | W3C Recommendation, 2025 | A datastream begins with an eight-byte signature. Every PNG holds one static image, which a display without animation shows. Alpha is a channel of the image array, or a `tRNS` chunk gives it, and with neither every pixel is fully opaque. Zero is fully transparent and the largest sample value fully opaque. Colors are not multiplied by alpha, and alpha samples are a linear fraction of full opacity that gamma never touches. [Signature](https://www.w3.org/TR/png-3/#3PNGsignature) · [Static image](https://www.w3.org/TR/png-3/#x4-1-static-and-animated-images) · [Color spaces](https://www.w3.org/TR/png-3/#4Concepts.ColourSpaces) · [Alpha representation](https://www.w3.org/TR/png-3/#x6-2-alpha-representation) · [tRNS](https://www.w3.org/TR/png-3/#x11-3-1-1-trns-transparency) |
| CSS Masking 1, `mask-mode` | Candidate Recommendation Draft, 2021 | An image that masks is read either by its alpha or by its luminance. With `alpha` the image's alpha values are the mask values. [Mask mode](https://www.w3.org/TR/css-masking-1/#the-mask-mode) |

Read with the texts above, they settle three questions.

| Question | Published answers | The proposal |
| --- | --- | --- |
| Which channel says how much a picture marks | Alpha, as PNG defines it and an alpha mask reads it. Luminance, as a luminance mask reads it, where white shows. Darkness, as Illustrator's tints method recolors a drawing, where black takes the stroke color. The picture's own colors, with or without a tint, as in Esri and OGC. | Alpha. The two readings by lightness run opposite ways, and own colors are open item 4. |
| What a mark does where its parts meet | Accumulate opacity, or count once, as Google Ink's `self_overlap` stores. Fill the stroke's outline once, as SVG paints a stroke. | Count once at the largest tone. With opaque ink it is the chapter's existing rule. |
| Where the color comes from | The stroke's color poured through coverage, as PDF's uncolored pattern and GIMP's grayscale brushes do. A tint over the picture's colors, as in Esri and Illustrator. | The stroke's paint stack through the tones, as for opaque ink. |

### Width along a piece

The [width profile](../../spec/brush-strokes.md#width-along-a-piece) of 2026-12-12 varies the width of a brushed stroke along each piece. These texts were read for it on 2026-12-11 and 2026-12-12.

| Text | Standing | What it defines |
| --- | --- | --- |
| Variable width stroke | SVG working group wiki proposal, last edited 9 April 2014 | Names `stroke-profile-widths`, `stroke-profile-positions`, `stroke-profile-repeat` and a shorthand. Widths are percentages of the stroke width or lengths, with an optional second width for the other side. Positions are percentages of the path's length, lengths or the starts of segments. Widths without positions are spaced evenly, a position below the one before is raised to it, and a negative width becomes zero. After the last position the width stays at the last value. Interpolation, joins, caps and dashes are left open. [Proposal](https://www.w3.org/Graphics/SVG/WG/wiki/Proposals/Variable_width_stroke) |
| CSS Images 3, gradients | Candidate Recommendation Draft, 18 December 2023 | Color stops along a line. A stop without a position is spaced evenly between its neighbors, with the first at 0% and the last at 100%, and a position below an earlier one is raised to it. Before the first stop and after the last the line takes their colors, and between two stops colors are interpolated linearly. Stops at one position change the color there at once, from the first to the last. [Fixup](https://www.w3.org/TR/css-images-3/#color-stop-fixup) · [Coloring the gradient line](https://www.w3.org/TR/css-images-3/#coloring-gradient-line) |
| SVG 2, gradient stops | Candidate Recommendation, 2018 | An offset below an earlier one is raised to it, and where two stops share an offset the later one gives the color there. [Notes on gradient stops](https://www.w3.org/TR/SVG2/pservers.html#StopNotes) |

The border image row above adds one more answer: a width written as a plain number is a multiple of the border's width. Read together, the texts settle four questions.

| Question | Published answers | The proposal |
| --- | --- | --- |
| What a width is counted in | A percentage of the stroke width or a length, in the SVG proposal. A plain number as a multiple of the border width, in CSS border images. | A multiple of `stroke-width`, written as a plain number. Lengths are left out. |
| Where a position is | A percentage of the path's length, a length or the start of a segment, in the SVG proposal. A percentage of the gradient line. | A fraction of each piece, as a trim's values and the artwork's x are. |
| What lies between and beyond the positions | Linear between gradient stops, held beyond the first and the last, evenly spaced without positions, and a step where two share a position. The SVG proposal holds the last width and leaves interpolation open. | The gradient rules in full. |
| What a malformed list does | Positions raised and widths clamped, in CSS, in SVG gradients and in the SVG proposal. | Diagnosed. A reader that reports it today can take up the fixup later without changing a valid file. |

Two widths for the two sides, a repeating profile, positions by length or by segment, and a plain stroke of varying width stay open, with the proposal's own questions on joins, caps and dashes.

### Protected ends

[Protected ends](../../spec/brush-strokes.md#protected-ends), proposed on 2026-12-12, keep the head and the tail of brush artwork in proportion while its middle stretches. CSS border images were read for them on that date, with the skeletal strokes paper and Illustrator's art brush options above.

| Text | Standing | What it defines |
| --- | --- | --- |
| CSS Backgrounds and Borders 3, `border-image-slice` and `border-image-width` | Candidate Recommendation Draft, 11 March 2024 | Offsets measured in from each edge slice the image. A plain number is a pixel of a raster image or a coordinate of a vector image, a percentage is of the image's size, and a negative value is invalid. Slices may overlap, but where two opposite slices together reach across the image, the edges and the middle between them are empty. A border image width written as a plain number is a multiple of the border width. Where two opposite widths would overlap, all four are reduced by one factor until they no longer do. Each corner image is scaled to its region, along and across apart. [Slice](https://www.w3.org/TR/css-backgrounds-3/#border-image-slice) · [Width](https://www.w3.org/TR/css-backgrounds-3/#border-image-width) · [Drawing](https://www.w3.org/TR/css-backgrounds-3/#border-image-process) |

Read with the texts above, they settle four questions.

| Question | Published answers | The proposal |
| --- | --- | --- |
| How an end is named | Offsets into the picture in its own pixels or coordinates, or percentages of its size, in CSS. Two guides on the artwork, in Illustrator. Anchors on chosen features, and reference points that split the backbone, in the 1993 paper. | Offsets in the artwork's own units, as CSS slices. Percentages and anchors are left out. |
| How long an end lies on the mark | The border region's width, with the corner scaled to it along and across apart, in CSS. In proportion, in Illustrator and for an anchored feature in the 1993 paper. | In proportion at the stroke width. |
| What a mark too short for its ends does | All four border widths reduced by one factor, in CSS. | Both ends reduced by one factor. |
| What slices that meet leave | Empty edges and an empty middle, in CSS. | Diagnosed. A reader that reports it today can draw an empty middle later without changing a valid file. |

Anchors inside the artwork, ends given as percentages and ends with a length of their own stay open.

### Closing a loop

[Closing a loop](../../spec/brush-strokes.md#closing-a-loop), proposed on 2026-12-12, lets a brushed trim of more than one lap run on past its start. Three trim definitions were read for it on that date.

| Text | Standing | What it defines |
| --- | --- | --- |
| GSAP, `MotionPathPlugin.sliceRawPath()` | Library documentation | Start and end are fractions of the path's length, each any positive or negative number. An end of 1.5 goes on past the end and loops back to the halfway point. An end before the start runs backwards. [sliceRawPath](https://gsap.com/docs/v3/Plugins/MotionPathPlugin/static.sliceRawPath()) |
| Lottie specification 1.0.1, Trim Path | Lottie Animation Community | Start and end are percentages, divided by 100 and clamped to 0 to 1 before the path is cut, so a trim keeps the whole path at most. The offset is wrapped into one lap. A start equal to the end draws nothing. [Trim Path](https://lottie.github.io/lottie-spec/latest/specs/shapes/#trim-path) |
| Rive, trim path | Editor documentation | Start and end as a percentage of the path's length, and an offset that moves the kept part along the path. A span longer than the path is not stated. [Trim and dash](https://rive.app/docs/editor/manipulating-shapes/trim-path) |

Read with the chapter on stroke trimming, they settle one question.

| Question | Published answers | The proposal |
| --- | --- | --- |
| What a span of more than one lap keeps | The whole path once, in Lottie, whose positions are clamped. A slice that runs on past the end and back over the start, in GSAP. Nothing stated, in Rive. | On a brushed stroke, one piece that runs on past its start, as GSAP slices. A plain stroke paints its band once, as stroke trimming and Lottie do. |

A starting offset, open item 10, stays open. The fractional part of `start` already says where a lap begins.

### Drawn on one frame

The five ways these texts place artwork were also drawn on one frame of the private film study with one chalk picture: stretched, repeated, as copies at a fixed step, as paint on the stroke's area, and as a plain line with a tip and a width. By eye the stretched and the repeated picture read as the film's chalk. Paint on the area breaks into bars wherever the line leaves the horizontal. Copies at a fixed step read heavier and scalloped. [What stayed private](README.md#what-stayed-private)

### Five passages in motion

On 2026-12-11 five passages of brush-heavy animation, a few seconds each from four more films by the studio of the reference film, were mirrored privately in motion, each passage on its own. For each, every visual element was sorted by the tool a designer would choose for it, built with the matching construct in the format as it stood, and judged by eye beside the film, in stills, zooms and consecutive frames. Nothing from the films is in the repository. [What stayed private](README.md#what-stayed-private)

| What the passages show | The tool a designer would choose | In the format on that date |
| --- | --- | --- |
| A bar of ink, a sun painted round its center, outlines, a ring, wedges | A brush stroke along a path | A trim writes each mark on, with its own dry end at every step. The ink is flat. |
| Washes, rays of streaks, blocks of dry brush | A shape that holds a texture picture | Picture paint and masks. |
| The dry edge of a shape, a fringe, a soft taped edge | A rough edge on the shape | No tool. A stand-in takes three elements for each shape. |
| Paint strokes that keep their exact shape while they turn and grow | Paintings, moved | A picture on a turning, growing group. |
| A spiral and a figure redrawn at every pose | Painting each frame | An outline keyed a pose at a time, or footage. |
| Boil: drawings held for two to five frames, each a little different | A hold on a step, and variation at each step | No tool. Each step is keyed by hand: in one passage 678 keys became 1,262. |
| A wheel, a fan, a zoom | Keyed parts | Keys. Nothing is reused: in one passage 177 keys became 715. |

What the passages say about the format:

- **The stretch rules held.** No rule changed in any passage. Writing a mark on gives each step a whole mark with its own dry end. A ring closes into a disc as its width passes its radius, by the fold rule, and a stroke that laps itself counts once.
- **The surface did not.** Opaque ink is flat and crisp where the films have thin paint, dry grays and soft edges. In three of the five passages it came first among what was missing.
- **Needs, by how many passages had them.** A clock that holds a group on a step: five of five. A seed, for a mark or a value that varies at each step: five of five. A rough or dry edge on a shape: four. Width along a stroke and ends that keep their shape, including where a loop closes: four. One moving shape or value used in several places: four. Placing a texture inside a shape, and the levels of a finished picture: one each.
- **Rightly outside.** Paintings, painted figures, photographs of paper and scanned swatches come in as pictures or footage, and the format only has to move them.

Tone, width, ends and the closing loop were then proposed on 2026-12-12 and ratified for Level 2 the same day, as [tonal artwork](#tonal-artwork), a [width profile](#width-along-a-piece), [protected ends](#protected-ends) and [closing a loop](#closing-a-loop). The seed is open item 12. The other needs lie outside the brush and are listed with the format's open work. [TODO](../../TODO.md)

### Three passages rebuilt

On 2026-12-12 three of the five passages were built again privately with the four proposals: a bar of ink that grows in steps, a sun painted round its center that closes into a disc, and a swirl of 65 brushed strokes. Each rebuild left the rest of its first mirror as it was, and each was judged by eye beside the film and the first mirror, in stills, zooms and consecutive frames. Nothing from the films is in the repository. [What stayed private](README.md#what-stayed-private)

| Proposal | What it fixed | In |
| --- | --- | --- |
| Tonal artwork | Thin paint, dry haze, see-through teeth and bristle tracks, where the first mirrors had flat ink and hard cut-outs | All three |
| Width profile | Crescents that swell out of thin heads and taper to points, and a hole that sits off center and turns oval | The swirl and the sun |
| Protected ends | Heads, forks and dry ends that keep their size while a mark grows | All three |
| Closing a loop | A tail that lies over the head, and later passes that cover a dry stretch and the head, as the film's repainting does | The sun |

The sun became one brushed stroke on one ellipse, where its first mirror uncovered a picture with a brushed mask. No rule changed.

What the rebuilds did not reach:

- **Open items they confirm.** Color inside one stroke, from streaks of another shade to the warm edge of thin ink: item 4. Grain that keeps its scale while a mark grows or widens: item 2. A stroke that swells on one side and keeps its inner edge on a circle: item 3.
- **An end that fits its pull.** A bar that grows in steps is painted afresh at each one, so its short pulls end in short teeth and its long ones dry out into long combs. A protected end keeps one end at every length, so a short pull takes a long pull's comb, and in motion the dark body draws back where the film's moves on. Artwork that changes at each step, item 9, would answer it with a painting a step, and today each extra painting is another copy of the stroke. An end that changes with the length of the pull would answer it with one painting, and has no item.
- **A mark laid at its own length and uncovered.** The artwork and the profile are fitted to the piece, so a growing mark is squeezed while it is short and refitted at every step. Its grain turns to slivers, its swell is a whole thin lens at every length, and its features slide along it. In the films a growing mark shows the part painted so far: grain at its own scale, a swell where the brush laid it, and a front that leads. In the sun, holding the painted part still took a `slice` key at every step, each worked out from the length of the piece. The function is artwork and width laid along the contour at their own length from the head and uncovered by the trim, with a protected front at the growing end. All three rebuilds ran into it, and it has no item. Repeated artwork, item 2, would answer the grain, and positions by distance, under item 3, the swell. Uncovering is written as a mask today. The rebuilds kept each mark one stroke and did not try a mask with the new artwork.
- **A swell that changes while it is painted.** Some strokes widen more than their route grows. The profile's lists take held keys, so a swell keeps one shape until it jumps to another, and a keyed `stroke-width` scales the whole swell at once. Widths along the piece that change smoothly over time would follow them, and have no item.
- **Passes that keep their dry edges.** The film repaints the sun at each step, and its last pass is dry where it reaches inside the earlier hole. The passes of a closing loop are one mark, and where they overlap the largest tone counts, so a dry pass over an earlier solid one stays solid and the closing disc goes flat. Artwork that changes at each step, item 9, would answer it, or a pass whose inner edge moves in while its outer edge holds, which is two widths for the two sides under item 3. A picture inside the closed disc answers it today.

The three functions with no item are listed with the format's open work. [TODO](../../TODO.md)

## Conclusion

**The stretch brush stands on published ground.** Its box and its map are the skeletal stroke model of 1993, OGC's line graphic with its middle-row rule, SVG's stretched text on a path and the initial fit of a CSS border image. Paint standards paint areas, so a brush cannot be written as a paint. Nothing a standard defines contradicts a stretch rule. The model was tested on the references and does not come from them.

**No standard has gone where the chapter goes.** The W3C resolved and sketched and specified nothing. The chapter's own cases therefore carry the rules no source speaks to: a fold that counts once, a lap whose ends are not joined, and artwork refitted under a trim.

**Three rules are choices.** The corner, the fold and the refit each have a published alternative. Each chosen rule gives one answer in every reader without a parameter.

**The stamp trial did not stand on published ground.** Brush formats count spacing in tip sizes and store a seed, and the texts that place copies along a line state an offset and a rule for the ends. The trial had an absolute spacing and none of the other three. It was withdrawn on 2026-12-13 to [gridaco/nothing#184](https://github.com/gridaco/nothing/issues/184).

**Artwork limited to an SVG file is a limit of Level 1.** Every standard that names line artwork takes a picture. The chapter's rules read a box and its ink and no file, so a picture needs a reading rule and no change to them. Level 2 gives that rule for a PNG image, and says where partial tones meet, which the opaque rule settles only at 0 and 1.

**A width profile has a published spelling and no standard.** The SVG working group named its attributes in 2014 and left its interpolation, joins and caps open. The width profile of 2026-12-12 takes those names and the stop rules that CSS and SVG gradients publish, and leaves the open questions where a brushed stroke does not meet them.

**Protected ends have a published form.** CSS border images slice a picture by offsets in its own units and shrink opposite widths by one factor where they would overlap, and the 1993 paper and Illustrator keep the ends of a stretched picture in proportion. The protected ends of Level 2 take those answers for the two ends of a brush mark.

**A loop that closes has one published form.** GSAP slices a path on past its end and back over its start, where Lottie clamps a trim to the path. Level 2 reads a brushed trim as GSAP does, so a ring closes with one trim, and keeps the clamped reading for plain strokes.

**In animation the brush holds as a gesture.** Five passages mirrored in motion needed no change to a stretch rule. They needed tone, width and ends in the artwork, which are now Level 2, and a stepped clock, a seed, a rough edge and reuse, which lie outside the stretch rules. Three of them, rebuilt with the proposals, gained what each proposal is for. All three then met the refit, the third of the choices above: a short or growing mark in the films keeps its grain at its own scale, where refitted artwork is squeezed.

## Limits

- **Judged in stills.** The five passages in motion and the three rebuilds were judged in stills, zooms and consecutive frames. Judging them in playback is left to the format owner.
- **Read in part.** The 1994 skeletal stroke paper and Asente's paper were read in abstract. The first two pages of the 2010 line stylization paper were read. Every other text was read at the linked section.
- **Named and not read.** A first pass named these, and nothing above rests on them: the brushes of WPF and Direct2D, curve widths in RenderMan, line styles in glTF, Krita's brush tips and presets, GIMP's image pipe and parametric brush formats, the behaviors and noise of Google Ink brushes, the `marker-segment` property of the SVG Markers draft, the minutes of the 2013 SVG meeting, and the SVG 1.2 vector effects draft.
- **Tools are described from their documentation.** No mark in this study was made in the tools themselves.
- **Drafts move.** The working drafts and wiki pages can change or disappear. Each standing above was true on the reading date.
- **One page was missing.** The stamp tutorial's page on spacing in proportion to the tip was not published and is not used.
