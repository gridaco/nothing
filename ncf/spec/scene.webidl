// Structural reference for Levels 1 and 2 and the spatial trial.
// Annotation conventions are documented in type-model.md.

enum Facing { "none", "auto" };
enum DrawableBlend { "normal", "multiply", "screen", "pass-through" };

[Title="Transform", Summary="Move, scale, skew, or rotate a drawable in its parent.", Spec="spatial.md#local-to-parent", Meaning="Scale, then skew, then rotate around the local pivot. Translation moves the result along the parent’s axes."]
interface mixin Transform {
  [Xml="translate-x", Unit="parent units", Default="0", Keys=Scalar, Meaning="Horizontal translation."]
  attribute double translateX;
  [Xml="translate-y", Unit="parent units", Default="0", Keys=Scalar, Meaning="Vertical translation."]
  attribute double translateY;
  [Xml="pivot-x", Unit="local units", Default="0", Keys=Scalar, Meaning="Horizontal coordinate of the transform pivot."]
  attribute double pivotX;
  [Xml="pivot-y", Unit="local units", Default="0", Keys=Scalar, Meaning="Vertical coordinate of the transform pivot."]
  attribute double pivotY;
  [Xml="scale-x", Unit="factor", Default="1", Keys=Scalar, Meaning="Local horizontal scale. Negative values reflect the axis."]
  attribute double scaleX;
  [Xml="scale-y", Unit="factor", Default="1", Keys=Scalar, Meaning="Local vertical scale. Negative values reflect the axis."]
  attribute double scaleY;
  [Xml="skew-x", Unit="degrees", Default="0", Keys=Scalar, Meaning="Horizontal shear angle, strictly between −90 and 90."]
  attribute double skewX;
  [Unit="degrees", Default="0", Keys=Scalar, Meaning="Rotation about the drawable pivot, clockwise in default scene coordinates."]
  attribute double rotate;
};

[Title="Locator", Summary="Attach a drawable to host bounds, a contour position, or a vertex.", Spec="attached-drawables.md#locators", Meaning="A locator uses the nearest host shape’s sampled geometry. `u` and `v` can be used together. `along` and `vertex` each select a point by themselves."]
interface mixin Locator {
  [Unit="fraction of host width", Keys=Scalar, Constraint="A track requires an authored base. Omission leaves this axis at the parent origin.", Meaning="Horizontal share measured from the left of the host bounds. Values outside [0, 1] select a point outside those bounds."]
  attribute double u;
  [Unit="fraction of host height", Keys=Scalar, Constraint="A track requires an authored base. Omission leaves this axis at the parent origin.", Meaning="Vertical share measured from the top of the host bounds. Values outside [0, 1] select a point outside those bounds."]
  attribute double v;
  [Unit="fraction of contour length", Keys=Scalar, Constraint="A track requires an authored base.", Meaning="Share of the directed contour length. Open contours use [0, 1]. Closed contours wrap across laps."]
  attribute double along;
  [Unit="vertex index", Keys=Scalar, Constraint="A track requires an authored base.", Meaning="Zero-based vertex and fractional distance along its following segment. Open contours with n vertices admit [0, n − 1]. Closed contours wrap every n vertices."]
  attribute double vertex;
  [Default="none", Keys=Hold, Constraint="Auto facing requires along or vertex.", Meaning="Facing relative to the host contour."]
  attribute Facing orient;
};

[Title="Blending", Summary="Set the compositing mode and opacity of a drawable.", Spec="spatial.md#compositing-and-coverage", Meaning="Blend mode determines what the drawable paints into. Opacity applies once to the completed visual result."]
interface mixin Blending {
  [Unit="fraction", Default="1", Keys=Scalar, Meaning="Opacity from 0 to 1, applied once to the completed visual result."]
  attribute double opacity;
  [Xml="blend-mode", Keys=Hold, Meaning="Blend the assembled drawable into its enclosing paint scope."]
  attribute DrawableBlend blendMode;
};

[Title="Drawable effects", Summary="Filter or mask a drawable or blur the picture behind it.", Spec="filters.md", Meaning="A source filter acts on the assembled drawable. A backdrop filter acts on earlier paint. A mask sets how much of the result contributes."]
interface mixin DrawableEffects {
  [Order="Independent of its position among siblings.", Meaning="Source-image operations on the assembled drawable."]
  readonly attribute Filter? sourceFilter;
  [Order="Independent of its position among siblings.", Spec="filters.md#backdrop-blur", Meaning="Blur the accumulated picture at this drawable's paint position."]
  readonly attribute BackdropFilter? backdropFilter;
  [Order="Independent of its position among siblings.", Spec="graphics.md#mask-on-a-shape", Meaning="Coverage from one source shape or mesh."]
  readonly attribute Mask? mask;
};

[Title="Registration", Summary="Choose which point of a rectangle, circle, or ellipse sits at the local offset.", Spec="boxed-geometry.md#size-registration-and-offset", Meaning="Anchor fractions select a point relative to the unpainted geometry bounds. The two offset attributes give that point’s drawable-local coordinates."]
interface mixin Registration {
  [Xml="anchor-u", Unit="fraction of width", Default="0.5", Keys=Scalar, Meaning="Horizontal registration. Zero selects the left edge and one the right edge. Values outside that interval extrapolate."]
  attribute double anchorU;
  [Xml="anchor-v", Unit="fraction of height", Default="0.5", Keys=Scalar, Meaning="Vertical registration. Zero selects the top edge and one the bottom edge. Values outside that interval extrapolate."]
  attribute double anchorV;
  [Xml="offset-x", Unit="local units", Default="0", Keys=Scalar, Meaning="Horizontal coordinate of the registered point."]
  attribute double offsetX;
  [Xml="offset-y", Unit="local units", Default="0", Keys=Scalar, Meaning="Vertical coordinate of the registered point."]
  attribute double offsetY;
};

[Abstract, Title="Drawable", Summary="Shared structure for elements that contribute to a composition.", Spec="spatial.md#local-to-parent", Meaning="A drawable participates in its parent’s paint order and carries its own transform and appearance controls."]
interface Drawable {
  [Default="0", Keys=Scalar, Spec="draw-order.md#the-order-attribute", Meaning="Higher values paint later in the enclosing scope. Equal values keep document order.", Constraint="Only a group that composites can have its own order. A bare order stays host metadata unless the document has a rig element, group ID or track on order."]
  attribute double order;
};

Drawable includes Transform;
Drawable includes Locator;
Drawable includes Blending;
Drawable includes DrawableEffects;

[Abstract, Title="Geometry", Summary="The family of elements that supply a shape’s contour.", Spec="graphics.md#shapes", Meaning="Each shape has exactly one geometry child, such as a rectangle or path. That contour is evaluated in the shape’s local coordinates."]
interface Geometry {};

[Xml="shape", Title="Shape", Spec="graphics.md#shapes", Parents="scene group sequence shape boolean mask", TrialParents="plane", DefaultOverride="blendMode=normal",
 Summary="Place and paint a single geometry as a drawable.",
 Meaning="The `<shape>` element owns exactly one geometry child and carries its paint, transform and attachments. Set rotation on the shape and dimensions and registration on its geometry.",
 Constraint="Use at most one locator kind. `u` and `v` form one kind, `along` a second, and `vertex` a third. A locator uses the nearest enclosing shape or the scene viewport."]
interface Shape : Drawable {
  [Order="Independent of its position among siblings.", Spec="clips.md#the-clip-element", Meaning="Limit the result using the sampled coverage of named meshes."]
  readonly attribute Clip? clip;
  [Order="Its position divides attached drawables into those painted below and above the host.", Meaning="Select the host contour."]
  readonly attribute Geometry geometry;
  [Order="Document order, below or above the host according to each child's position relative to geometry.", Spec="attached-drawables.md#order-and-compositing", Meaning="Drawables attached to this shape."]
  readonly attribute FrozenArray<(Shape or Group or Sequence)> attachments;
  [Order="Before all strokes.", Spec="graphics.md#paint", Meaning="Paint the interior."]
  readonly attribute Fill? fill;
  [Order="Document order after fill and inset shadows.", Spec="graphics.md#paint", Meaning="Paint a band along the contour."]
  readonly attribute FrozenArray<Stroke> strokes;
  [Order="Document order within outer or inset shadows. Outers precede fill and insets follow fill.", Spec="filters.md#outer-box-shadows", Constraint="Requires rectangle geometry.", Meaning="Shadow from the underlying rectangle."]
  readonly attribute FrozenArray<BoxShadow> boxShadows;
};

[Xml="rect", Title="Rectangle", Spec="boxed-geometry.md#size-registration-and-offset", Parents="shape",
 Summary="Define a rectangle with optional rounded corners as a shape’s geometry.",
 Meaning="The `<rect>` element defines the rectangular contour of a [shape](./shape.md). With default registration and offsets, its center sits at the shape’s local origin. Set rotation on the owning shape."]
interface Rect : Geometry {
  [Unit="local units", Required, Keys=Scalar, Meaning="Nonnegative rectangle width."]
  attribute double width;
  [Unit="local units", Required, Keys=Scalar, Meaning="Nonnegative rectangle height."]
  attribute double height;
  [Xml="corner-radius", Unit="local units", Default="0", Keys=Scalar, Spec="graphics.md#rectangle-corners", Meaning="Shared nonnegative circular corner radius."]
  attribute double cornerRadius;
  [Xml="corner-top-left-radius", Unit="local units", Default="sampled corner-radius", Keys=Scalar, Spec="graphics.md#rectangle-corners", Meaning="Nonnegative radius of the local top-left corner."]
  attribute double cornerTopLeftRadius;
  [Xml="corner-top-right-radius", Unit="local units", Default="sampled corner-radius", Keys=Scalar, Spec="graphics.md#rectangle-corners", Meaning="Nonnegative radius of the local top-right corner."]
  attribute double cornerTopRightRadius;
  [Xml="corner-bottom-right-radius", Unit="local units", Default="sampled corner-radius", Keys=Scalar, Spec="graphics.md#rectangle-corners", Meaning="Nonnegative radius of the local bottom-right corner."]
  attribute double cornerBottomRightRadius;
  [Xml="corner-bottom-left-radius", Unit="local units", Default="sampled corner-radius", Keys=Scalar, Spec="graphics.md#rectangle-corners", Meaning="Nonnegative radius of the local bottom-left corner."]
  attribute double cornerBottomLeftRadius;
};

Rect includes Registration;

[Xml="group", Title="Group", Spec="spatial.md#groups", Parents="scene group sequence shape warp", TrialParents="plane", DefaultOverride="blendMode=pass-through",
 Summary="Transform an ordered set of drawables together.",
 Meaning="The `<group>` element gives its child drawables shared local coordinates and uses its enclosing composition’s clock. Children paint in document order unless their scope sorts them by `order`.",
 Constraint="A backdrop filter requires an explicit mask. Use at most one locator kind. `u` and `v` form one kind, `along` a second, and `vertex` a third. A locator uses the nearest enclosing shape or the scene viewport."]
