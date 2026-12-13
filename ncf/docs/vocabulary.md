# .nothing draft vocabulary

Generated from the [shared inventory](../spec/vocabulary.tsv), [general rig drafts](../spec/rig-draft-vocabulary.tsv) and [painted rig drafts](../tools/ncf-preview/src/draft-vocabulary.tsv). Each row gives the owning element and its local spellings. For a value such as a color, number, path, or resource reference, the Meaning column describes the value grammar. The [specifications](../spec/README.md) define cardinality, defaults, and evaluation.

Rows marked Draft describe [character and rig proposals](../spec/README.md) outside Level 1 and Level 2. The standalone preview reads both sets of drafts. The general [spring](../spec/springs.md) rows describe bone chains. [Physics](../spec/physics.md) also allows a spring with morph outputs and input children.

Spatial trial rows list candidate spellings accepted by the runnable perspective subset. [Scene camera RFC](../rfcs/spatial-cameras.md) · [Focus trial](../conformance/README.md#perspective-focus-pull)

Brush rows that begin Level 2 add to Level 1. The other brush rows are Level 1. [Brush strokes](../spec/brush-strokes.md) · [Level 2](../spec/README.md#level-2)

## Elements

| Owner | Spelling | Named values | Meaning |
| --- | --- | --- | --- |
| document | `scene` |  | Document root with a canvas and, for a timed scene, an authored frame rate. |
| `scene` | `camera` |  | A named view of the scene's artwork. |
| `scene` | `plane` |  | Spatial trial. A transformed 2D paint scope in a perspective scene. |
| `scene`, `plane`, `group`, `sequence`, `shape`, `boolean`, `mask` | `shape` |  | Editable drawable with one geometry. |
| `scene`, `plane`, `group`, `sequence`, `shape` | `group` |  | Ordered drawables with a shared spatial transform and the enclosing clock. |
| `shape` | `text` |  | Glyph geometry from editable horizontal text. |
| `text`, `span` | `span` |  | An authored text range with optional local styling and held copy. |
| `shape` | `rect` |  | Rectangle with a local box sized by width and height. |
| `shape` | `circle` |  | Circle with a local box sized by its diameter. |
| `shape` | `ellipse` |  | Ellipse with a local box sized by its horizontal and vertical diameters. |
| `shape` | `line` |  | Straight segment between two endpoints. |
| `shape` | `polyline` |  | Open chain of line segments. |
| `shape` | `polygon` |  | Closed chain of line segments. |
| `shape` | `path` |  | Contour described by path commands. |
| `shape` | `boolean` |  | Combine ordered operand shapes into a region. Text contributes its laid-out glyph ink. |
| `shape`, `span` | `fill` |  | Paint the interior. |
| `shape` | `stroke` |  | Paint a band along the contour. Repeat for independent widths. |
| `stroke` | `trim` |  | Select a distance interval on the contour for this stroke. |
| `stroke` | `brush` |  | Draw this stroke with artwork laid along each piece of contour it keeps. Level 1 reads the artwork as opaque ink. Level 2 also reads tonal ink from a PNG image. |
| `fill`, `stroke` | `paint` |  | One layer in the owner's bottom-to-top paint stack. |
| `paint` | `solid` |  | Solid color paint. |
| `paint` | `image` |  | Image paint from a referenced asset, including still SVG artwork. |
| `paint` | `gradient` |  | Gradient paint with ordered stops. |
| `gradient` | `stop` |  | Color at a position on the ramp. |
| `shape`, `group`, `sequence` | `filter` |  | Ordered source-image operations applied to the assembled drawable. |
| `shape`, `group`, `sequence` | `backdrop-filter` |  | Blur the accumulated picture through this drawable at its paint position. |
| `filter`, `backdrop-filter` | `blur` |  | Isotropic Gaussian blur of the previous image. |
| `filter` | `drop-shadow` |  | Composite the previous image over a tinted, offset blur of its alpha. |
| `filter` | `inner-shadow` |  | Tint the previous image inside its alpha silhouette, preserving alpha. |
| `shape` | `box-shadow` |  | Independent outer or inset shadow of the rectangle geometry. |
| `shape`, `group`, `sequence` | `mask` |  | Apply coverage from one source shape. |
| `scene`, `plane`, `group`, `sequence`, `shape` | `sequence` |  | Place referenced media, a scene, or inline content in time. |
| property owner | `animate` |  | Key one animatable property on the enclosing element. |
| `animate` | `key` |  | Assign a typed value at a frame or exact time. |
| `path`, `polyline`, `polygon` | `skin` |  | Draft. Move the contour's points with weighted bone groups. At most one per geometry. Static. |
| `group` | `morph` |  | Draft. A named weight that blends the morph targets naming it. Takes no drawing slot. |
| `shape`, `group`, `sequence`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`, `stroke`, `trim`, `gradient`, `stop`, `blur`, `drop-shadow`, `inner-shadow`, `box-shadow`, `text`, `span` | `morph-target` |  | Draft. Absolute values that the parent's continuous properties reach at a morph's weight. Static, with no children. |
| `morph` | `drive` |  | Draft. Drives the morph's weight from the angle between two groups or from another morph's weight, through a clamped curve. At most one drive or combine per morph. Static, with no children. |
| `morph` | `combine` |  | Draft. Gives the morph the product or minimum of other morphs' weights. At most one drive or combine per morph. Static, with no children. |
| `scene`, `group`, `sequence` | `ik` |  | Draft. Turns two groups so the end of the second reaches a target group's pivot. A direct child of the first bone's parent. Takes no drawing slot. Its only children are tracks on mix. |
| `scene`, `group`, `sequence` | `spring` |  | Draft. Makes a chain of groups lag the motion that carries them. A direct child of the first bone's parent. Takes no drawing slot. Static, with no children. |
| `scene`, `group`, `sequence`, `warp` | `mesh` |  | Draft. A painted image bent by its points: textured triangles whose rest points are the texture coordinates. |
| `mask` | `mesh` |  | Draft. A mesh as a mask source. |
| `scene`, `group`, `sequence`, `warp` | `warp` |  | Draft. A lattice that bends the vertices of its descendant meshes. |
| `warp` | `group` |  | Draft. A group inside a warp; its transform applies before the warp. |
| `mesh`, `warp` | `morph-target` |  | Draft. Absolute points the mesh or warp reaches at a morph's weight. |
| `mesh` | `skin` |  | Draft. Moves the mesh's points with weighted bones. |
| `group` | `pose` |  | Draft. Parts that take turns showing, selected by a keyed weight, fading over time. |
| `shape`, `group`, `mesh` | `clip` |  | Draft. Shows the drawable only where the named meshes have paint, each where it is at this sample. |
| `spring` | `input` |  | Draft. A keyed weight that moves and turns the first link of a spring that writes morphs. |

## Attributes

| Owner | Spelling | Named values | Meaning |
| --- | --- | --- | --- |
| `scene` | `width`, `height` |  | Positive finite canvas dimensions supplied together. Omit both to use the caller's viewport. |
| `scene` | `background` |  | Solid viewport background as #RRGGBBAA. Defaults to transparent black. |
| `scene` | `frame-rate` |  | Positive integer or rational frames per second. |
| `scene` | `camera` |  | ID of the base camera. Mandatory when the scene declares cameras. |
| `scene` | `meters-per-unit` |  | Spatial trial. Positive static scale in meters per scene unit, default 0.001. |
| `camera` | `id` |  | Unique, case-sensitive ID among this scene's cameras. |
| `camera` | `projection` | `2d`, `perspective` | Spatial trial. Static type of view. Defaults to 2d. |
| `camera` | `center-x`, `center-y` |  | Scene point framed at viewport center. Missing axes default to the corresponding viewport center coordinate. |
| `camera` | `zoom` |  | Positive factor, default one. Larger values enlarge artwork in the viewport. |
| `camera` | `roll` |  | Clockwise camera angle in degrees, default zero. |
| `camera` | `position-x`, `position-y`, `position-z` |  | Spatial trial. Perspective optical center in scene units. |
| `camera`, `plane` | `rotate-x`, `rotate-y` |  | Spatial trial. Signed orientation angles in degrees, default zero. |
| `camera` | `clip-near`, `clip-far` |  | Spatial trial. Positive perspective axial clip limits in scene units. |
| `camera` | `focal-length-mm`, `sensor-width-mm` |  | Spatial trial. Positive perspective focal length and active sensor width in millimeters. |
| `camera` | `f-stop` |  | Spatial trial. Nonnegative f-number. Zero selects pinhole rendering. Zero-to-positive and positive-to-zero segments use hold. |
| `camera` | `focus-distance` |  | Spatial trial. Positive axial focus distance in scene units. |
| `shape`, `group`, `sequence` | `u` |  | Share of host bounds on the horizontal axis. An omitted axis stays at the parent origin. |
| `shape`, `group`, `sequence` | `v` |  | Share of host bounds on the vertical axis. An omitted axis stays at the parent origin. |
| `shape`, `group`, `sequence` | `along` |  | Share of directed contour length. Closed contours wrap across laps. |
| `shape`, `group`, `sequence` | `vertex` |  | Authored vertex index from zero. A fraction measures distance along the following segment. |
| `shape`, `group`, `sequence` | `orient` | `none`, `auto` | Contour facing for along or vertex. Defaults to none. Changes with held keys. |
| `shape`, `group`, `sequence`, `plane` | `translate-x`, `translate-y` |  | Horizontal and vertical translation in parent coordinates. Each defaults to zero. |
| `plane` | `translate-z` |  | Spatial trial. Depth-axis translation, default zero. |
| `shape`, `group`, `sequence` | `opacity` |  | Opacity of the composited picture, from zero to one. |
| `shape`, `group`, `sequence` | `pivot-x`, `pivot-y` |  | Center of scaling, skew and rotation in local units, default zero per axis. |
| `shape`, `group`, `sequence` | `scale-x`, `scale-y` |  | Local-axis scale factor, default one per axis. |
| `shape`, `group`, `sequence` | `skew-x` |  | Horizontal shear in degrees after local scale, strictly between -90 and 90. Defaults to zero. |
| `shape`, `group`, `sequence`, `plane` | `rotate` |  | Rotation in degrees, clockwise in default scene coordinates. |
| `text` | `x`, `y` |  | Horizontal anchor and alphabetic baseline of the first line, default zero per axis. |
| `text`, `span` | `font-family` |  | One requested family name resolved by the host. |
| `text`, `span` | `font-size` |  | Positive font size in local units. |
| `text`, `span` | `font-weight` |  | Exact integer weight from 1 to 1000. |
| `text` | `text-anchor` | `start`, `middle`, `end` | Align each line relative to x and the base direction. |
| `text` | `direction` | `ltr`, `rtl` | Paragraph base direction. |
| `text` | `inline-size` |  | Positive available width for line wrapping in local units. |
| `text` | `line-height` |  | Positive baseline step in local units. |
| `trim` | `start`, `end` |  | Required positions in total drawn local path lengths. Open and compound paths use [0, 1]. A single closed contour accepts unwrapped laps. |
| `rect`, `circle`, `ellipse` | `anchor-u`, `anchor-v` |  | Independently animatable signed finite fractions of the geometry's unpainted width and height. Each omitted axis defaults to 0.5 (center) on all three geometries. Fractions outside [0, 1] extrapolate. |
| `rect`, `circle`, `ellipse` | `offset-x`, `offset-y` |  | Independently animatable signed finite coordinates of the selected anchor in drawable-local units. Each axis defaults to zero. |
| `rect` | `width`, `height` |  | Rectangle dimensions in local units. |
| `rect` | `corner-radius` |  | Shared nonnegative circular radius in local units, default zero. |
| `rect` | `corner-top-left-radius`, `corner-top-right-radius`, `corner-bottom-right-radius`, `corner-bottom-left-radius` |  | Nonnegative radius of this local corner. Defaults to the sampled shared radius. |
| `gradient` | `cx`, `cy` |  | Gradient center coordinates. |
| `circle`, `gradient` | `r` |  | Circle or radial gradient radius. |
| `ellipse`, `gradient` | `rx`, `ry` |  | Ellipse or diamond gradient radii. |
| `line`, `gradient` | `x1`, `y1`, `x2`, `y2` |  | Endpoints of a line or linear gradient. |
| `polyline`, `polygon` | `points` |  | Ordered coordinate pairs. |
| `path` | `fill-rule` | `nonzero`, `evenodd` | Winding rule for the path interior. Defaults to nonzero. Held keys. |
| `path` | `d` |  | SVG 2 XML path data, including absolute and relative commands, implicit repetitions, and elliptical arcs. |
| `boolean` | `type` | `union`, `intersection`, `subtraction`, `exclusion` | Operation on operand regions in document order. |
| `stroke` | `stroke-width` |  | Width of this stroke in local units. |
| `stroke` | `stroke-align` | `center`, `inside`, `outside` | Placement relative to a closed contour. Open contours use center. |
| `stroke` | `stroke-linecap` | `butt`, `round`, `square` | Shape of the stroke at an open endpoint. |
| `stroke` | `stroke-linejoin` | `miter`, `round`, `bevel` | Shape of a join between segments. |
| `stroke` | `stroke-miterlimit` |  | Miter limit, default 4. |
| `stroke` | `stroke-profile-widths` |  | Level 2. Widths along each piece of a brushed stroke, as multiples of stroke-width. Held keys. |
| `stroke` | `stroke-profile-positions` |  | Level 2. The fraction of each piece at each profile width, from 0 to 1 in order. Held keys. |
| `brush` | `type` | `stretch` | Fit one copy of the artwork to each piece. Held keys. |
| `brush` | `slice` |  | Level 2. Lengths of artwork at its start and its end, in artwork units, that keep their proportions while the middle stretches. One value slices both ends. Held keys. |
| `shape`, `group` | `blend-mode` | `normal`, `multiply`, `screen`, `pass-through` | Blend the assembled image or paint into the enclosing scope. Defaults to normal on shape and pass-through on group. Held keys. |
| `sequence` | `blend-mode` | `normal`, `multiply`, `screen` | Blend the sampled picture into the enclosing scope. Defaults to normal. Held keys. |
| `paint` | `blend-mode` | `normal`, `multiply`, `screen` | How the paint blends with its destination. |
| `blur`, `drop-shadow`, `inner-shadow`, `box-shadow` | `sigma` |  | Nonnegative Gaussian standard deviation in local units, default zero. |
| `drop-shadow`, `inner-shadow`, `box-shadow` | `dx`, `dy` |  | Signed local shadow offsets, default zero per axis. |
| `box-shadow` | `inset` | `false`, `true` | Paint inside the rectangle above its fill and below its strokes. Default false. |
| `box-shadow` | `spread` |  | Signed local spread, default zero. Positive grows an outer caster or shrinks an inset opening. |
| `solid`, `drop-shadow`, `inner-shadow`, `box-shadow` | `color` |  | Eight-digit hexadecimal RGBA. |
| `image`, `sequence`, `brush` | `href` |  | Source reference relative to the declaring file. |
| `image` | `preserveAspectRatio` |  | The specimen uses xMidYMid slice to center and cover. |
| `gradient` | `type` | `linear`, `radial`, `sweep`, `diamond` | How the ramp maps onto the shape. |
| `gradient` | `gradientUnits` | `userSpaceOnUse` | Local coordinates for linear and radial gradients in the draft. |
| `stop` | `offset` |  | Position on the ramp, from zero to one. |
| `stop` | `stop-color` |  | Eight-digit hexadecimal RGBA at this stop. |
| `mask` | `type` | `geometry`, `alpha`, `luminance` | How the source shape supplies coverage. |
| `sequence` | `begin`, `dur` |  | Placement start and positive duration, each in integer frames (f) at the enclosing scene rate or exact seconds (s). |
| `sequence` | `source-start` |  | Source in-point in exact seconds (s). |
| `sequence` | `gain` |  | Linear audio amplitude multiplier, default 1. |
| `animate` | `attributeName` |  | Name of the property on the parent element. |
| `animate` | `fill` | `remove`, `freeze` | Release the property or retain the final value. Default remove. |
| `animate` | `repeatCount` |  | Positive iteration count, default 1. |
| `key` | `frame` |  | Integer frame index on the owning timeline. |
| `key` | `time` |  | Exact time in seconds as an alternative key address. |
| `key` | `value` |  | Value in the target property's grammar. |
| `key` | `ease` | `hold`, `linear`, `spline` | Interpolation of the outgoing segment. |
| `key` | `keySplines` |  | Four cubic Bézier controls for spline easing. |
| `group` | `id` |  | Draft. Optional case-sensitive ID, unique among the groups, cameras, morphs and meshes of the document. Skins, drives, IK chains and springs name groups by it. Static. |
| `skin` | `bones` |  | Draft. Required group IDs separated by whitespace, each listed once. Their order gives the weight columns. Static. |
| `skin` | `weights` |  | Draft. Dense rows of finite nonnegative numbers: one row per contour point, control points included, one column per bone. Each row sums to 1 within 0.001. Optional with one bone. Static. |
| `morph` | `id` |  | Draft. Required case-sensitive ID, unique among the groups, cameras, morphs and meshes of the document. Static. |
| `morph` | `weight` |  | Draft. Finite blend weight, default 0. Keyable. Not clamped. Absent on a morph with a drive or combine. |
| `morph-target` | `morph` |  | Draft. Required ID of a morph declared by the parent group or an enclosing group, within the same sequence content. |
| `morph-target` | `at` |  | Draft. Weight at which the values apply, greater than 0 and at most 1. Default 1. Static. |
| `drive` | `from`, `to` |  | Draft. Group IDs of the same timeline, outside every shape and with no locator. The input is the angle from from's world x axis to to's, wrapped into (-180, 180]. Static. |
| `drive` | `angle` |  | Draft. Two or more input angles in [-180, 180], strictly increasing, paired with weight. Static. |
| `drive` | `morph` |  | Draft. ID of a morph whose resolved weight is the input, found from the drive's morph's group outward. Static. |
| `drive` | `weight-at` |  | Draft. Two or more finite input weights, strictly increasing, paired with weight. Static. |
| `drive` | `weight` |  | Draft. Required output weights, one per input value. The curve is linear between them and clamps beyond both ends. Static. |
| `combine` | `morphs` |  | Draft. Required IDs of two or more morphs whose resolved weights combine. An ID may repeat. Static. |
| `combine` | `by` | `product`, `min` | Draft. Required. Multiply the weights or take the smallest, unclamped. Static. |
| `ik` | `bones` |  | Draft. Required IDs of exactly two groups: the first bone and its direct child group. Static. |
| `ik` | `tip-x`, `tip-y` |  | Draft. Required finite end of the chain in the second bone's local coordinates. Static. |
| `ik` | `target` |  | Draft. Required ID of a group whose pivot is the goal, outside both bones of the chain. Static. |
| `ik` | `bend` | `cw`, `ccw` | Draft. Required side of the line from the first bone's pivot to the goal that the joint takes, on screen with y down. Static. |
| `ik` | `mix` |  | Draft. Share of the solved turn in [0, 1], default 1, taken the shorter way from each bone's keyed rotate. Keyable. Clamped when sampled. |
| `spring` | `bones` |  | Draft. Required IDs of one or more groups, each listed once, outermost first. Each later bone is a direct child group of the one before. Static. |
| `spring` | `frequency` |  | Draft. Required natural frequency in hertz, one value or one per bone, each greater than 0 and below 120/π. Static. |
| `spring` | `damping` |  | Draft. Required damping ratio, one value or one per bone, each greater than 0. Each frequency and damping pair must meet the spring stability limit. Static. |
| `spring` | `reach` |  | Draft. Required distance from each pivot to its swinging mass in the timeline's root units, one value or one per bone, each greater than 0. Static. |
| `spring` | `resets` |  | Draft. Optional strictly increasing instants, each a frame count with f or seconds with s, where the spring starts again settled. Static. |
| `mesh` | `href` |  | Draft. Local PNG painted on the mesh. Static. |
| `mesh` | `x`, `y` |  | Draft. Where the image's origin sits in the parent space. Default zero. |
| `mesh` | `points` |  | Draft. Rest points in the image's pixels, x,y pairs; the rest point is the texture coordinate. |
| `mesh` | `triangles` |  | Draft. Point indices, three per triangle, drawn in list order. Static. |
| `mesh` | `opacity` |  | Draft. Opacity of the mesh. |
| `mesh` | `blend-mode` | `normal`, `multiply`, `screen` | Draft. Blend of the mesh into the enclosing scope. |
| `warp` | `x`, `y`, `width`, `height` |  | Draft. The lattice's rest rectangle in the parent space. Static. |
| `warp` | `columns`, `rows` |  | Draft. Cells across and down, each from 1 through 64. Static. |
| `warp` | `points` |  | Draft. (columns+1)×(rows+1) control points in the parent space, row-major, x,y pairs. Defaults to a regular grid. |
| `shape`, `group`, `sequence`, `mesh` | `order` |  | Draft. Draw order among the members of the enclosing scope; higher paints later, ties in document order. Keyable, and settable by targets. |
| `pose` | `morph` |  | Draft. The keyed morph whose weight, rounded half up, selects the part to show. |
| `pose` | `parts` |  | Draft. Two or more parts separated by whitespace, each one or more group IDs joined by commas. |
| `pose` | `fade` |  | Draft. How long a part takes to fade in, as a frame count with f or seconds with s. Defaults to 0.5s. Static. |
| `mesh` | `id` |  | Draft. Names the mesh for clips, in the ID space of groups, cameras and morphs. Static. |
| `clip` | `by` |  | Draft. One or more mesh IDs separated by whitespace. Static. |
| `clip` | `invert` | `true`, `false` | Draft. Shows the drawable only where the meshes have no paint. Defaults to false. Static. |
| `morph` | `min`, `max` |  | Draft. Makes a keyed morph a parameter: its weight, keyed or set by a host, is clamped to this range. Static. |
| `spring` | `morphs` |  | Draft. Morph IDs the spring writes, one per link of a virtual chain, instead of turning bones. |
| `spring` | `scale` |  | Draft. What multiplies each link's swing: the bone's added rotate, or the output morph's weight per degree. One value, or one per link. Defaults to 1. |
| `input` | `morph` |  | Draft. The keyed morph whose weight is read. |
| `input` | `x`, `y` |  | Draft. How far one unit of weight moves the first link's pivot, in the timeline's root. Default 0. |
| `input` | `angle` |  | Draft. How far one unit of weight turns the first link, in degrees. Default 0. |

## Animation targets with no XML attribute

| Owner | Spelling | Named values | Meaning |
| --- | --- | --- | --- |
| `text`, `span` | `value` |  | Held replacement of literal character data on a text or span without child spans. Only legal as an animation target. |
