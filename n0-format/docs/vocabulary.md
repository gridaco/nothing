# .n0a Level 1 draft vocabulary

Generated from the [keyword inventory](../spec/vocabulary.tsv). Each row gives the owning element and its local spellings. For a value such as a color, number, path, or resource reference, the Meaning column describes the value grammar. The [specifications](../spec/README.md) define cardinality, defaults, and evaluation.

## Elements

| Owner | Spelling | Named values | Meaning |
| --- | --- | --- | --- |
| document | `scene` |  | Document root with a canvas and, for a timed scene, an authored frame rate. |
| `scene`, `group`, `sequence`, `boolean`, `mask` | `shape` |  | Editable drawable with one geometry. |
| `scene`, `group`, `sequence` | `group` |  | Ordered drawables with a shared spatial transform and the enclosing clock. |
| `shape` | `text` |  | Glyph geometry from editable horizontal text. |
| `text`, `span` | `span` |  | An authored text range with optional local styling and held copy. |
| `shape` | `rect` |  | Rectangle from its top-left corner and dimensions. |
| `shape` | `circle` |  | Circle from center and radius. |
| `shape` | `ellipse` |  | Ellipse from center and two radii. |
| `shape` | `line` |  | Straight segment between two endpoints. |
| `shape` | `polyline` |  | Open chain of line segments. |
| `shape` | `polygon` |  | Closed chain of line segments. |
| `shape` | `path` |  | Contour described by path commands. |
| `shape` | `boolean` |  | Combine ordered operand shapes into a region. |
| `shape`, `span` | `fill` |  | Paint the interior. |
| `shape` | `stroke` |  | Paint a band along the contour. Repeat for independent widths. |
| `stroke` | `trim` |  | Select a distance interval on the contour for this stroke. |
| `fill`, `stroke` | `paint` |  | One layer in the owner's bottom-to-top paint stack. |
| `paint` | `solid` |  | Solid color paint. |
| `paint` | `image` |  | Image paint from a referenced asset. |
| `paint` | `gradient` |  | Gradient paint with ordered stops. |
| `gradient` | `stop` |  | Color at a position on the ramp. |
| `shape`, `group`, `sequence` | `mask` |  | Apply coverage from one source shape. |
| `scene`, `group`, `sequence` | `sequence` |  | Place referenced media, a scene, or inline content in time. |
| property owner | `animate` |  | Key one animatable property on the enclosing element. |
| `animate` | `key` |  | Assign a typed value at a frame or exact time. |

## Attributes

| Owner | Spelling | Named values | Meaning |
| --- | --- | --- | --- |
| `scene` | `width`, `height` |  | Positive finite canvas dimensions supplied together. Omit both to use the caller's viewport. |
| `scene` | `frame-rate` |  | Positive integer or rational frames per second. |
| `shape`, `group`, `sequence` | `translate-x`, `translate-y` |  | Horizontal and vertical translation in parent coordinates. Each defaults to zero. |
| `shape`, `group`, `sequence` | `opacity` |  | Opacity of the composited picture, from zero to one. |
| `shape`, `group`, `sequence` | `pivot-x`, `pivot-y` |  | Center of scaling and rotation in local units, default zero per axis. |
| `shape`, `group`, `sequence` | `scale-x`, `scale-y` |  | Local-axis scale factor, default one per axis. |
| `shape`, `group`, `sequence` | `rotate` |  | Rotation in degrees, clockwise in default scene coordinates. |
| `text` | `x`, `y` |  | Horizontal anchor and alphabetic baseline of the first line. |
| `text`, `span` | `font-family` |  | Family name in the supplied font environment. |
| `text`, `span` | `font-size` |  | Positive font size in local units. |
| `text`, `span` | `font-weight` |  | Exact integer weight from 1 to 1000. |
| `text` | `text-anchor` | `start`, `middle`, `end` | Align each line relative to x and the base direction. |
| `text` | `direction` | `ltr`, `rtl` | Paragraph base direction. |
| `text` | `inline-size` |  | Positive available width for line wrapping in local units. |
| `text` | `line-height` |  | Positive baseline step in local units. |
| `trim` | `start`, `end` |  | Required positions in local contour lengths. Open contours use [0, 1]. Closed contours use unwrapped positions. |
| `rect` | `x`, `y` |  | Top-left coordinates. |
| `rect` | `width`, `height` |  | Rectangle dimensions in local units. |
| `circle`, `ellipse`, `gradient` | `cx`, `cy` |  | Center coordinates. |
| `circle`, `gradient` | `r` |  | Circle or radial gradient radius. |
| `ellipse`, `gradient` | `rx`, `ry` |  | Ellipse or diamond gradient radii. |
| `line`, `gradient` | `x1`, `y1`, `x2`, `y2` |  | Endpoints of a line or linear gradient. |
| `polyline`, `polygon` | `points` |  | Ordered coordinate pairs. |
| `path` | `d` |  | SVG path data. The specimen uses absolute M, L, Q, C, and Z. |
| `boolean` | `type` | `union`, `intersection`, `subtraction`, `exclusion` | Operation on operand regions in document order. |
| `stroke` | `stroke-width` |  | Width of this stroke in local units. |
| `stroke` | `stroke-align` | `center`, `inside`, `outside` | Placement relative to a closed contour. Open contours use center. |
| `stroke` | `stroke-linecap` | `butt`, `round`, `square` | Shape of the stroke at an open endpoint. |
| `stroke` | `stroke-linejoin` | `miter`, `round`, `bevel` | Shape of a join between segments. |
| `stroke` | `stroke-miterlimit` |  | Miter limit, default 4. |
| `paint` | `blend-mode` | `normal`, `multiply`, `screen` | How the paint blends with its destination. |
| `solid` | `color` |  | Eight-digit hexadecimal RGBA. |
| `image`, `sequence` | `href` |  | Source reference relative to the declaring file. |
| `image` | `preserveAspectRatio` |  | The specimen uses xMidYMid slice to center and cover. |
| `gradient` | `type` | `linear`, `radial`, `sweep`, `diamond` | How the ramp maps onto the shape. |
| `gradient` | `gradientUnits` | `userSpaceOnUse` | Local coordinates for linear and radial gradients in the draft. |
| `stop` | `offset` |  | Position on the ramp, from zero to one. |
| `stop` | `stop-color` |  | Eight-digit hexadecimal RGBA at this stop. |
| `mask` | `type` | `geometry`, `alpha`, `luminance` | How the source shape supplies coverage. |
| `sequence` | `begin`, `dur`, `source-start` |  | Placement start, duration, and source in-point in exact seconds. |
| `sequence` | `gain` |  | Linear audio amplitude multiplier, default 1. |
| `animate` | `attributeName` |  | Name of the property on the parent element. |
| `animate` | `fill` | `remove`, `freeze` | Release the property or retain the final value. Default remove. |
| `animate` | `repeatCount` |  | Positive iteration count, default 1. |
| `key` | `frame` |  | Integer frame index on the owning timeline. |
| `key` | `time` |  | Exact time in seconds as an alternative key address. |
| `key` | `value` |  | Value in the target property's grammar. |
| `key` | `ease` | `hold`, `linear`, `spline` | Interpolation of the outgoing segment. |
| `key` | `keySplines` |  | Four cubic Bézier controls for spline easing. |

## Animation targets with no XML attribute

| Owner | Spelling | Named values | Meaning |
| --- | --- | --- | --- |
| `text`, `span` | `value` |  | Held replacement of literal character data on a text or span without child spans. Only legal as an animation target. |