interface Group : Drawable {
  [Order="Independent of its position among siblings.", Spec="clips.md#the-clip-element", Meaning="Limit the result using the sampled coverage of named meshes."]
  readonly attribute Clip? clip;
  [Grammar="Nonempty ASCII letters, digits, underscores, or hyphens", Spec="skinning.md#group-ids", Meaning="Optional case-sensitive name, unique among the groups, cameras, morphs and meshes of the document. Skins, drives, IK chains, springs, poses, follow and aim name groups by it. A group ID activates the rig vocabulary."]
  attribute DOMString id;
  [Order="Increasing order within each scope, then document order.", Meaning="Drawables that share the group's transform and clock.", Constraint="A group in a warp admits meshes, warps and groups as its drawable children."]
  readonly attribute FrozenArray<(Drawable or Mesh or Warp)> drawables;
  [Order="Independent of their position among the group's children. Declarations occupy no paint slot.", Spec="shape-keys.md#the-morph-element", Meaning="Named weights that blend the morph targets reaching them."]
  readonly attribute FrozenArray<Morph> morphs;
  [Order="Takes no drawing slot.", Spec="poses.md#the-pose-element", Meaning="Select groups to show and fade by a keyed weight."]
  readonly attribute FrozenArray<Pose> poses;
  [Order="Takes no drawing slot. Reads the resolved target after IK and springs.", Spec="performances.md#following", Meaning="Move the pivot or turn toward a group on this timeline.", Constraint="Choose at most one of follow and aim. This group can move artwork but cannot feed a solve."]
  readonly attribute (Follow or Aim)? constraint;
  [Order="Document order of every ik on the timeline: chains solve in that order. Declarations occupy no paint slot.", Spec="inverse-kinematics.md#the-ik-element", Meaning="Two-bone chains whose first bone is a child group here."]
  readonly attribute FrozenArray<Ik> chains;
  [Order="Document order of their bones' groups on the timeline: within each step, spring bones update in that order, parents first. Declarations occupy no paint slot.", Spec="springs.md#the-spring-element", Meaning="Springs that write morph weights or have a first bone directly in this group."]
  readonly attribute FrozenArray<Spring> springs;
};


// Document, cameras, and spatial trial.

enum Projection { "2d", "perspective" };

[Xml="scene", Title="Scene", Spec="README.md#a-complete-document", Parents="document",
 Summary="Declare the canvas, clock, views and root drawing order of a complete document.",
 Meaning="Use one unnamespaced `<scene>` root in a UTF-8 XML 1.0 file. Drawables paint over the scene background in document order unless the scope sorts them by `order`.",
 Constraint="Unknown elements, declarations of a DTD, and processing instructions require a diagnostic. Opaque extension attributes survive unrelated edits. A rig element, a group ID or an order track activates the rig vocabulary for this document. A performance on a placement leaves the profile unchanged. Without rig syntax, names such as `order` and `weight` remain [host metadata](../../spec/README.md#source-and-names). A standalone sample needs a resolved viewport. Supply a frame rate when any action, placement or track is present."]
interface Scene {
  [Unit="scene units", Spec="README.md#canvas-and-clock", Meaning="Positive finite canvas width.", Constraint="Canvas dimensions are supplied together. With both omitted, use the caller's viewport."]
  attribute double width;
  [Unit="scene units", Spec="README.md#canvas-and-clock", Meaning="Positive finite canvas height.", Constraint="Canvas dimensions are supplied together. With both omitted, use the caller's viewport."]
  attribute double height;
  [Grammar="#RRGGBBAA", Default="#00000000", Keys=Color, Spec="README.md#canvas-and-clock", Meaning="Fill the resolved viewport once beneath the artwork, using eight hexadecimal digits in RGBA order."]
  attribute DOMString background;
  [Xml="frame-rate", Grammar="Positive integer or ratio of two positive integers in frames per second, such as 24 or 30000/1001.", Spec="README.md#canvas-and-clock", Meaning="Authored clock rate. Required if there is an action, placement or property track anywhere in the document."]
  attribute DOMString frameRate;
  [Grammar="Case-sensitive camera ID", Keys=Hold, Spec="spatial.md#cameras", Meaning="Choose the scene's base view. Required when the scene has camera declarations. With no cameras use the identity view."]
  attribute DOMString camera;
  [Xml="meters-per-unit", Unit="meters per scene unit", Default="0.001", Status=Trial, Spec="../rfcs/spatial-camera-focus.md#proposed-authoring-inputs", Meaning="Positive metric scale for the spatial trial."]
  attribute double metersPerUnit;
  [Order="Increasing order within the root scope, then document order.", Meaning="Root drawables in a Level 1 scene."]
  readonly attribute FrozenArray<(Drawable or Mesh or Warp)> drawables;
  [Order="Declarations occupy no paint slot.", Spec="spatial.md#cameras", Meaning="Named cameras. Supply a base camera ID when any are present."]
  readonly attribute FrozenArray<Camera> cameras;
  [Order="Declarations occupy no paint slot. Tracks may precede the action they name.", Spec="performances.md#actions", Meaning="Shared local clocks for playing groups of tracks on the scene timeline."]
  readonly attribute FrozenArray<Action> actions;
  [Order="Document order of every ik on the timeline: chains solve in that order. Declarations occupy no paint slot.", Spec="inverse-kinematics.md#the-ik-element", Meaning="Two-bone chains whose first bone is a child group here."]
  readonly attribute FrozenArray<Ik> chains;
  [Order="Document order of their bones' groups on the timeline: within each step, spring bones update in that order, parents first. Declarations occupy no paint slot.", Spec="springs.md#the-spring-element", Meaning="Springs whose first bone is a child group here."]
  readonly attribute FrozenArray<Spring> springs;
  [Status=Trial, Order="Depth order from far to near per ray. At equal depth the later plane paints over the earlier one.", Spec="../rfcs/spatial-cameras.md#scene-integration--editable-2d-artwork", Meaning="Planes are the root drawables in a spatial trial scene.", Constraint="Use planes instead of direct Level 1 drawables with the spatial projection."]
  readonly attribute FrozenArray<Plane> planes;
};

[Xml="camera", Title="Camera", Spec="spatial.md#cameras", Parents="scene",
 Summary="Define a named view that the scene may select.",
 Meaning="A Level 1 camera frames the composition in its viewport. Name it with an ID and select it on the scene. Center, zoom, and roll can be animated independently of the artwork.",
 Constraint="The perspective trial proposes additional authoring fields separately from Level 1. Its focus behavior has been ratified under the [perspective optics contract](../../spec/perspective-camera-optics.md). A trial scene may not mix 2D and spatial cameras. The linked RFC also discusses orthographic projection, which is outside this trial."]
