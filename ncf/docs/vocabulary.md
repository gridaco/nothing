# .nothing vocabulary

Generated from the [shared inventory](../spec/vocabulary.tsv). Each row gives the owning element and its local spellings. For a value such as a color, number, path, or resource reference, the Meaning column describes the value grammar. The [specifications](../spec/README.md) define cardinality, defaults, and evaluation.

A rig element, a group ID or a track on `order` activates the rig vocabulary in that document. A `performance` on a placement leaves the enclosing document's profile unchanged. Without rig syntax a bare `order` remains [host metadata](../spec/README.md#rig-syntax-and-host-attributes).

The [performance](../spec/performances.md) fields `inputs`, `rate`, `fade-in`, `fade-out`, `axis` and `action` stay opaque on older owners even in a rig. On `animate`, `action` becomes a reference only when the scene declares an action. Namespaced attributes always remain metadata.

A [shader](../spec/filters.md#shaders) and a `filter` on a camera belong to Level 2 and are provisional. The control's `name` stays opaque on every other element.

Spatial trial rows list candidate spellings accepted by the runnable perspective subset. [Scene camera RFC](../rfcs/spatial-cameras.md) · [Focus trial](../conformance/README.md#perspective-focus-pull)

A Level 1 brush stretches opaque artwork to fit each trimmed piece. Level 2 adds tonal artwork, width profiles, protected ends, closing loops, progressive reveal and scattered copies. [Brush strokes](../spec/brush-strokes.md) · [Progressive reveal](../spec/brush-strokes.md#progressive-reveal) · [Scattered copies](../spec/brush-strokes.md#scattered-copies)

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
| `paint` | `image` |  | Center and crop a still image to cover the geometry bounds. |
| `paint` | `gradient` |  | Gradient paint with ordered stops. |
| `gradient` | `stop` |  | Color at a position on the ramp. |
| `shape`, `group`, `sequence` | `filter` |  | Ordered source-image operations applied to the assembled drawable. |
| `shape`, `group`, `sequence` | `backdrop-filter` |  | Blur the accumulated picture through this drawable at its paint position. |
| `filter`, `backdrop-filter` | `blur` |  | Isotropic Gaussian blur of the previous image. |
| `filter` | `drop-shadow` |  | Composite the previous image over a tinted, offset blur of its alpha. |
| `filter` | `inner-shadow` |  | Tint the previous image inside its alpha silhouette, preserving alpha. |
| `filter` | `shader` |  | Level 2, provisional. Repaint the previous image with an author's WGSL function. |
| `shader` | `param` |  | Level 2, provisional. A value for one control of the function. One for each, in any order. |
| `camera` | `filter` |  | Level 2, provisional. Ordered operations on the scene's finished picture while this camera is in use. Each repeats the edge of the frame. At most one. |
| `shape` | `box-shadow` |  | Independent outer or inset shadow of the rectangle geometry. |
| `shape`, `group`, `sequence` | `mask` |  | Apply coverage from one source shape or mesh. |
| `scene`, `plane`, `group`, `sequence`, `shape` | `sequence` |  | Place referenced media, a scene, or inline content in time. |
| property owner | `animate` |  | Key one animatable property on the enclosing element. |
| `animate` | `key` |  | Assign a typed value at a frame or exact time. |
| `path`, `polyline`, `polygon` | `skin` |  | Move the contour's points with weighted bone groups. At most one per geometry. Static. |
| `group` | `morph` |  | A named weight that blends the morph targets naming it. Takes no drawing slot. |
| `shape`, `group`, `sequence`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `path`, `stroke`, `trim`, `gradient`, `stop`, `blur`, `drop-shadow`, `inner-shadow`, `box-shadow`, `text`, `span` | `morph-target` |  | Absolute values that the parent's continuous properties reach at a morph's weight. Static, with no children. |
| `morph` | `drive` |  | Drives the morph's weight from the angle between two groups or from another morph's weight, through a clamped curve. At most one drive or combine per morph. Static, with no children. |
| `morph` | `combine` |  | Gives the morph the product or minimum of other morphs' weights. At most one drive or combine per morph. Static, with no children. |
| `scene`, `group`, `sequence` | `ik` |  | Turns two groups so the end of the second reaches a target group's pivot. A direct child of the first bone's parent. Takes no drawing slot. Its only children are tracks on mix. |
| `scene`, `group`, `sequence` | `spring` |  | Turn a chain of bones or write a chain of morph weights at fixed steps. Only a spring writing morphs has input children. Takes no drawing slot. |
| `scene`, `group`, `sequence`, `warp` | `mesh` |  | A painted image bent by its points: textured triangles whose rest points are the texture coordinates. |
| `mask` | `mesh` |  | A mesh as a mask source. |
| `scene`, `group`, `sequence`, `warp` | `warp` |  | A lattice that bends the vertices of its descendant meshes. |
| `warp` | `group` |  | A group inside a warp. Its transform applies before the warp. |
| `mesh`, `warp` | `morph-target` |  | Absolute points the mesh or warp reaches at a morph's weight. |
| `mesh` | `skin` |  | Moves the mesh's points with weighted bones. |
| `group` | `pose` |  | Parts that take turns showing, selected by a keyed weight, fading over time. |
| `shape`, `group`, `mesh` | `clip` |  | Shows the drawable only where the named meshes have paint, each where it is at this sample. |
| `spring` | `input` |  | A keyed weight that moves and turns the first link of a spring that writes morphs. |
| `scene` | `action` |  | Name a local clock shared by property tracks. Requires one or more plays. Takes no drawing slot. |
| `action` | `play` |  | Schedule one occurrence of the action on the scene clock. Static, with no children. |
| `sequence` | `performance` |  | Save parameter values and action delays for this placement of a referenced .nothing scene. At most one. Static, with no children. |
| `group` | `follow` |  | Move the group's pivot toward another group's resolved pivot along selected timeline axes. At most one follow or aim per group. Only mix takes tracks. |
| `group` | `aim` |  | Turn the group's positive x axis toward another group's resolved pivot. At most one follow or aim per group. Only mix takes tracks. |

## Attributes

| Owner | Spelling | Named values | Meaning |
| --- | --- | --- | --- |
| `scene` | `width`, `height` |  | Positive finite canvas dimensions supplied together. Omit both to use the caller's viewport. |
| `scene` | `background` |  | Solid viewport background as #RRGGBBAA. Defaults to transparent black. |
| `scene` | `frame-rate` |  | Positive integer or rational frames per second. |
| `scene` | `camera` |  | ID of the base camera. Mandatory when the scene declares cameras. |
| `scene` | `meters-per-unit` |  | Spatial trial. Positive static scale in meters per scene unit, default 0.001. |
| `camera` | `id` |  | Required case-sensitive name, unique among cameras, groups, morphs and meshes in the document. Static. |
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
| `stroke` | `stroke-profile-widths` |  | Level 2. Widths along the fitted length for either stretch type, as multiples of stroke-width. Held keys. |
| `stroke` | `stroke-profile-positions` |  | Level 2. The fraction of the fitted length at each profile width, from 0 to 1 in order. Held keys. |
| `brush` | `type` | `stretch`, `stretch-progressive`, `scatter` | Required. Stretch fits artwork to each trimmed piece. Level 2 adds stretch-progressive to reveal a fixed fit on each full contour and scatter to select whole copies by their centers. Held keys. |
| `brush` | `spacing` |  | Level 2. Positive local distance between centers, independent of stroke width. Required when the type is scatter. Scalar keys. |
| `brush` | `phase` |  | Level 2. Signed displacement along the original contour in local units, default 0. Scalar keys. |
| `brush` | `orient` | `none`, `auto` | Level 2. Whether scattered copies turn to face along the contour. Defaults to none. Changes with held keys. |
| `brush` | `overlap` | `accumulate`, `max` | Level 2. Overlapping scattered copies build up by default. With max only the largest tone counts. Held keys. |
| `brush` | `seed` |  | Level 2. Unsigned 32-bit decimal integer, default 0. Repeatable size and angle variation on each scattered copy. Held keys. |
| `brush` | `size-variation` |  | Level 2. Maximum fractional size change from 0 to 1, default 0. Scalar keys. |
| `brush` | `angle-variation` |  | Level 2. Maximum rotation in either direction relative to the base facing, in nonnegative degrees, default 0. Scalar keys. |
| `brush` | `slice` |  | Level 2. Lengths of artwork at its start and its end, in artwork units, that keep their proportions while the middle stretches. One value slices both ends. Held keys. |
| `shape`, `group` | `blend-mode` | `normal`, `multiply`, `screen`, `pass-through` | Blend the assembled image or paint into the enclosing scope. Defaults to normal on shape and pass-through on group. Held keys. |
| `sequence` | `blend-mode` | `normal`, `multiply`, `screen` | Blend the sampled picture into the enclosing scope. Defaults to normal. Held keys. |
| `paint` | `blend-mode` | `normal`, `multiply`, `screen` | How the paint blends with its destination. |
| `blur`, `drop-shadow`, `inner-shadow`, `box-shadow` | `sigma` |  | Nonnegative Gaussian standard deviation in local units, default zero. |
| `drop-shadow`, `inner-shadow`, `box-shadow` | `dx`, `dy` |  | Signed local shadow offsets, default zero per axis. |
| `box-shadow` | `inset` | `false`, `true` | Paint inside the rectangle above its fill and below its strokes. Default false. |
| `box-shadow` | `spread` |  | Signed local spread, default zero. Positive grows an outer caster or shrinks an inset opening. |
| `solid`, `drop-shadow`, `inner-shadow`, `box-shadow` | `color` |  | Eight-digit hexadecimal RGBA. |
| `sequence`, `brush` | `href` |  | Source reference relative to the declaring file. |
| `shader` | `href` |  | Level 2, provisional. Local .wgsl file relative to the declaring file. Static. |
| `param` | `name` |  | Level 2, provisional. The control's name in the function, once in a shader. Any name WGSL allows, except p, color, source, bounds and those that begin with nothing_. Static. |
| `param` | `value` |  | Level 2, provisional. A finite number or #RRGGBBAA. Scalar or color keys, all of the same kind. |
| `image`, `mesh` | `href` |  | Local PNG, JPEG, static WebP, single-image GIF or static SVG relative to the declaring file. Static. |
| `image` | `preserveAspectRatio` |  | Center and cover using xMidYMid slice, also the default. Held keys. |
| `gradient` | `type` | `linear`, `radial`, `sweep`, `diamond` | How the ramp maps onto the shape. |
| `gradient` | `gradientUnits` | `userSpaceOnUse` | Local coordinates for linear and radial gradients in the draft. |
| `stop` | `offset` |  | Position on the ramp, from zero to one. |
| `stop` | `stop-color` |  | Eight-digit hexadecimal RGBA at this stop. |
| `mask` | `type` | `geometry`, `alpha`, `luminance` | How the source shape or mesh supplies coverage. |
| `sequence` | `begin`, `dur` |  | Placement start and positive duration, each in integer frames (f) at the enclosing scene rate or exact seconds (s). |
| `sequence` | `source-start` |  | Source in-point in exact seconds (s). |
| `sequence` | `gain` |  | Linear audio amplitude multiplier, default 1. |
| `animate` | `attributeName` |  | Name of the property on the parent element. |
| `animate` | `fill` | `remove`, `freeze` | Release the property or retain the final value. Default remove. |
| `animate` | `repeatCount` |  | Positive iteration count, default 1. |
| `key` | `frame` |  | Integer frame index on the owning timeline or local action clock. |
| `key` | `time` |  | Exact time in seconds on the owning timeline or local action clock. |
| `key` | `value` |  | Value in the target property's grammar. |
| `key` | `ease` | `hold`, `linear`, `spline` | Interpolation of the outgoing segment. |
| `key` | `keySplines` |  | Four cubic Bézier controls for spline easing. |
| `group` | `id` |  | Optional case-sensitive ID, unique among the groups, cameras, morphs and meshes of the document. Skins, drives, IK chains, springs, poses, follow and aim name groups by it. Static. |
| `skin` | `bones` |  | Required group IDs separated by whitespace, each listed once. Their order gives the weight columns. Static. |
| `skin` | `weights` |  | Dense rows of finite nonnegative numbers. One row per contour point (including controls) or mesh vertex and one column per bone. Each row sums to 1 within 0.001. Optional with one bone. Static. |
| `morph` | `id` |  | Required case-sensitive ID, unique among the groups, cameras, morphs and meshes of the document. Static. |
| `morph` | `weight` |  | Finite blend weight. The default is 0. Keyable. A range clamps the sample. Omit on a driven, combined or spring-written morph. |
| `morph-target` | `morph` |  | Required ID of a morph declared by the parent group or an enclosing group, within the same sequence content. |
| `morph-target` | `at` |  | Weight at which the values apply, greater than 0 and at most 1. Default 1. Static. |
| `drive` | `from`, `to` |  | Group IDs of the same timeline, outside every shape and with no locator. The input is the angle from from's world x axis to to's, wrapped into (-180, 180]. Static. |
| `drive` | `angle` |  | Two or more input angles in [-180, 180], strictly increasing, paired with weight. Static. |
| `drive` | `morph` |  | ID of a morph whose resolved weight is the input, found from the drive's morph's group outward. Static. |
| `drive` | `weight-at` |  | Two or more finite input weights, strictly increasing, paired with weight. Static. |
| `drive` | `weight` |  | Required output weights, one per input value. The curve is linear between them and clamps beyond both ends. Static. |
| `combine` | `morphs` |  | Required IDs of two or more morphs whose resolved weights combine. An ID may repeat. Static. |
| `combine` | `by` | `product`, `min` | Required. Multiply the weights or take the smallest, unclamped. Static. |
| `ik` | `bones` |  | Required IDs of exactly two groups: the first bone and its direct child group. Static. |
| `ik` | `tip-x`, `tip-y` |  | Required finite end of the chain in the second bone's local coordinates. Static. |
| `ik` | `target` |  | Required ID of a group whose pivot is the goal, outside both bones of the chain. Static. |
| `ik` | `bend` | `cw`, `ccw` | Required side of the line from the first bone's pivot to the goal that the joint takes, on screen with y down. Static. |
| `ik` | `mix` |  | Share of the solved turn in [0, 1], default 1, taken the shorter way from each bone's keyed rotate. Keyable. Clamped when sampled. |
| `spring` | `bones` |  | One or more distinct group IDs in outermost-first order. Each later bone is a child of the one before. Supply bones or morphs. Static. |
| `spring` | `frequency` |  | Required natural frequency in hertz, one value or one per link, each greater than 0 and below 120/π. Static. |
| `spring` | `damping` |  | Required damping ratio, one value or one per link, each greater than 0. Each frequency and damping pair must meet the spring stability limit. Static. |
| `spring` | `reach` |  | Required distance from each pivot to its swinging mass in the timeline's root units, one value or one per link, each greater than 0. Static. |
| `spring` | `resets` |  | Optional strictly increasing instants, each a frame count with f or seconds with s, where the spring starts again settled. Static. |
| `mesh` | `x`, `y` |  | Image origin in the parent space. Each coordinate defaults to zero and is keyable. |
| `mesh` | `points` |  | At least three x,y pairs in image pixels. The authored points fix texture coordinates. Keyable unless skinned. |
| `mesh` | `triangles` |  | One or more triples of zero-based point indices, drawn in list order. Static. |
| `mesh` | `opacity` |  | Opacity from 0 to 1, applied once to the mesh. Defaults to 1. Keyable. |
| `mesh` | `blend-mode` | `normal`, `multiply`, `screen` | Blend the mesh into the enclosing scope. Defaults to normal. Held keys. |
| `warp` | `x`, `y`, `width`, `height` |  | The lattice's rest rectangle in the parent space. Static. |
| `warp` | `columns`, `rows` |  | Cells across and down, each from 1 through 64. Static. |
| `warp` | `points` |  | Control points in the parent space, (columns + 1) × (rows + 1) x,y pairs in row order. Defaults to a regular grid. Tracks and targets require an authored list. |
| `shape`, `group`, `sequence`, `mesh` | `order` |  | In a document with rig syntax, higher values paint later in the scope. Ties keep document order. Defaults to 0. Keyable and settable by targets. |
| `pose` | `morph` |  | The keyed morph whose weight, rounded half up, selects the part to show. |
| `pose` | `parts` |  | Two or more parts separated by whitespace, each one or more group IDs joined by commas. |
| `pose` | `fade` |  | How long a part takes to fade in, as a frame count with f or seconds with s. Defaults to 0.5s. Static. |
| `mesh` | `id` |  | Names the mesh for clips, in the ID space of groups, cameras and morphs. Static. |
| `clip` | `by` |  | One or more mesh IDs separated by whitespace. Static. |
| `clip` | `invert` | `true`, `false` | Shows the drawable only where the meshes have no paint. Defaults to false. Static. |
| `morph` | `min`, `max` |  | Finite bounds supplied together with min below max. They clamp a parameter or a spring output. A parameter accepts host and saved inputs with or without keyframes. Static. |
| `spring` | `morphs` |  | Distinct IDs of the morphs a spring writes, one per link of a virtual chain. Supply morphs or bones. Static. |
| `spring` | `scale` |  | Multiplier on each swing in degrees. One value, or one per link. Defaults to 1. Static. |
| `input` | `morph` |  | The keyed morph whose weight is read. |
| `input` | `x`, `y` |  | How far one unit of weight moves the first link's pivot, in the timeline's root. Default 0. |
| `input` | `angle` |  | How far one unit of weight turns the first link, in degrees. Default 0. |
| `action` | `id` |  | Required case-sensitive name, unique among actions in the scene. Static. |
| `action` | `dur` |  | Required positive action duration in frames (f) or exact seconds (s). Static. |
| `play` | `begin` |  | Required start on the scene clock in frames (f) or exact seconds (s). Static. |
| `play` | `rate` |  | Positive integer or ratio of positive integers. Defaults to 1. Static. |
| `play` | `repeatCount` |  | Positive integer number of iterations. Defaults to 1. Static. |
| `play` | `fill` | `remove`, `freeze` | Release the play or hold at the action's duration. Defaults to remove. Static. |
| `play` | `fade-in`, `fade-out` |  | Nonnegative durations in scene frames (f) or exact seconds (s), once over the entire play. Each defaults to zero. A frozen play cannot fade out. Static. |
| `animate` | `action` |  | Action ID for local key addresses on an eligible 2D track. Omit to use ordinary timing. Opaque without an action declaration in this scene. Static. |
| `performance` | `inputs` |  | Required whitespace-separated parameter assignments and action delays on the immediate source clock. Static. |
| `follow`, `aim` | `target` |  | Required group ID on the same 2D timeline. Read its final pivot. Static. |
| `follow` | `axis` | `x`, `y`, `xy` | Timeline axes along which to move the pivot. Defaults to xy. Static. |
| `follow`, `aim` | `mix` |  | Share of the displacement or shortest turn in [0, 1]. Defaults to 1. Keyable. Clamped when sampled. |

## Animation targets with no XML attribute

| Owner | Spelling | Named values | Meaning |
| --- | --- | --- | --- |
| `text`, `span` | `value` |  | Held replacement of literal character data on a text or span without child spans. Only legal as an animation target. |