interface Camera {
  [Grammar="Nonempty ASCII letters, digits, underscores, or hyphens", Required, Meaning="Case-sensitive name, unique among cameras, groups, morphs and meshes."]
  attribute DOMString id;
  [Xml="center-x", Unit="scene units", Default="viewport center x", Keys=Scalar, Meaning="Scene x coordinate framed at viewport center by a 2D camera."]
  attribute double centerX;
  [Xml="center-y", Unit="scene units", Default="viewport center y", Keys=Scalar, Meaning="Scene y coordinate framed at viewport center by a 2D camera."]
  attribute double centerY;
  [Unit="factor", Default="1", Keys=Scalar, Meaning="Strictly positive 2D magnification. A value of 2 doubles distances from the framed center."]
  attribute double zoom;
  [Unit="degrees", Default="0", Keys=Scalar, Meaning="Clockwise rotation of the camera axes. At positive 90 degrees in 2D, a point right of the camera center appears above viewport center."]
  attribute double roll;
  [Default="2d", Status=Trial, Spec="../rfcs/spatial-cameras.md#scene-and-camera-selection", Meaning="Select the trial projection profile. Cut between named cameras with held scene selector keys."]
  attribute Projection projection;
  [Xml="position-x", Unit="scene units", Default="half the viewport width", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Horizontal coordinate of the perspective optical center."]
  attribute double positionX;
  [Xml="position-y", Unit="scene units", Default="half the viewport height", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Vertical coordinate of the perspective optical center."]
  attribute double positionY;
  [Xml="position-z", Unit="scene units", Default="1000", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Depth coordinate of the perspective optical center."]
  attribute double positionZ;
  [Xml="rotate-x", Unit="degrees", Default="0", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Perspective camera orientation about the x axis."]
  attribute double rotateX;
  [Xml="rotate-y", Unit="degrees", Default="0", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Perspective camera orientation about the y axis."]
  attribute double rotateY;
  [Xml="clip-near", Unit="scene units", Default="0.1", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Positive inclusive minimum axial depth. It must be below clip-far."]
  attribute double clipNear;
  [Xml="clip-far", Unit="scene units", Default="100000", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Positive inclusive maximum axial depth. It must exceed clip-near."]
  attribute double clipFar;
  [Xml="focal-length-mm", Unit="millimeters", Default="50", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Positive effective focal length for the rectilinear perspective lens."]
  attribute double focalLength;
  [Xml="sensor-width-mm", Unit="millimeters", Default="36", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-cameras.md#camera-fields", Meaning="Positive active width of the perspective sensor."]
  attribute double sensorWidth;
  [Xml="f-stop", Unit="dimensionless f-number", Default="0", Keys=Focus, Status=Trial, Spec="../rfcs/spatial-camera-focus.md#proposed-authoring-inputs", Meaning="Positive lens f-number or zero for pinhole rendering. A segment between zero and a positive value requires hold."]
  attribute double aperture;
  [Xml="focus-distance", Unit="scene units", Default="1000", Keys=Scalar, Status=Trial, Spec="../rfcs/spatial-camera-focus.md#proposed-authoring-inputs", Meaning="Positive axial distance from the optical center to the focus plane."]
  attribute double focusDistance;
  [Status=Provisional, Order="Works on the finished picture, after the view and any focus blur.", Spec="filters.md#on-a-camera", Meaning="Operations on the picture of this camera's own scene while the scene selects it. Each repeats the edge of the frame."]
  readonly attribute Filter? filter;
};

[Xml="plane", Title="Plane", Status=Trial, Spec="../rfcs/spatial-cameras.md#scene-integration--editable-2d-artwork", Parents="scene",
 Summary="Place a 2D paint scope on a surface in the spatial trial.",
 Meaning="The proposed `<plane>` element carries 2D artwork on a double-sided surface. Each sample has the depth of its intersection with the plane.",
 Constraint="Planes have no intrinsic bounds. Art on the same plane shares its paint scope. A referenced scene first resolves its own view. [Ratified perspective optics](../../spec/perspective-camera-optics.md)"]
interface Plane {
  [Xml="translate-x", Unit="scene units", Default="0", Keys=Scalar, Meaning="Horizontal translation of the plane origin."]
  attribute double translateX;
  [Xml="translate-y", Unit="scene units", Default="0", Keys=Scalar, Meaning="Vertical translation of the plane origin."]
  attribute double translateY;
  [Xml="translate-z", Unit="scene units", Default="0", Keys=Scalar, Meaning="Depth translation of the plane origin."]
  attribute double translateZ;
  [Xml="rotate-x", Unit="degrees", Default="0", Keys=Scalar, Meaning="Signed angle about the x axis."]
  attribute double rotateX;
  [Xml="rotate-y", Unit="degrees", Default="0", Keys=Scalar, Meaning="Signed angle about the y axis."]
  attribute double rotateY;
  [Unit="degrees", Default="0", Keys=Scalar, Meaning="In-plane angle, clockwise in default scene coordinates."]
  attribute double rotate;
  [Order="Document order over transparent black in plane-local coordinates.", Meaning="Level 1 artwork on this surface."]
  readonly attribute FrozenArray<Drawable> drawables;
};

// Geometry.

[Xml="circle", Title="Circle", Spec="boxed-geometry.md#size-registration-and-offset", Parents="shape",
 Summary="Define a circular contour in a registered local box.",
 Meaning="A circle's registration box has width and height equal to twice its radius. The default registration places the center at the local origin."]
interface Circle : Geometry {
  [Unit="local units", Required, Keys=Scalar, Meaning="Nonnegative circle radius. Zero produces no filled area."]
  attribute double r;
};

Circle includes Registration;

[Xml="ellipse", Title="Ellipse", Spec="boxed-geometry.md#size-registration-and-offset", Parents="shape",
 Summary="Define an oval contour in a registered local box.",
 Meaning="An ellipse's registration box is twice the horizontal radius wide and twice the vertical radius high."]
interface Ellipse : Geometry {
  [Unit="local units", Required, Keys=Scalar, Meaning="Nonnegative horizontal radius. Zero produces no filled area."]
  attribute double rx;
  [Unit="local units", Required, Keys=Scalar, Meaning="Nonnegative vertical radius. Zero produces no filled area."]
  attribute double ry;
};

Ellipse includes Registration;

[Xml="line", Title="Line", Spec="graphics.md#shapes", Parents="shape",
 Summary="Connect two authored endpoints with a straight open contour.",
 Meaning="A line starts at (x1, y1) and ends at (x2, y2). Use a stroke to paint the resulting segment."]
interface Line : Geometry {
  [Unit="local units", Required, Keys=Scalar, Meaning="Horizontal coordinate of the first endpoint."]
  attribute double x1;
  [Unit="local units", Required, Keys=Scalar, Meaning="Vertical coordinate of the first endpoint."]
  attribute double y1;
  [Unit="local units", Required, Keys=Scalar, Meaning="Horizontal coordinate of the second endpoint."]
  attribute double x2;
  [Unit="local units", Required, Keys=Scalar, Meaning="Vertical coordinate of the second endpoint."]
  attribute double y2;
};

[Title="Points", Summary="Supply vertices in traversal order.", Spec="graphics.md#shapes", Meaning="A point list supplies ordered local coordinates for straight contour segments."]
interface mixin Points {
  [Required, Grammar="Whitespace-separated x,y pairs of finite local coordinates.", Keys=PointList, Meaning="Authored vertices. An empty list gives no bounds or contour.", Constraint="Continuous segments require the same number of pairs. A held key may change the number of vertices."]
  attribute DOMString points;
};

[Xml="polyline", Title="Polyline", Spec="graphics.md#shapes", Parents="shape",
 Summary="Follow successive local vertices with straight segments.",
 Meaning="A polyline connects its points in source order and leaves the contour open."]
interface Polyline : Geometry {
  [Order="Independent of its position among the geometry's children.", Spec="skinning.md#the-skin-element", Meaning="Move the points with weighted bone groups."]
  readonly attribute Skin? skin;
};

Polyline includes Points;

[Xml="polygon", Title="Polygon", Spec="graphics.md#shapes", Parents="shape",
 Summary="Connect local vertices into a closed contour.",
 Meaning="A polygon follows its points in order and closes from the last point back to the first."]
interface Polygon : Geometry {
  [Order="Independent of its position among the geometry's children.", Spec="skinning.md#the-skin-element", Meaning="Move the points with weighted bone groups."]
  readonly attribute Skin? skin;
};

Polygon includes Points;

enum FillRule { "nonzero", "evenodd" };

[Xml="path", Title="Path", Spec="graphics.md#path-data", Parents="shape",
 Summary="Describe editable contours using SVG path commands.",
 Meaning="A path can carry curves, arcs and multiple subpaths. Its winding rule determines filled regions."]
interface Path : Geometry {
  [Required, Grammar="SVG 2 XML path data", Keys=Path, Meaning="Absolute or relative commands, with implicit repetition admitted.", Constraint="Continuous key segments require matching expanded commands and coordinate modes. For arc flags, any nonzero interpolated value is true."]
  attribute DOMString d;
  [Xml="fill-rule", Default="nonzero", Keys=Hold, Meaning="Winding rule for the path interior. The rule also applies when this path supplies a filled mask or boolean region."]
  attribute FillRule fillRule;
  [Order="Independent of its position among the geometry's children.", Spec="skinning.md#the-skin-element", Meaning="Move the points with weighted bone groups.", Constraint="A skinned d uses absolute M, L, C, Q and Z commands only."]
  readonly attribute Skin? skin;
};

[Xml="skin", Title="Skin", Spec="skinning.md#the-skin-element", Parents="path polyline polygon mesh",
 Summary="Bend a contour or mesh by moving its points with weighted bone groups.",
 Meaning="The `<skin>` element names groups as bones and gives each contour point or mesh vertex a weight for each bone. At each instant a point moves by the weighted motion of its bones since their authored rest pose. The art is drawn once, at rest, and the bones bend it.",
 Constraint="At most one skin per contour or mesh. It has no children and takes no track. The skinned `d` or `points` takes no track. Morph targets may set it, and the skin moves the blended points. A skinned `d` uses absolute `M`, `L`, `C`, `Q` and `Z` commands only. A bone is a group on the same timeline, outside every shape, and neither it nor its ancestors carry a locator."]
interface Skin {
  [Required, Grammar="One or more group IDs separated by whitespace, each listed once", Meaning="The bone groups. Their order gives the weight columns."]
  attribute DOMString bones;
  [Grammar="Finite nonnegative numbers separated by whitespace or commas", Default="1 for every point when bones names one group", Spec="skinning.md#weights", Meaning="One row per contour point (including controls) or mesh vertex, in source order, and one column per bone.", Constraint="Required with two or more bones. Each row sums to 1 within 0.001 and is then divided by its sum."]
  attribute DOMString weights;
};

enum BooleanOperation { "union", "intersection", "subtraction", "exclusion" };

[Xml="boolean", Title="Boolean", Spec="graphics.md#boolean-geometry", Parents="shape",
 Summary="Combine editable operand shapes into one closed region.",
 Meaning="A boolean uses its operands' transformed geometry. The enclosing shape paints the resulting region.",
 Constraint="Use the closed regions admitted by the boolean contract. An operand's paints, appearance effects and attachments do not affect that region."]
interface BooleanGeometry : Geometry {
  [Xml="type", Required, Keys=Hold, Meaning="Choose union, intersection, ordered subtraction or odd-parity exclusion."]
  attribute BooleanOperation operation;
  [Min="2", Order="Document order. Subtraction removes all later regions from the first operand.", Meaning="Shapes supplying the input regions."]
  readonly attribute FrozenArray<Shape> operands;
};

// Paint, stroke and mask.

enum PaintBlend { "normal", "multiply", "screen" };
enum StrokeAlignment { "center", "inside", "outside" };
enum StrokeCap { "butt", "round", "square" };
enum StrokeJoin { "miter", "round", "bevel" };
enum BrushKind { "stretch", "stretch-progressive", "scatter" };
enum BrushOverlap { "accumulate", "max" };
enum GradientKind { "linear", "radial", "sweep", "diamond" };
enum GradientCoordinates { "userSpaceOnUse" };
enum MaskKind { "geometry", "alpha", "luminance" };

[Xml="fill", Title="Fill", Spec="graphics.md#paint", Parents="shape span",
 Summary="Apply a stack of paints to the interior or to a span's assigned glyphs.",
 Meaning="A fill paints the shape's interior. Under a span it supplies the local stack for glyphs assigned to that span.",
 Constraint="A shape has at most one fill. A span's fill replaces its inherited stack for the span's range. Descendant spans can supply their own. [Span paint order](../../spec/text.md#appearance-and-editing)"]
interface Fill {
  [Min="1", Order="Document order, bottom to top.", Meaning="Paint layers applied through the operation's coverage."]
  readonly attribute FrozenArray<Paint> paints;
};

[Xml="stroke", Title="Stroke", Spec="graphics.md#paint", Parents="shape",
 Summary="Expand a shape's contour into an independently painted band.",
 Meaning="A stroke paints the owning shape's contour with its own width, styling, optional trim, optional brush and paint stack. The shape can have several strokes.",
 Constraint="Inside and outside alignment occupy one side of a simple closed contour. Open contours use centered alignment. A trim selects coverage for this stroke alone. A brush draws artwork in place of the band, and caps and joins then have no effect."]
interface Stroke {
  [Xml="stroke-width", Unit="local units", Required, Keys=Scalar, Meaning="Nonnegative width. Zero gives no coverage."]
  attribute double width;
  [Xml="stroke-align", Default="center", Keys=Hold, Meaning="Place the band across, inside or outside the contour."]
  attribute StrokeAlignment alignment;
  [Xml="stroke-linecap", Default="butt", Keys=Hold, Meaning="Shape of the endpoint at an open end, including an end created by trim."]
  attribute StrokeCap linecap;
  [Xml="stroke-linejoin", Default="miter", Keys=Hold, Meaning="Shape of a join between segments."]
  attribute StrokeJoin linejoin;
  [Xml="stroke-miterlimit", Unit="ratio", Default="4", Keys=Scalar, Meaning="Maximum miter ratio. A miter beyond this limit becomes a bevel."]
  attribute double miterLimit;
  [Xml="stroke-profile-widths", Grammar="One or more whitespace-separated nonnegative numbers", Keys=Hold, Spec="brush-strokes.md#width-along-a-piece", Constraint="Requires stretch or stretch-progressive.", Meaning="Level 2. Widths along each fitted piece, as multiples of the stroke width. With stretch-progressive, the profile stays on the complete contour. The width is linear between positions and holds beyond the first and the last."]
  attribute DOMString profileWidths;
  [Xml="stroke-profile-positions", Grammar="Whitespace-separated numbers from 0 to 1 in order", Keys=Hold, Spec="brush-strokes.md#width-along-a-piece", Constraint="One for each width. Without positions the widths are spaced evenly from 0 to 1.", Meaning="Level 2. The fraction of each fitted length at which each profile width applies."]
  attribute DOMString profilePositions;
  [Min="1", Order="Document order, bottom to top.", Meaning="Paints clipped to the expanded and potentially trimmed stroke."]
  readonly attribute FrozenArray<Paint> paints;
  [Order="Independent of its position among paints.", Spec="contour-trim.md#directed-contour-and-distance", Meaning="Select an interval on the contour for this stroke."]
  readonly attribute Trim? trim;
  [Order="Independent of its position among paints.", Spec="brush-strokes.md#pieces", Meaning="Draw the pieces of contour this stroke keeps with artwork in place of its band, caps and joins."]
  readonly attribute Brush? brush;
};

[Xml="trim", Title="Trim", Spec="contour-trim.md#directed-contour-and-distance", Parents="stroke",
 Summary="Select a drawn distance interval for one stroke.",
 Meaning="Trim measures along sampled geometry in its authored contour direction, through subpaths in order. The fill and sibling strokes keep their original geometry.",
 Constraint="Open and compound contours use positions in [0, 1]. A single closed contour uses signed unwrapped laps. With stretch-progressive a nonempty interval must stay within the original lap. An end at or before the start produces no stroke coverage. Diagnose trim on text or boolean geometry."]
interface Trim {
  [Unit="fraction of total local contour length", Required, Keys=Scalar, Meaning="Start of the selected interval."]
  attribute double start;
  [Unit="fraction of total local contour length", Required, Keys=Scalar, Meaning="End of the selected interval."]
  attribute double end;
};

[Xml="brush", Title="Brush", Spec="brush-strokes.md#fitting-the-artwork", Parents="stroke",
 Summary="Draw a stroke with artwork laid along the contour it keeps.",
 Meaning="A brush replaces the stroke's band, caps and joins with artwork from a file. The stroke's trim selects the pieces of contour, its width sets how far the artwork reaches across them, and its paint stack colors the result.",
 Constraint="A stroke has at most one brush. A brushed stroke is centered on its contour. Diagnose a brush on text or boolean geometry."]
interface Brush {
  [Xml="type", Required, Keys=Hold, Spec="brush-strokes.md#progressive-reveal", Meaning="Stretch fits artwork to each trimmed piece. Level 2 adds stretch-progressive to reveal a fixed fit on each full contour and scatter to select whole copies by their centers."]
  attribute BrushKind brushKind;
  [Required, Grammar="Asset reference relative to the declaring document", Spec="brush-strokes.md#the-artwork", Meaning="Path to the artwork file. A brush reads it as a box and the ink inside the box, and never its colors. At Level 1 the one accepted file type is an SVG file of filled paths with an explicit width and height. Level 2 also accepts a PNG image read by its alpha as tonal ink."]
  attribute DOMString href;
  [Unit="local units", Keys=Scalar, Spec="brush-strokes.md#scattered-copies", Constraint="Positive. Author it wherever the type samples to scatter. Unused by either stretch type.", Meaning="Level 2. Distance along the original contour between successive centers, independent of stroke width."]
  attribute double spacing;
  [Default="0", Unit="local units", Keys=Scalar, Spec="brush-strokes.md#scattered-copies", Constraint="Finite and signed. No effect on either stretch type.", Meaning="Level 2. Shift copy centers along the original contour. Positive values move forward. Interpolate the displacement before reducing it by the spacing."]
  attribute double phase;
  [Default="none", Keys=Hold, Spec="brush-strokes.md#scattered-copies", Constraint="No effect on either stretch type.", Meaning="Level 2. Auto turns each scattered copy to face along the contour."]
  attribute Facing orient;
  [Default="accumulate", Keys=Hold, Spec="brush-strokes.md#overlap-of-scattered-copies", Constraint="Applies only to scatter. Both stretch types keep the largest tone.", Meaning="Level 2. Combine copy alpha by source-over or keep the largest alpha, then apply the stroke paint once."]
  attribute BrushOverlap overlap;
  [Grammar="Unsigned decimal integer from 0 to 4294967295", Default="0", Keys=Hold, Spec="brush-strokes.md#seeded-variation", Meaning="Level 2. Choose the repeatable sizes and angles of scattered copies. Change the seed to choose a different arrangement."]
  attribute DOMString seed;
  [Xml="size-variation", Unit="fraction", Default="0", Keys=Scalar, Spec="brush-strokes.md#seeded-variation", Constraint="From 0 to 1.", Meaning="Level 2. Maximum fractional change in the size of each scattered copy. Changing size leaves its angle and center alone."]
  attribute double sizeVariation;
  [Xml="angle-variation", Unit="degrees", Default="0", Keys=Scalar, Spec="brush-strokes.md#seeded-variation", Constraint="Nonnegative.", Meaning="Level 2. Maximum rotation of a scattered copy in either direction relative to its facing."]
  attribute double angleVariation;
  [Grammar="One or two whitespace-separated nonnegative numbers", Unit="artwork units", Keys=Hold, Spec="brush-strokes.md#protected-ends", Constraint="The slices leave part of the artwork between them. No effect while the type is scatter.", Meaning="Level 2. Lengths of artwork measured in from its start and its end that keep their proportions while the middle stretches. One value slices both ends."]
  attribute DOMString slice;
};

[Xml="paint", Title="Paint", Spec="graphics.md#paint", Parents="fill stroke",
 Summary="Add one typed value to a fill or stroke's paint stack.",
 Meaning="Use each paint for a single solid, image, or gradient. Its position in the stack determines which layers are beneath it."]
interface Paint {
  [Xml="blend-mode", Default="normal", Keys=Hold, Meaning="Blend this layer into the paint below. The bottom paint's mode composites the assembled stack into its destination."]
  attribute PaintBlend blendMode;
  [Order="Exactly one value.", Meaning="Choose the source of this paint layer."]
  readonly attribute (Solid or ImagePaint or Gradient) value;
};

[Xml="solid", Title="Solid", Spec="graphics.md#paint", Parents="paint",
 Summary="Use one RGBA color throughout a paint's coverage.",
 Meaning="A solid paint contributes a single color and its authored alpha through the selected operation's coverage."]
interface Solid {
  [Required, Grammar="#RRGGBBAA", Keys=Color, Meaning="Eight hexadecimal digits giving encoded sRGB followed by linear alpha."]
  attribute DOMString color;
};

[Xml="image", Title="Image", Spec="graphics.md#paint", Parents="paint",
 Summary="Paint a shape with PNG, JPEG, static WebP, single-image GIF or static SVG artwork.",
 Meaning="An image paint centers and scales a still image to cover the local geometry bounds. Its painted alpha can supply a mask.",
 Constraint="A strict sample needs the referenced resource. A static SVG resolves its own IDs and embedded raster data. With no intrinsic proportions it uses the paint bounds. Scripting, interaction and external asset loading inside the SVG are disabled."]
interface ImagePaint {
  [Required, Grammar="Local still image relative to the declaring document", Spec="still-images.md#resource-and-format", Meaning="Path to a PNG, JPEG, static WebP, single-image GIF or static SVG.", Constraint="Match the suffix to the contents. Animated images, including APNG, are invalid."]
  attribute DOMString href;
  [Grammar="xMidYMid slice", Keys=Hold, Spec="still-images.md#placement-and-color", Meaning="Center the asset and scale it uniformly to cover both axes of the geometry bounds before applying coverage.", Constraint="Omitting the attribute gives the same fit. Other fit values are outside this profile."]
  attribute DOMString preserveAspectRatio;
};

[Xml="gradient", Title="Gradient", Spec="graphics.md#paint", Parents="paint",
 Summary="Map an ordered color ramp into a shape's local coordinates.",
 Meaning="A gradient gives each point a ramp position, then evaluates its ordered stops using straight sRGB channels and alpha.",
 Constraint="Supply the points and positive radii required by the sampled type. A linear gradient requires distinct endpoints. Linear and radial authors explicitly set gradientUnits to userSpaceOnUse."]
interface Gradient {
  [Xml="type", Required, Keys=Hold, Meaning="Choose the geometry that maps local positions onto the ramp."]
  attribute GradientKind gradientKind;
  [Keys=Hold, Meaning="Local coordinates. Required for linear and radial gradients."]
  attribute GradientCoordinates gradientUnits;
  [Unit="local units", Keys=Scalar, Meaning="Center x coordinate, required for radial, sweep and diamond gradients."]
  attribute double cx;
  [Unit="local units", Keys=Scalar, Meaning="Center y coordinate, required for radial, sweep and diamond gradients."]
  attribute double cy;
  [Unit="local units", Keys=Scalar, Meaning="Positive radius, required for a radial gradient."]
  attribute double r;
  [Unit="local units", Keys=Scalar, Meaning="Positive horizontal radius, required for a diamond gradient."]
  attribute double rx;
  [Unit="local units", Keys=Scalar, Meaning="Positive vertical radius, required for a diamond gradient."]
  attribute double ry;
  [Unit="local units", Keys=Scalar, Meaning="Horizontal coordinate of the first endpoint, required for a linear gradient."]
  attribute double x1;
  [Unit="local units", Keys=Scalar, Meaning="Vertical coordinate of the first endpoint, required for a linear gradient."]
  attribute double y1;
  [Unit="local units", Keys=Scalar, Meaning="Horizontal coordinate of the second endpoint, required for a linear gradient."]
  attribute double x2;
  [Unit="local units", Keys=Scalar, Meaning="Vertical coordinate of the second endpoint, required for a linear gradient."]
  attribute double y2;
  [Order="Document order. Effective offsets never decrease, and later stops win at a shared position.", Meaning="Zero stops give transparent paint. One stop gives a consistent color across the ramp."]
  readonly attribute FrozenArray<Stop> stops;
};

[Xml="stop", Title="Stop", Spec="graphics.md#paint", Parents="gradient",
 Summary="Define one color and position on a gradient ramp.",
 Meaning="A stop owns its position and color independently. Animation never sorts the authored stop children."]
interface Stop {
  [Unit="fraction of ramp length", Required, Keys=Scalar, Meaning="Authored position from zero to one. The effective value is at least the previous effective position."]
  attribute double offset;
  [Xml="stop-color", Required, Grammar="#RRGGBBAA", Keys=Color, Meaning="Eight hexadecimal digits giving encoded sRGB followed by linear alpha."]
  attribute DOMString stopColor;
};

[Xml="mask", Title="Mask", Spec="graphics.md#mask-on-a-shape", Parents="shape group sequence",
 Summary="Limit a drawable's assembled picture with one local source shape or mesh.",
 Meaning="The nested shape or mesh supplies geometry, alpha or luminance coverage. The mask applies once in the owning drawable's coordinates. It occupies no paint slot."]
interface Mask {
  [Xml="type", Required, Keys=Hold, Meaning="Geometry uses the transformed filled region. Alpha uses rendered opacity. Luminance multiplies rendered alpha by weighted straight sRGB brightness."]
  attribute MaskKind maskKind;
  [Order="The source participates only through the selected coverage rule.", Spec="painted-meshes.md#masks-and-clips", Meaning="One local source. A geometry mask reads the union of mesh triangles. Alpha and luminance masks read the painted source including opacity."]
  readonly attribute (Shape or Mesh) source;
};

// Source effects, backdrop effects, and shadows.

[Xml="filter", Title="Filter", Spec="filters.md", Parents="shape group sequence camera",
 Summary="Process an assembled drawable through ordered image operations.",
 Meaning="A source filter processes the owner's assembled local picture, before its mask and opacity. A nonempty filter isolates its input even at a sample that has an identity blur. On a camera it processes the scene's finished picture."]
interface Filter {
  [Order="Document order. Each operation receives the preceding operation's entire result.", Spec="filters.md#operations", Meaning="Operations may repeat. An empty list returns its input."]
  readonly attribute FrozenArray<(Blur or DropShadow or InnerShadow)> operations;
  [Status=Provisional, Order="In document order with the other operations.", Spec="filters.md#shaders", Meaning="Operations that an author's own function computes."]
  readonly attribute FrozenArray<Shader> shaders;
};

[Xml="backdrop-filter", Title="Backdrop filter", Spec="filters.md#backdrop-blur", Parents="shape group sequence",
 Summary="Blur accumulated paint at a drawable's position in its parent scope.",
 Meaning="A backdrop filter samples earlier paint in its parent scope. The owner can paint its own content and carry an independent source filter.",
 Constraint="A group or sequence requires an explicit mask. A shape can use its filled geometry as the default aperture. A shape mask further limits the effect within that filled geometry. The declaration's position among the owner's children has no effect on evaluation order."]
interface BackdropFilter {
  [Order="Applied to earlier paint before the owner paints its own picture.", Meaning="One blur determines the backdrop kernel."]
  readonly attribute Blur blur;
};

[Title="Gaussian blur", Summary="Share the Gaussian radius parameter across blur and shadow operations.", Spec="filters.md#operations", Meaning="The Gaussian uses a standard deviation in the owning drawable's local units."]
interface mixin GaussianBlur {
  [Unit="local units", Default="0", Keys=Scalar, Meaning="Nonnegative Gaussian standard deviation. Zero copies the input to the blur stage."]
  attribute double sigma;
};

[Xml="blur", Title="Blur", Spec="filters.md#operations", Parents="filter backdrop-filter",
 Summary="Apply one isotropic Gaussian convolution.",
 Meaning="Under a source filter, blur the previous image in premultiplied linear sRGB with transparent black beyond its image. Under a backdrop filter, read accumulated paint using the parent scope's sampling boundary.",
 Constraint="A source filter admits repeated blur steps. A backdrop filter requires exactly one. [Backdrop blur](../../spec/filters.md#backdrop-blur)"]
interface Blur {};

Blur includes GaussianBlur;

[Title="Shadow style", Summary="Set local shadow offsets and tint.", Spec="filters.md#operations", Meaning="Offsets are signed. A tint includes encoded sRGB color and alpha."]
interface mixin ShadowStyle {
  [Unit="local units", Default="0", Keys=Scalar, Meaning="Horizontal displacement, positive to the right."]
  attribute double dx;
  [Unit="local units", Default="0", Keys=Scalar, Meaning="Vertical displacement, positive down."]
  attribute double dy;
  [Required, Grammar="#RRGGBBAA", Keys=Color, Meaning="Required shadow tint in encoded sRGB with linear alpha. The filter converts the sampled color to its working space."]
  attribute DOMString color;
};

[Xml="drop-shadow", Title="Drop shadow", Spec="filters.md#operations", Parents="filter",
 Summary="Composite the input above a tinted, offset blur of its alpha.",
 Meaning="A drop shadow blurs and offsets the input alpha, tints it, then composites the input above it. The next filter operation receives both."]
interface DropShadow {};

DropShadow includes GaussianBlur;
DropShadow includes ShadowStyle;

[Xml="inner-shadow", Title="Inner shadow", Spec="filters.md#operations", Parents="filter",
 Summary="Tint the previous image inside its alpha silhouette.",
 Meaning="An inner shadow uses offset blurred alpha to shade the previous image along its inner edges. Every input pixel retains its alpha."]
interface InnerShadow {};

InnerShadow includes GaussianBlur;
InnerShadow includes ShadowStyle;

[Xml="shader", Title="Shader", Status=Provisional, Spec="filters.md#shaders", Parents="filter",
 Summary="Repaint the input with a WGSL function of your own.",
 Meaning="The linked file declares a function named effect. It receives a point, the color there and one value for each control, and returns the new color. The next filter operation receives the whole result.",
 Constraint="Belongs to a source filter. A backdrop filter takes one blur. Every unqualified attribute has to be one of those below. [What a shader cannot do](../../spec/filters.md#what-a-shader-cannot-do)"]
interface Shader {
  [Required, Grammar="Local reference to a .wgsl file, relative to the declaring document", Spec="filters.md#the-shader-file", Meaning="Path to a UTF-8 file of WGSL. A document reader checks the reference without opening the file."]
  attribute DOMString href;
  [Order="Found by name. Their order has no effect.", Spec="filters.md#controls", Meaning="One for each control of the function."]
  readonly attribute FrozenArray<Param> controls;
};

[Xml="param", Title="Shader control", Status=Provisional, Spec="filters.md#controls", Parents="shader",
 Summary="Give one control of a shader its value.",
 Meaning="A control is an input of the shader's function after the point and the color. Key its value to make the shader move.",
 Constraint="Every unqualified attribute has to be one of those below."]
interface Param {
  [Required, Grammar="Name that WGSL allows for an input", Constraint="Once in a shader. p, color, source and bounds are taken, and so are all names that begin with nothing_.", Meaning="Name of the control in the shader file."]
  attribute DOMString name;
  [Required, Grammar="Finite number or #RRGGBBAA", Keys=Control, Constraint="Every key gives the same kind of value as the base.", Meaning="A number for an f32 control or a color for a vec4f control."]
  attribute DOMString value;
};

enum ShadowInset { "false", "true" };

[Xml="box-shadow", Title="Box shadow", Spec="filters.md#outer-box-shadows", Parents="shape",
 Summary="Cast an independent shadow from sampled rectangle geometry.",
 Meaning="A box shadow uses the shape's rounded rectangle as its caster. A shape may have multiple box shadows, including on a rectangle with no fill.",
 Constraint="Requires rectangle geometry. Outer shadows paint behind the fill. Inset shadows paint after the fill and before every stroke. Paint in document order within each kind."]
interface BoxShadow {
  [Default="false", Keys=Hold, Spec="filters.md#inset-box-shadows", Meaning="True shades inside the rectangle. False casts outside the rectangle."]
  attribute ShadowInset inset;
  [Unit="local units", Default="0", Keys=Scalar, Meaning="Positive spread grows an outer caster or shrinks an inset opening. Negative spread reverses the adjustment."]
  attribute double spread;
};

BoxShadow includes GaussianBlur;
BoxShadow includes ShadowStyle;

// Editable text and font layout.

enum TextDirection { "ltr", "rtl" };
enum TextAnchor { "start", "middle", "end" };

[Title="Text copy", Summary="Replace authored literal copy with held keys on a leaf text owner.", Spec="text.md#content-and-ownership", Meaning="A text or span that contains no child spans can key its direct character data."]
interface mixin TextCopy {
  [Target, Grammar="Literal Unicode character data", Default="direct character data", Keys=Hold, Meaning="Replace the copy at the key's time. In an XML key value, write LF and tab as character references.", Constraint="A track requires an owner with no child spans. The base is the concatenated direct character data after XML processing."]
  attribute DOMString value;
};

[Xml="text", Title="Text", Spec="text.md#content-and-ownership", Parents="shape",
 Summary="Lay out editable Unicode copy as glyph geometry for a shape.",
 Meaning="A text element owns paragraph settings and copy. It contributes glyph outlines to the owning shape. Direct copy and child spans join without extra separators.",
 Constraint="Character data beside span or animation children, including indentation, is significant. Resolve [font input and fallback](../../spec/fonts.md#face-selection-and-fallback) before sampling geometry or paint."]
interface TextGeometry : Geometry {
  [Unit="local units", Default="0", Keys=Scalar, Spec="text.md#typeface-and-paragraph", Meaning="Horizontal anchor for each line."]
  attribute double x;
  [Unit="local units", Default="0", Keys=Scalar, Spec="text.md#typeface-and-paragraph", Meaning="Vertical position of the first alphabetic baseline."]
  attribute double y;
  [Xml="font-family", Required, Grammar="One nonempty family name", Keys=Hold, Spec="fonts.md#authored-request", Meaning="Requested family resolved in the sample's font environment."]
  attribute DOMString fontFamily;
  [Xml="font-size", Unit="local units", Required, Keys=Scalar, Spec="text.md#typeface-and-paragraph", Meaning="Positive em size."]
  attribute double fontSize;
  [Xml="font-weight", Grammar="Exact integer from 1 to 1000", Default="400", Keys=Hold, Spec="fonts.md#authored-request", Meaning="Requested face weight."]
  attribute DOMString fontWeight;
  [Xml="text-anchor", Default="start", Keys=Hold, Spec="text.md#typeface-and-paragraph", Meaning="Align each line's advance at x. Start anchors the left edge in LTR and the right edge in RTL. End anchors the opposite edge. Middle anchors the midpoint."]
  attribute TextAnchor textAnchor;
  [Default="ltr", Keys=Hold, Spec="text.md#typeface-and-paragraph", Meaning="Paragraph base direction for bidirectional layout."]
  attribute TextDirection direction;
  [Xml="inline-size", Unit="local units", Default="natural line width", Keys=Scalar, Spec="text.md#typeface-and-paragraph", Meaning="Positive available width for soft wrapping.", Constraint="A track requires an authored finite width."]
  attribute double inlineSize;
  [Xml="line-height", Unit="local units", Default="1.2 times the sampled text font size", Keys=Scalar, Spec="text.md#typeface-and-paragraph", Meaning="Positive distance between successive baselines."]
  attribute double lineHeight;
  [Order="Document order interleaved with literal character data.", Meaning="Editable copy ranges that can supply a local style."]
  readonly attribute FrozenArray<Span> spans;
};

TextGeometry includes TextCopy;

[Xml="span", Title="Span", Spec="text.md#content-and-ownership", Parents="text span",
 Summary="Own a stable text range with optional local style and copy keys.",
 Meaning="A span keeps its authored range through reflow. Nested spans inherit each font field from the nearest specified ancestor independently.",
 Constraint="Literal copy, including spaces beside elements, is significant. A span's paint boundary does not break shaping. Diagnose a shaped cluster crossing differently assigned fills. [Span appearance](../../spec/text.md#appearance-and-editing)"]
interface Span {
  [Xml="font-family", Grammar="One nonempty family name", Default="inherit sampled family", Keys=Hold, Spec="fonts.md#authored-request", Meaning="Override the requested family on this range."]
  attribute DOMString fontFamily;
  [Xml="font-size", Unit="local units", Default="inherit sampled size", Keys=Scalar, Spec="text.md#typeface-and-paragraph", Meaning="Override this range's positive em size."]
  attribute double fontSize;
  [Xml="font-weight", Grammar="Exact integer from 1 to 1000", Default="inherit sampled weight", Keys=Hold, Spec="fonts.md#authored-request", Meaning="Override the requested face weight on this range."]
  attribute DOMString fontWeight;
  [Order="Document order interleaved with literal character data.", Meaning="Nested text ranges."]
  readonly attribute FrozenArray<Span> spans;
  [Order="Apply stacks in their owning spans' preorder, after the shape fill and before the shape strokes.", Spec="text.md#appearance-and-editing", Meaning="Local paint stack. When absent, use the nearest enclosing span fill or the shape fill."]
  readonly attribute Fill? fill;
};

Span includes TextCopy;

// Composition and property tracks.

[Xml="sequence", Title="Sequence", Spec="sequences.md#sequence", Parents="scene group sequence shape", TrialParents="plane",
 DefaultOverride="blendMode=normal", ValuesOverride="blendMode=normal,multiply,screen",
 Summary="Place referenced media or inline artwork on a parent timeline.",
 Meaning="A sequence places one source for a bounded interval and maps its local time independently. Placement tracks, mask and filter use the parent clock. Its contents use mapped source time.",
 Constraint="When href is present, omit inline drawables. A backdrop filter requires an explicit mask. Locator kinds are mutually exclusive, with u and v counting as a single kind. An exact second value uses an integer, decimal, or integer fraction with a positive denominator."]
interface Sequence : Drawable {
  [Required, Grammar="Integer frames with f, or exact seconds with s", Meaning="Start on the placement's parent clock. Resolve frame counts at the enclosing scene's authored rate."]
  attribute DOMString begin;
  [Required, Grammar="Integer frames with f, or exact seconds with s", Meaning="Positive duration on the parent clock. The sequence is inactive at its end boundary."]
  attribute DOMString dur;
  [Xml="source-start", Required, Grammar="Exact seconds with s", Meaning="Source instant at the placement's beginning. Seconds can be an integer, decimal, or integer fraction."]
  attribute DOMString sourceStart;
  [Grammar="Asset reference relative to the declaring document", Meaning="Optional referenced audio, footage or scene. Omit for inline content."]
  attribute DOMString href;
  [Unit="linear amplitude factor", Default="1", Keys=Scalar, Spec="sequences.md#audio-sampling-and-mixing", Meaning="Nonnegative per-channel gain before mixing into the parent. One leaves amplitude unchanged."]
  attribute double gain;
  [Order="Takes no drawing slot. Resolve on the source clock, including history before the in-point.", Spec="performances.md#saved-performances", Meaning="Parameter values and action delays for this copy alone.", Constraint="Requires href naming a .nothing scene."]
  readonly attribute Performance? performance;
  [Order="Increasing order within the inline scope, then document order. Resolve these children on the mapped source clock.", Meaning="Inline source drawables, allowed only without href."]
  readonly attribute FrozenArray<(Drawable or Mesh or Warp)> drawables;
  [Order="Document order of every ik on the source timeline: chains solve in that order. Declarations occupy no paint slot.", Spec="inverse-kinematics.md#the-ik-element", Meaning="Two-bone chains whose first bone is an inline child group, allowed only without href."]
  readonly attribute FrozenArray<Ik> chains;
  [Order="Document order of their bones' groups on the source timeline: within each step, spring bones update in that order, parents first. Declarations occupy no paint slot.", Spec="springs.md#the-spring-element", Meaning="Springs whose first bone is an inline child group, allowed only without href."]
  readonly attribute FrozenArray<Spring> springs;
};

enum TrackFill { "remove", "freeze" };
enum KeyEase { "hold", "linear", "spline" };

[Xml="action", Title="Action", Spec="performances.md#actions", Parents="scene",
 Summary="Play a set of property tracks on a shared local clock.",
 Meaning="An action gives a gesture a name and duration. Each participating track stays on its property owner and names the action. Change one play time to move the entire gesture.",
 Constraint="Requires a scene frame rate. Keep each [participating track](./animate.md#action) on its property owner on the scene’s 2D timeline. Local keys and their track repeats must fit within the action duration. An action does not retime the simulation clock, camera, sequences or audio. Host metadata requires a namespace."]
interface Action {
  [Required, Grammar="Nonempty ASCII letters, digits, underscores or hyphens", Meaning="Case-sensitive name unique among this scene's actions. Action IDs use a separate scope."]
  attribute DOMString id;
  [Required, Grammar="Positive integer frames with f, or positive exact seconds with s", Meaning="Length of one iteration before play rate and repeats."]
  attribute DOMString dur;
  [Min="1", Order="For equal activation times on the same track, the later play in document order applies last.", Meaning="Occurrences of this action on the scene clock."]
  readonly attribute FrozenArray<Play> plays;
};

[Xml="play", Title="Play", Spec="performances.md#actions", Parents="action",
 Summary="Schedule one occurrence of an action.",
 Meaning="A play starts the action at a scene instant. Its rate and repeat count set the playing time. Its fades apply once across all repeats to the properties that support fading.",
 Constraint="The sum of the two fades must fit in the playing time after rate and repeats. A frozen play cannot fade out. Held-only opacity switches immediately. See [priority and transitions](../../spec/performances.md#priority-and-transitions) for properties that blend. A play has no children. Host metadata requires a namespace."]
interface Play {
  [Required, Grammar="Integer frames with f, or exact seconds with s", Meaning="Start on the scene clock. A saved action delay shifts this start for one placement."]
  attribute DOMString begin;
  [Grammar="Positive integer or ratio of positive integers", Default="1", Meaning="Local action time per unit of scene time. A rate of 2 plays twice as fast."]
  attribute DOMString rate;
  [Grammar="Positive integer", Default="1", Meaning="Number of iterations of the whole action. Each interior boundary returns to local time zero."]
  attribute DOMString repeatCount;
  [Default="remove", Meaning="Remove releases the play at its end. Freeze samples the action at its duration. A track must also freeze to hold its final value."]
  attribute TrackFill fill;
  [Xml="fade-in", Grammar="Nonnegative scene frames with f, or exact nonnegative seconds with s", Default="0s", Meaning="Time to ramp influence linearly from zero to one, starting at the play's beginning."]
  attribute DOMString fadeIn;
  [Xml="fade-out", Grammar="Nonnegative scene frames with f, or exact nonnegative seconds with s", Default="0s", Meaning="Time to ramp influence linearly from one to zero, ending at the play's release."]
  attribute DOMString fadeOut;
};

[Xml="performance", Title="Performance", Spec="performances.md#saved-performances", Parents="sequence",
 Summary="Direct one placement of a shared scene.",
 Meaning="A performance supplies parameter values and action delays to the immediately referenced scene. Its frame addresses use the source rate. It leaves the enclosing scene's rig vocabulary unchanged.",
 Constraint="The sequence must reference a .nothing scene. Supply one assignment per control or delay. A [parameter](../../spec/parameters.md#the-range) is a morph with both min and max and no drive, combine or spring supplying its weight. Keyframes are optional. A performance has no children. Host metadata requires a namespace."]
interface Performance {
  [Required, Grammar="Whitespace-separated assignments. Write ID=VALUE, ID= followed by one or more comma-separated VALUE@TIME samples, or ID.delay=TIME.", Meaning="Hold a value, interpolate a recording linearly or delay all plays of one action. For example, `blink=0@0f,1@8f` closes this bird’s eye over eight source frames. Host values override saved values, which override authored keys.", Constraint="Supply at least one assignment. Recorded times increase strictly. Action delays are nonnegative. Resolve assignments in the immediate source even when a host overrides them."]
  attribute DOMString inputs;
};

[Xml="animate", Title="Animate", Spec="animation.md#authoring", Parents="property",
 Summary="Key one property on the enclosing XML element.",
 Meaning="A property track is a direct child of the element that owns the value. Tracks add no paint or mixing slot. Base evaluation uses the authored value or its defined default.",
 Constraint="The selected property needs a valid base. Some bases are mandatory even when the property can be omitted without a track. For an ordinary track, activation is its first key time. For each play, add the first local key time divided by the play rate to the delayed play start. Later activations apply last. Break ties by track order, then play order for the same track. A [fading play](../../spec/performances.md#priority-and-transitions) can reveal lower contributions."]
interface Animate {
  [Required, Grammar="Case-sensitive keyable property name on the enclosing owner", Meaning="Select the XML attribute or an animation-only target such as the literal copy value on leaf text."]
  attribute DOMString attributeName;
  [Grammar="Case-sensitive action ID", Spec="performances.md#actions", Meaning="Read keys in local action time. Without a scene action declaration this spelling is opaque host metadata.", Constraint="Only on tracks owned by group, shape, morph, mesh, warp, ik, follow or aim on the scene's 2D timeline."]
  attribute DOMString action;
  [Default="remove", Spec="animation.md#evaluation", Meaning="Remove releases the property when the final iteration finishes. Freeze retains the last value."]
  attribute TrackFill fill;
  [Grammar="Positive integer", Default="1", Spec="animation.md#evaluation", Meaning="Number of iterations. An interior repeat boundary uses the first key again."]
  attribute DOMString repeatCount;
  [Min="2", Order="Strictly increasing resolved instants. Equal times are invalid even with different address forms.", Spec="animation.md#key-addresses", Meaning="The first key starts the track and the last defines the iteration endpoint."]
  readonly attribute FrozenArray<Key> keys;
};

[Xml="key", Title="Key", Spec="animation.md#key-addresses", Parents="animate",
 Summary="Assign a typed value at an exact composition or local action instant.",
 Meaning="A key owns a typed value and one address. Editing the frame rate moves frame-addressed keys in seconds and leaves exact-time keys at their authored instants.",
 Constraint="Supply exactly one of frame and time. Each nonfinal key specifies outgoing ease. The final key carries only address and value."]
interface Key {
  [Grammar="Integer frame index", Meaning="Frame on the owning composition's clock or the track's local action clock. Frame zero is the first frame."]
  attribute DOMString frame;
  [Grammar="Exact integer, decimal, or integer fraction with positive denominator and s suffix", Meaning="Exact seconds on the composition or local action clock, such as 1/24s or 0.5s."]
  attribute DOMString time;
  [Required, Grammar="Target property's grammar, units and range", Meaning="Value at the addressed instant."]
  attribute DOMString value;
  [Spec="animation.md#evaluation", Meaning="Required on each nonfinal key. Hold keeps the left value, linear uses the raw interval fraction, and spline uses a cubic Bézier for that fraction."]
  attribute KeyEase ease;
  [Grammar="Four space-separated Bézier coordinates x1 y1 x2 y2, each in [0, 1]", Spec="animation.md#evaluation", Meaning="Required with spline ease and used only for that outgoing segment."]
  attribute DOMString keySplines;
};

// Shape keys.

[Title="Morph targets", Summary="Blend continuous properties toward absolute values with named weights.", Spec="shape-keys.md#the-morph-target-element",
 Meaning="An element with a property that a target may set admits `morph-target` children. Each target gives values that the element's properties reach at a morph's weight."]
interface mixin MorphTargets {
  [Order="Independent of source order. Targets occupy no paint slot and add no copy.", Meaning="Absolute values for continuous properties of this element, one set per morph and weight."]
  readonly attribute FrozenArray<MorphTarget> morphTargets;
};

Drawable includes MorphTargets;
Mesh includes MorphTargets;
Warp includes MorphTargets;
Rect includes MorphTargets;
Circle includes MorphTargets;
Ellipse includes MorphTargets;
Line includes MorphTargets;
Polyline includes MorphTargets;
Polygon includes MorphTargets;
Path includes MorphTargets;
Stroke includes MorphTargets;
Trim includes MorphTargets;
Gradient includes MorphTargets;
Stop includes MorphTargets;
Blur includes MorphTargets;
DropShadow includes MorphTargets;
InnerShadow includes MorphTargets;
BoxShadow includes MorphTargets;
TextGeometry includes MorphTargets;
Span includes MorphTargets;

[Xml="morph", Title="Morph", Spec="shape-keys.md#the-morph-element", Parents="group",
 Summary="Declare a named weight that blends morph targets.",
 Meaning="The `<morph>` element names a weight on its group. Targets on the group or inside it name the morph and give absolute values that their elements' properties reach at weight 1. The weight blends every target that names it, and extrapolates below 0 and above 1.",
 Constraint="Takes no drawing slot. Its children are tracks on weight, or one drive or combine that gives the weight instead. A driven or combined morph has no weight attribute or track. A spring can also supply the weight as its sole source. Not part of the spatial trial."]
interface Morph {
  [Grammar="Nonempty ASCII letters, digits, underscores, or hyphens", Required, Spec="shape-keys.md#morph-ids", Meaning="Case-sensitive name, unique among groups, cameras, morphs and meshes in the document. Targets name the morph by it."]
  attribute DOMString id;
  [Unit="blend factor", Default="0", Keys=Scalar, Spec="shape-keys.md#evaluating", Meaning="Any finite number, sampled on the declaring group's clock. At 0 each property keeps its basis and at 1 it reaches the target at 1.", Constraint="Absent, with no track, on a morph that holds a drive or combine or receives a spring output. A parameter clamps sampled weights to its declared range."]
  attribute double weight;
  [Spec="parameters.md#the-range", Meaning="Lower bound for a parameter or spring output.", Constraint="Supply both min and max together. An authored weight must lie in range. A driven or combined morph takes no bounds."]
  attribute double min;
  [Spec="parameters.md#the-range", Meaning="Upper bound, strictly greater than min.", Constraint="With both bounds, a morph accepts host and saved inputs unless a drive, combine or spring supplies its weight. Keyframes are optional. Bounds on a spring output only clamp its value."]
  attribute double max;
  [Order="Independent of its position among the morph's children.", Spec="correctives.md#one-source", Meaning="Gives the weight from a joint angle or other weights instead of the weight attribute and its tracks."]
  readonly attribute (Drive or Combine)? source;
};

[Xml="drive", Title="Drive", Spec="correctives.md#the-drive-element", Parents="morph",
 Summary="Drive a morph's weight from the angle between two groups or from another morph's weight.",
 Meaning="The `<drive>` element maps one input through a piecewise-linear curve that clamps at both ends. The input is the wrapped angle from the world x axis of `from` to that of `to`, or the resolved weight of `morph`.",
 Constraint="Carries from, to and angle, or morph and weight-at, with weight in both forms. No children. Static. Targets may set contour geometry, opacity and helper group transforms. They may also set mesh and warp points and draw order."]
interface Drive {
  [Grammar="Group ID", Spec="correctives.md#groups-a-drive-reads", Meaning="The group whose world angle is subtracted. A group of the same timeline, outside every shape, with no locator on it or its ancestors."]
  attribute DOMString from;
  [Grammar="Group ID", Spec="correctives.md#groups-a-drive-reads", Meaning="The group whose world angle is read. A group of the same timeline, outside every shape, with no locator on it or its ancestors."]
  attribute DOMString to;
  [Grammar="Two or more angles in degrees within [-180, 180] separated by whitespace, strictly increasing", Spec="correctives.md#drive-by-an-angle", Meaning="The curve's input angles, paired with weight. The input wraps into (-180, 180]."]
  attribute DOMString angle;
  [Grammar="Morph ID", Spec="correctives.md#drive-by-a-weight", Meaning="The morph whose resolved weight is the input, found by the walk that targets use from the drive's morph's declaring group."]
  attribute DOMString morph;
  [Xml="weight-at", Grammar="Two or more finite numbers separated by whitespace, strictly increasing", Spec="correctives.md#drive-by-a-weight", Meaning="The curve's input weights, paired with weight."]
  attribute DOMString weightAt;
  [Required, Grammar="Finite numbers separated by whitespace, one for each value of angle or weight-at", Spec="correctives.md#the-drive-element", Meaning="The curve's output weights. Below the first input the weight is the first value, and above the last input the last value."]
  attribute DOMString weight;
};

enum CombineOperation { "product", "min" };

[Xml="combine", Title="Combine", Spec="correctives.md#the-combine-element", Parents="morph",
 Summary="Give a morph the product or the smallest of other morphs' weights.",
 Meaning="The `<combine>` element sets its morph's weight to the product or the minimum of the resolved weights it names, unclamped.",
 Constraint="No children. Static. Targets may set contour geometry, opacity and helper group transforms. These limits apply even when every named morph is keyed. They may also set mesh and warp points and draw order."]
interface Combine {
  [Required, Grammar="Two or more morph IDs separated by whitespace. An ID may repeat.", Meaning="The morphs whose resolved weights combine, each found by the walk that targets use from the combine's morph's declaring group."]
  attribute DOMString morphs;
  [Xml="by", Required, Meaning="Multiply the weights, or take the smallest."]
  attribute CombineOperation operation;
};

[Xml="morph-target", Title="Morph target", Spec="shape-keys.md#the-morph-target-element", Parents="shape group sequence rect circle ellipse line polyline polygon path stroke trim gradient stop blur drop-shadow inner-shadow box-shadow text span mesh warp",
 Summary="Give values that the parent's properties reach at a morph's weight.",
 Meaning="The `<morph-target>` element names a morph and sets some of its parent's continuous properties to absolute values. At weight w each property moves from its basis toward its value by w, and the offsets of several morphs add. Every unqualified attribute other than `morph` and `at` names a property of the parent.",
 Constraint="Each set property is a scalar, point list or path of the parent, has a fixed default or an authored base, and takes no track on the parent. A path target keeps its basis's expanded commands and arc flags, and a point-list target its number of pairs. No children. Static. Not part of the spatial trial."]
interface MorphTarget {
  [Grammar="Morph ID", Required, Spec="shape-keys.md#reaching-a-morph", Meaning="The morph this target follows: declared by the parent if it is a group, or by the nearest enclosing group that declares that ID. The walk stops at the content of an inline sequence."]
  attribute DOMString morph;
  [Unit="weight", Default="1", Spec="shape-keys.md#in-betweens", Meaning="Weight at which the values apply, greater than 0 and at most 1. Below 1 the target is an in-between, and the target at 1 for the same morph sets each property it sets."]
  attribute double at;
};

// Inverse kinematics.

enum IkBend { "cw", "ccw" };

[Xml="ik", Title="IK chain", Spec="inverse-kinematics.md#the-ik-element", Parents="scene group sequence",
 Summary="Turn two groups so the end of the second reaches a target group's pivot.",
 Meaning="The `<ik>` element names a parent group and its child as bones, a tip in the child's coordinates and a target group. At each sample it solves the two-bone triangle in the first bone's parent space and turns both bones' `rotate` toward the target's pivot, on the `bend` side, by `mix`.",
 Constraint="A direct child of its first bone's parent. Its only children are tracks on mix. Takes no drawing slot. Writes only the two bones' rotate. A bone is in one chain. The target lies inside no bone of its own chain, and no bone or target of a chain lies inside a bone of a later chain. The first bone scales uniformly without skew at each sample. Not part of the spatial trial."]
interface Ik {
  [Required, Grammar="Exactly two group IDs separated by whitespace", Spec="inverse-kinematics.md#groups-an-ik-names", Meaning="The first bone and its direct child group, the second bone. Groups of the same timeline, outside every shape, with no locator on them or their ancestors."]
  attribute DOMString bones;
  [Xml="tip-x", Unit="local units of the second bone", Required, Spec="inverse-kinematics.md#solving-a-chain", Meaning="Horizontal coordinate of the chain's end, in the coordinates the second bone's children are drawn in."]
  attribute double tipX;
  [Xml="tip-y", Unit="local units of the second bone", Required, Spec="inverse-kinematics.md#solving-a-chain", Meaning="Vertical coordinate of the chain's end, in the coordinates the second bone's children are drawn in."]
  attribute double tipY;
  [Required, Grammar="Group ID", Spec="inverse-kinematics.md#groups-an-ik-names", Meaning="The group whose pivot, mapped to the root and back into the first bone's parent space, is the goal. It lies inside neither bone of the chain."]
  attribute DOMString target;
  [Required, Spec="inverse-kinematics.md#what-follows", Meaning="The side of the line from the first bone's pivot to the goal that the joint takes, clockwise or counterclockwise on screen with y down."]
  attribute IkBend bend;
  [Unit="blend factor", Default="1", Keys=Scalar, Spec="inverse-kinematics.md#mix-takes-the-shorter-way", Meaning="Within [0, 1]. Each bone turns from its keyed rotate by mix times its wrapped solved turn. 0 keeps the keyed pose and 1 reaches the solved one.", Constraint="A sampled value is clamped to [0, 1]."]
  attribute double mix;
};

// One-way constraints on drawing helpers.

enum FollowAxis { "x", "y", "xy" };

[Xml="follow", Title="Follow", Spec="performances.md#following", Parents="group",
 Summary="Move a group's pivot toward a resolved target pivot.",
 Meaning="Select the displacement in timeline axes before the camera. Convert it to the parent space of the receiving group and add the selected share to its translation. Put a fixed offset on a child drawing.",
 Constraint="The receiving group takes at most one follow or aim. It cannot feed a drive, IK, spring or another constraint. Put tracks on the follow element itself. Only mix takes keys. See [target and receiver rules](../../spec/performances.md#drawing-helpers). Host metadata requires a namespace."]
interface Follow {
  [Required, Grammar="Group ID", Meaning="Read the final pivot of a group on the same 2D timeline, including the result of IK and springs."]
  attribute DOMString target;
  [Default="xy", Meaning="Use the horizontal displacement, the vertical displacement or both, in timeline coordinates."]
  attribute FollowAxis axis;
  [Unit="blend factor", Default="1", Keys=Scalar, Meaning="Share of the displacement in [0, 1]. Zero keeps the original translation.", Constraint="Clamp the sampled value to [0, 1]."]
  attribute double mix;
};

[Xml="aim", Title="Aim", Spec="performances.md#aiming", Parents="group",
 Summary="Turn a group's positive x axis toward a resolved target pivot.",
 Meaning="Turn the receiving group in its parent's coordinates, accounting for reflection. Take the shortest turn. Keep the original rotation when the pivots coincide.",
 Constraint="The receiving group takes at most one follow or aim. It cannot feed a drive, IK, spring or another constraint. Put tracks on the aim element itself. Only mix takes keys. See [target and receiver rules](../../spec/performances.md#drawing-helpers). Host metadata requires a namespace."]
interface Aim {
  [Required, Grammar="Group ID", Meaning="Read the final pivot of a group on the same 2D timeline, including the result of IK and springs."]
  attribute DOMString target;
  [Unit="blend factor", Default="1", Keys=Scalar, Meaning="Share of the shortest turn in [0, 1]. Half influence halves the local correction before the parent transform. Zero keeps the original rotation.", Constraint="Clamp the sampled value to [0, 1]."]
  attribute double mix;
};

// Springs.

[Xml="spring", Title="Spring", Spec="springs.md#the-spring-element", Parents="scene group sequence",
 Summary="Turn bones or write morph weights with a damped chain.",
 Meaning="A `<spring>` advances in steps of 1/240 s on its timeline. Each link lags the motion of its pivot. Bone springs add the scaled swing to the keyed or solved pose. A spring with morph outputs takes keyed inputs and writes a weight for each link.",
 Constraint="Supply either bones or morphs. A bone spring sits under its first bone's parent, has no children and shares no bone with another spring or an IK chain. A spring writing morphs sits under a group and takes at least one input. For q = 2π × frequency / 240, each link requires q < 1 and q² + 4 × damping × q < 4. Springs take no drawing slot and lie outside the spatial trial."]
interface Spring {
  [Grammar="One or more group IDs separated by whitespace, each listed once", Spec="springs.md#groups-a-spring-names", Meaning="The chain's bones, outermost first. Each later bone is a direct child group of the previous one. The groups share one timeline, lie outside every shape and have no locator on them or their ancestors."]
  attribute DOMString bones;
  [Grammar="One or more distinct morph IDs separated by whitespace", Spec="physics.md#the-spring-that-writes-morphs", Meaning="One reachable output per link, outermost first. Each output gets its weight only from this spring."]
  attribute DOMString morphs;
  [Grammar="One finite number or one per link, separated by whitespace", Default="1", Spec="physics.md#the-spring-that-writes-morphs", Meaning="Multiplier on each link's swing in degrees before adding it to a bone rotation or assigning a morph weight."]
  attribute DOMString scale;
  [Order="The contributions add at each step.", Spec="physics.md#the-spring-that-writes-morphs", Meaning="Keyed weights that move or turn the first pivot.", Constraint="Required with morphs and forbidden with bones."]
  readonly attribute FrozenArray<Input> inputs;
  [Required, Grammar="One positive number, or one per link, separated by whitespace", Unit="hertz", Spec="springs.md#the-model", Meaning="The natural frequency of each link's swing. Two pi times each value over 240 must be below 1, so each is below about 38.2."]
  attribute DOMString frequency;
  [Required, Grammar="One positive number, or one per link, separated by whitespace", Unit="damping ratio", Spec="springs.md#the-model", Meaning="Damping ratio of the continuous model. The stability limit depends on the frequency of the same link."]
  attribute DOMString damping;
  [Required, Grammar="One positive number, or one per link, separated by whitespace", Unit="root units", Spec="springs.md#the-model", Meaning="The distance from each link's pivot to its swinging mass, in the timeline's root. A smaller reach swings more for the same push. Turns swing the same at any reach."]
  attribute DOMString reach;
  [Grammar="One or more instants separated by whitespace, each an integer frame count with f or exact seconds with s, strictly increasing", Spec="springs.md#start", Meaning="Instants on the spring's timeline where it starts again, settled. A reset between steps takes the next step, and one at or before 0 changes nothing. Repeats, fills and held keys never reset a spring."]
  attribute DOMString resets;
};

[Xml="input", Title="Spring input", Spec="physics.md#the-spring-that-writes-morphs", Parents="spring",
 Summary="Move or turn the first pivot of a spring with a keyed weight.",
 Meaning="Each `<input>` multiplies its x, y and angle by the named weight at each simulation step. A spring sums these contributions to place and orient its first link.",
 Constraint="Only a spring writing morphs takes inputs. No children or tracks."]
interface Input {
  [Required, Grammar="Morph ID", Meaning="A keyed weight reachable from the spring's group. This may be a parameter. Driven, combined and spring-written weights cannot supply inputs."]
  attribute DOMString morph;
  [Default="0", Unit="timeline root units", Meaning="Horizontal translation per unit of weight."]
  attribute double x;
  [Default="0", Unit="timeline root units", Meaning="Vertical translation per unit of weight."]
  attribute double y;
  [Default="0", Unit="degrees", Meaning="Turn per unit of weight."]
  attribute double angle;
};

// Painted rigs and part visibility.

[Xml="mesh", Title="Mesh", Spec="painted-meshes.md#the-mesh-element", Parents="scene group sequence warp mask",
 Summary="Deform a still image by moving the vertices of textured triangles.",
 Meaning="A `<mesh>` cuts triangles out of a painting. The authored points stay fixed as texture coordinates. Sampling the points moves the corners and stretches the picture between them.",
 Constraint="Every key and target keeps the same number and order of points. Morph targets blend points before skinning. A mesh serving as a mask source has no separate drawing slot."]
interface Mesh {
  [Required, Grammar="Local still image relative to the declaring document", Spec="still-images.md#resource-and-format", Meaning="Path to a PNG, JPEG, static WebP, single-image GIF or static SVG.", Constraint="Match the suffix to the contents. Animated images, including APNG, are invalid. Give an SVG texture a viewBox or explicit dimensions."]
  attribute DOMString href;
  [Required, Grammar="At least three whitespace-separated x,y pairs", Unit="image pixels", Keys=PointList, Spec="painted-meshes.md#texture-files", Meaning="Vertex positions relative to the image origin. The authored points fix the texture coordinates.", Constraint="A skin rules out tracks on points. A target can still set them."]
  attribute DOMString points;
  [Required, Grammar="Triples of zero-based vertex indices separated by whitespace or commas", Meaning="One or more triangles in drawing order. Each index names a point. Either winding is valid."]
  attribute DOMString triangles;
  [Grammar="Nonempty ASCII letters, digits, underscores or hyphens", Spec="clips.md#the-clip-element", Meaning="Optional case-sensitive name for clips, unique among groups, cameras, morphs and meshes in the document."]
  attribute DOMString id;
  [Default="0", Unit="parent units", Keys=Scalar, Meaning="Horizontal position of the image origin."]
  attribute double x;
  [Default="0", Unit="parent units", Keys=Scalar, Meaning="Vertical position of the image origin."]
  attribute double y;
  [Default="1", Unit="fraction", Keys=Scalar, Meaning="Opacity from 0 to 1 applied once to the assembled mesh."]
  attribute double opacity;
  [Xml="blend-mode", Default="normal", Keys=Hold, Meaning="Blend the mesh into its enclosing paint scope."]
  attribute PaintBlend blendMode;
  [Default="0", Keys=Scalar, Spec="draw-order.md#the-order-attribute", Meaning="Higher values paint later in the scope. Equal values keep document order."]
  attribute double order;
  [Order="After point blending.", Spec="skinning.md#the-skin-element", Meaning="Move the mesh vertices using bone groups."]
  readonly attribute Skin? skin;
  [Order="Independent of its position among siblings.", Spec="clips.md#the-clip-element", Meaning="Limit the result using coverage from other meshes."]
  readonly attribute Clip? clip;
};

[Xml="warp", Title="Warp", Spec="painted-meshes.md#the-warp-element", Parents="scene group sequence warp",
 Summary="Bend several meshes together with a rectangular lattice.",
 Meaning="A `<warp>` maps the vertices of its descendant meshes through a grid of control points. Moving a corner deforms each cell that meets it. Nested warps act from the inside out.",
 Constraint="A warp stays open in the enclosing paint scope. It cannot contain shapes or sequences, even through a group."]
interface Warp {
  [Default="0", Unit="parent units", Meaning="Left edge of the rest rectangle."]
  attribute double x;
  [Default="0", Unit="parent units", Meaning="Top edge of the rest rectangle."]
  attribute double y;
  [Required, Unit="parent units", Meaning="Positive width of the rest rectangle."]
  attribute double width;
  [Required, Unit="parent units", Meaning="Positive height of the rest rectangle."]
  attribute double height;
  [Required, Grammar="Integer from 1 through 64", Meaning="Number of cells across the lattice."]
  attribute DOMString columns;
  [Required, Grammar="Integer from 1 through 64", Meaning="Number of cells down the lattice."]
  attribute DOMString rows;
  [Grammar="Whitespace-separated x,y pairs", Unit="parent units", Default="regular grid over the rest rectangle", Keys=PointList, Meaning="Control points from left to right, starting with the top row.", Constraint="Supply (columns + 1) × (rows + 1) points. Tracks and targets require an authored list and preserve its count."]
  attribute DOMString points;
  [Order="Sort in the enclosing paint scope.", Meaning="Meshes and the groups and warps that place them."]
  readonly attribute FrozenArray<(Mesh or Group or Warp)> content;
};

[Xml="pose", Title="Pose", Spec="poses.md#the-pose-element", Parents="group",
 Summary="Select and fade sets of groups with one keyed weight.",
 Meaning="A `<pose>` selects one part by rounding its weight half up and limiting the result to the available indices. The selected part fades in as the others fade out.",
 Constraint="Each named group shares the pose's timeline and occurs only once across all poses. A pose takes no drawing slot, children or tracks."]
interface Pose {
  [Required, Grammar="Morph ID", Meaning="A keyed weight reachable from the pose's group, including a host parameter."]
  attribute DOMString morph;
  [Required, Grammar="Two or more whitespace-separated parts, each a group ID or several group IDs joined by commas", Meaning="Sets of groups in selection order, counted from zero."]
  attribute DOMString parts;
  [Grammar="Nonnegative integer frame count with f or exact seconds with s", Default="0.5s", Meaning="Duration of a fade in. Zero cuts at the selection step."]
  attribute DOMString fade;
};

enum ClipInversion { "true", "false" };

[Xml="clip", Title="Clip", Spec="clips.md#the-clip-element", Parents="shape group mesh",
 Summary="Limit a drawable to the alpha coverage of other meshes.",
 Meaning="A `<clip>` reads texture alpha at the sampled positions of its source meshes. Even a source with zero opacity contributes. The clip multiplies its owner's coverage before opacity and blend.",
 Constraint="At most one clip per owner. Neither the clip nor a source can occur inside a mask. No children or tracks."]
interface Clip {
  [Required, Grammar="One or more mesh IDs separated by whitespace", Meaning="Meshes on the same timeline in this document. A mesh cannot name itself. Overlapping sources combine as alpha over alpha."]
  attribute DOMString by;
  [Default="false", Meaning="When true, use one minus the combined source coverage."]
  attribute ClipInversion invert;
};
