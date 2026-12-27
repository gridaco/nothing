# Review index for the installed Python surface

[Closing decisions](../../../runtime/wg/sdk-harness/api-review.md) · [Development harness](README.md)
· [Survey](../experiments/inspect_surface.py) · [Signatures and input checks](../../../runtime/wg/sdk-harness/discovery-inputs.md#three-collection-contracts)

Use this index to find the review behind a name. A row with several
owners applies the listed decision to each owner. Conditions still
apply. A linked drawing accepts `delay`. An inline child exposes
the same method but rejects it. The [portable check](test_surface.py)
compares the names with the installed wheel. Keep one entry per
export and per receiver member. Change the corresponding decision
and behavior checks when changing a contract. A link to a test
alone means keep that receiver's current operation for this trial.
The [API decisions](../../../runtime/wg/sdk-harness/api-review.md)
apply across the table, including changes to inputs and errors.

## Labels

These are local labels for reading the tables. Each route is the
first path found by following **annotations**, including overloads
and generic arguments. For example, `group` covers the same result
as `Scene.group` even though the survey encounters `during` first.
The labels are neither importable names nor examples to paste.
A dash marks a result passed to other operations without its own
public members. Ordinary Python tuple utilities are outside this list.

| Label | First annotated route |
| --- | --- |
| Project | nothing.editor.Project |
| pending | nothing.editor.Project → scene |
| Drawing | nothing.Drawing |
| Scene | nothing.Scene |
| Source | nothing.Source |
| Spline | nothing.animation.Spline |
| Shot | nothing.edit.Shot |
| Composition | nothing.edit.Composition |
| Sheet | nothing.exposure.Sheet |
| Word | nothing.recipes.Word |
| Timeline | nothing.timeline.Timeline |
| seconds | nothing.animation.seconds |
| receipt | nothing.delivery.deliver |
| report | nothing.delivery.inspect |
| controls | nothing.edit.controls |
| paint-value | nothing.paint.solid |
| group | nothing.recipes.during |
| span | nothing.recipes.cue |
| plan | nothing.timing.beat |
| measure | nothing.typography.measure |
| action | nothing.Scene → action |
| track | nothing.Scene → action → animate |
| channel | nothing.Scene → background |
| boolean | nothing.Scene → boolean |
| camera | nothing.Scene → camera |
| circle | nothing.Scene → circle |
| ellipse | nothing.Scene → ellipse |
| constraint | nothing.Scene → ik |
| line | nothing.Scene → line |
| mesh | nothing.Scene → mesh |
| path | nothing.Scene → path |
| polygon | nothing.Scene → polygon |
| rect | nothing.Scene → rect |
| link | nothing.Scene → sequence (overload 1) |
| inline | nothing.Scene → sequence (overload 2) |
| text | nothing.Scene → text |
| view | nothing.Scene → view |
| warp | nothing.Scene → warp |
| use | nothing.edit.Composition → place |
| row | nothing.timeline.Timeline → place |
| content | nothing.Scene → sequence (overload 2) → content |
| occurrence | nothing.delivery.inspect → placements (type argument 1) |
| stack | nothing.edit.Composition → masked |
| path-mask | nothing.edit.Composition → masked (type argument 1) |
| parameter | nothing.edit.controls → parameters (type argument 2) |
| targetable | nothing.recipes.during → along |
| blur | nothing.recipes.during → backdrop_blur |
| shadow | nothing.recipes.during → drop_shadow |
| shader | nothing.recipes.during → shader |
| mask | nothing.recipes.during → mask |
| morph | nothing.recipes.during → morph |
| pose | nothing.recipes.during → pose |
| layer | nothing.recipes.cue → add_paint |
| attachment | nothing.Scene → boolean → attached |
| stroke | nothing.Scene → boolean → stroke |
| skin | nothing.Scene → mesh → skin |
| box-shadow | nothing.Scene → rect → box_shadow |
| interval | nothing.timing.beat → at (type argument 2) |
| piece | nothing.typography.measure → draw (type argument 1) |
| follower | nothing.typography.measure → follow (type argument 1) |
| play | nothing.Scene → action → play |
| spring-input | nothing.recipes.during → morph → input |
| stop | nothing.recipes.cue → add_paint → stops (type argument 1) |
| brush | nothing.Scene → boolean → stroke → brush |
| target | nothing.recipes.during → along → target |

## Exports

| Owners | Names | Review |
| --- | --- | --- |
| nothing.editor | Project NativeError ConcurrentEditError | [Open and edit saved sources](../README.md#edit-a-saved-shot-with-nothing) |
| Project | entry scenes open scene validate | [Read the native index](../parity/test_authoring.py) |
| pending | id project path source set_attribute validate write | [Validate pending bytes and refuse stale saves](../parity/test_authoring.py) |
| nothing | Scene Drawing | [Create and capture](../../../runtime/wg/sdk-harness/api-review.md#values-and-live-edits) |
| nothing | Source | [Exact batch and caller-owned samples](../../../runtime/wg/sdk-harness/delivery-review.md#retry-a-producer) |
| nothing | render | [Standalone strict PNG batch](../tests/test_render.py) |
| nothing.animation | seconds Spline | [Exact time and easing](../../../runtime/wg/sdk-harness/timing-composition.md#interface-decisions) |
| nothing.paint | Paint Fill | [Type hints for one layer or a stack](../../../runtime/wg/sdk-harness/api-review.md#one-paint-two-uses) |
| nothing.paint | solid image | [Color value or linked image](../tests/test_paint.py) |
| nothing.paint | linear radial sweep diamond gradient | [Factories and complete switch geometry](../../../runtime/wg/sdk-harness/api-review.md#one-paint-two-uses) |
| nothing.edit | Shot Composition | [Checked local sources and stacks](../../../runtime/wg/sdk-harness/api-review.md#the-two-mask-owners) |
| nothing.edit | controls | [Read a drawing's declarations](../../../runtime/wg/sdk-harness/inspection.md#what-can-this-bird-do) |
| nothing.timeline | Timeline | [Author a project index](../../../runtime/wg/sdk-harness/project-time.md#six-decisions) |
| nothing.delivery | deliver | [Package explicit inputs](../../../runtime/wg/sdk-harness/delivery-review.md#four-pip-entry-points) |
| nothing.delivery | inspect | [Read occurrences and dependencies](../../../runtime/wg/sdk-harness/delivery-review.md#zero-occurrences) |
| nothing.delivery | verify | [Recheck a moved edit after the sender exits](../../../runtime/wg/sdk-harness/delivery-review.md#a-second-operator) |
| nothing.typography | measure | [Measure in a project](../../../runtime/wg/sdk-harness/measurement.md#the-pip-label) |
| nothing.recipes | Word pages | [Keep both breaks through a corrected transcript](../../../runtime/wg/sdk-harness/library-helpers.md#two-cuts-of-one-announcement) |
| nothing.recipes | during cue | [Create a timed group or literal span](../../../runtime/wg/sdk-harness/library-helpers.md#what-to-return) |
| nothing.recipes | vertex_progress | [Local distances in visit order](../../../runtime/wg/sdk-harness/measurement.md#back-to-the-dock) |
| nothing.timing | beat wait parallel sequence | [Compose checked intervals](../../../runtime/wg/sdk-harness/library-helpers.md#what-the-deadline-checks) |
| nothing.exposure | Sheet | [Keep holds separate](../../../runtime/wg/sdk-harness/library-helpers.md#which-drawing-resumes) |

## Captures and time

| Owners | Names | Review |
| --- | --- | --- |
| Scene | freeze | [Validate the entire draft](../../../runtime/wg/sdk-harness/authoring-handles.md#when-a-refusal-protects-the-next-edit) |
| Drawing | ncf | [Detached bytes](../tests/test_scene.py) |
| Source | duration fps sample request | [Producer versus prevalidated batch](../../../runtime/wg/sdk-harness/api-review.md#values-and-live-edits) |
| seconds | frame value | [Exact conversion](../../../runtime/wg/sdk-harness/project-time.md#follow-the-clock) |
| Spline | x1 y1 x2 y2 | [Outgoing ease](../tests/test_animation.py) |
| Scene | background | [Scene-wide keys](../tests/test_animation.py) |
| channel targetable | animate linear | [Continuous properties and intervals](../tests/test_animation.py) |
| channel targetable view | hold set_key | [Separate creation and track selection](../../../runtime/wg/sdk-harness/authoring-handles.md#receiver-contract) |
| track | set_key | [Revise just this contribution](../tests/test_actions.py) |
| group | fps | [Read the unfinished group clock](../tests/test_groups.py) |
| Scene | action | [Declare a local performance](../tests/test_actions.py) |
| action | hold linear animate play | [Bind and schedule separately](../../../runtime/wg/sdk-harness/authoring-handles.md#move-the-light-twice) |
| play | start retime | [Edit one occurrence](../../../runtime/wg/sdk-harness/api-review.md#values-and-live-edits) |
| Scene | camera cut view | [Declare, switch and recut](../../../runtime/wg/sdk-harness/film-animation.md#six-decisions-for-framing) |
| camera | center_x center_y zoom roll | [Independent camera keys](../tests/test_cameras.py) |
| plan | at duration | [Deadline includes waits](../../../runtime/wg/sdk-harness/library-helpers.md#what-the-deadline-checks) |
| interval | start end | [Returned frame boundaries](../tests/test_timing.py) |
| Sheet | at duration spans | [Sheet coordinates and counts](../../../runtime/wg/sdk-harness/library-helpers.md#which-drawing-resumes) |
| Word | id text start end | [Literal transcript fields](../../../runtime/wg/sdk-harness/library-helpers.md#two-cuts-of-one-announcement) |

## Geometry and ownership

| Owners | Names | Review |
| --- | --- | --- |
| Scene group content | group rect circle ellipse line path polygon polyline boolean text | [Ordinary and inline drawing parents](../../../runtime/wg/sdk-harness/graphics.md#interface-decisions) |
| boolean | rect circle ellipse line path polygon polyline boolean text | [Operand order and arity](../tests/test_geometry.py) |
| boolean | operation | [Held combination](../tests/test_geometry.py) |
| rect | circle | [Attach a circle by UV](../tests/test_scene.py) |
| circle ellipse rect | anchor_u anchor_v offset_x offset_y | [Local registration](../tests/test_geometry.py) |
| rect | width height radius bottom_left_radius bottom_right_radius top_left_radius top_right_radius | [Dimensions and corner inheritance](../tests/test_geometry.py) |
| circle | r | [Circular radius](../tests/test_geometry.py) |
| ellipse | rx ry | [Independent radii](../tests/test_geometry.py) |
| line | x1 x2 y1 y2 | [Endpoints](../tests/test_geometry.py) |
| path | d fill_rule | [Contour syntax and winding](../../../runtime/wg/sdk-harness/graphics.md#interface-decisions) |
| polygon | points set_points | [Polygon and polyline edits](../../../runtime/wg/sdk-harness/measurement.md#back-to-the-dock) |
| boolean circle ellipse line path polygon rect text | attached | [Draw relative to a host](../tests/test_drawables.py) |
| circle ellipse line path polygon rect | attach | [Place a group on the host](../tests/test_contours.py) |
| line path polygon | at_vertex | [Vertex by visit](../../../runtime/wg/sdk-harness/measurement.md#back-to-the-dock) |
| attachment | group rect circle ellipse line path polygon polyline boolean text sequence | [Attached children](../tests/test_drawables.py) |
| group boolean circle ellipse line path polygon rect text link inline use | locate u v along vertex orient | [Check the effective host and locator kind](../tests/test_drawables.py) |
| group boolean circle ellipse line path polygon rect text link inline use | transform pivot_x pivot_y scale_x scale_y rotation skew_x | [Local transform and atomic patches](../tests/test_geometry.py) |
| group boolean circle ellipse line path polygon rect text link inline use mesh | x y opacity blend_mode order | [Transform and compositing channels](../../../runtime/wg/sdk-harness/api-review.md#the-two-mask-owners) |
| group boolean circle ellipse line path polygon rect text link inline use | mask | [Pending source and stale handles](../../../runtime/wg/sdk-harness/authoring-handles.md#when-a-refusal-protects-the-next-edit) |
| mask | boolean circle ellipse line mesh path polygon polyline rect text mode | [One mask source and coverage mode](../tests/test_drawables.py) |
| group boolean circle ellipse line path polygon rect text mesh | clip | [Mesh clips](../tests/test_meshes.py) |

## Ink and lettering

| Owners | Names | Review |
| --- | --- | --- |
| paint-value | — | [Reusable factory result](../../../runtime/wg/sdk-harness/api-review.md#one-paint-two-uses) |
| boolean circle ellipse line path polygon rect text span stroke | paints add_paint | [Address a local layer](../tests/test_paint.py) |
| layer | blend_mode color fit type units | [Check the layer kind](../tests/test_paint.py) |
| layer | x1 x2 y1 y2 cx cy r rx ry stops | [Supplied gradient geometry and ordered stops](../tests/test_paint.py) |
| stop | offset color | [Revise one application](../../../runtime/wg/sdk-harness/api-review.md#one-paint-two-uses) |
| boolean circle ellipse line path polygon rect text | stroke | [Independent strokes](../tests/test_contours.py) |
| stroke | color | [First layer](../../../runtime/wg/sdk-harness/api-review.md#one-paint-two-uses) |
| stroke | width align cap join miter_limit | [Stroke appearance](../tests/test_contours.py) |
| stroke | start end | [Trim on a changing contour](../../../runtime/wg/sdk-harness/api-review.md#when-the-contour-closes) |
| stroke | brush | [One ink source per stroke](../../../runtime/wg/sdk-harness/graphics.md#interface-decisions) |
| brush | type spacing phase orient seed angle_variation size_variation overlap slice | [Mode and prerequisites](../tests/test_brush.py) |
| brush | positions widths | [Width profile](../tests/test_brush.py) |
| group boolean circle ellipse line path polygon rect text link inline use | backdrop_blur | [Backdrop blur](../tests/test_effects.py) |
| group boolean circle ellipse line path polygon rect text link inline use camera | blur drop_shadow inner_shadow shader | [Ordered steps of one filter](../tests/test_effects.py) |
| rect | box_shadow | [Box geometry](../tests/test_effects.py) |
| blur | sigma | [Blur radius](../tests/test_effects.py) |
| shadow box-shadow | color dx dy sigma | [Independent repeated effects](../tests/test_effects.py) |
| box-shadow | inset spread | [Box shadow controls](../tests/test_effects.py) |
| shader | — | [One property for each control, read by its own name](../tests/test_effects.py) |
| text span | append span | [Literal copy and child ownership](../tests/test_text_tracks.py) |
| text span | value size font weight | [Leaf copy and inherited styles](../../../runtime/wg/sdk-harness/film-animation.md#six-decisions-for-text) |
| span | fill | [First local layer](../../../runtime/wg/sdk-harness/api-review.md#one-paint-two-uses) |
| text | anchor baseline_x baseline_y direction inline_size line_height | [Line layout and placement](../tests/test_text_tracks.py) |
| measure | advance draw follow | [Rebuild pieces after a shaping change](../../../runtime/wg/sdk-harness/measurement.md#what-width-misses) and [retry on a legal parent](../tests/test_typography.py) |
| piece | group text x y | [Independent pieces and positions](../tests/test_typography.py) |
| follower | along group text | [Follow the chosen contour](../tests/test_typography.py) |

## Rigs

| Owners | Names | Review |
| --- | --- | --- |
| group | name morph | [Declare a reusable control on its owner](../tests/test_morphs.py) |
| morph | name weight set_weight | [Separate base and keyed weight](../tests/test_morphs.py) |
| targetable | target | [Eligible properties and stop identity](../tests/test_morphs.py) |
| target | set | [Change a target in place](../tests/test_morphs.py) |
| morph | combine drive_angle drive_weight | [One acyclic driver](../tests/test_constraints.py) |
| group | pose | [Replacement parts](../../../runtime/wg/sdk-harness/rigging.md#interface-decisions) |
| pose | set_fade set_parts | [Revise a switch](../tests/test_constraints.py) |
| Scene group content | ik | [Declare the chain on its parent](../tests/test_constraints.py) |
| group | aim follow | [Constrain an individual group](../tests/test_constraints.py) |
| constraint | mix set_mix | [Underlying mix and timed changes](../tests/test_constraints.py) |
| Scene group content | spring | [Bone history and resets](../tests/test_constraints.py) |
| group | morph_spring | [Weighted secondary motion](../tests/test_constraints.py) |
| morph | input | [Supply a driver](../tests/test_constraints.py) |
| spring-input | — | [Opaque input to a morph spring](../../../runtime/wg/sdk-harness/api-review.md#one-rig-nine-revisions) |
| Scene group content warp | mesh warp | [Deformable grid and mesh construction](../tests/test_deformation.py) |
| warp | group | [Permitted descendants](../tests/test_typography.py) |
| mesh warp | points | [Point count and topology](../tests/test_deformation.py) |
| mesh polygon path | skin | [Bind points to bones](../tests/test_deformation.py) |
| skin | rebind | [Revise weights](../../../runtime/wg/sdk-harness/api-review.md#one-rig-nine-revisions) |

## Composition and delivery

| Owners | Names | Review |
| --- | --- | --- |
| Shot | name drawing frames | [Declare availability](../tests/test_edit.py) |
| Composition stack | place dissolve | [Checked shots and transition ownership](../../../runtime/wg/sdk-harness/placement-time.md#both-sides-of-a-cut) |
| Composition | masked matte | [Path versus timed mask](../../../runtime/wg/sdk-harness/api-review.md#the-two-mask-owners) |
| stack | mask | [Choose the source handle by construction](../../../runtime/wg/sdk-harness/api-review.md#the-two-mask-owners) |
| path-mask | x y scale_x scale_y pivot_x pivot_y rotation skew_x opacity | [Mask-only motion and coverage](../tests/test_edit.py) |
| Composition | files | [Collect the checked shot set](../tests/test_edit.py) |
| Scene group content | sequence | [Inline versus referenced](../../../runtime/wg/sdk-harness/discovery-inputs.md#when-overloads-earn-their-place) |
| inline | content | [Author on the child clock](../tests/test_sequences.py) |
| link inline | trim | [Migrate partial patches](../README.md#edit-one-placement) |
| link inline use | gain | [Audio and parent eligibility](../../../runtime/wg/sdk-harness/authoring-playback.md#adding-sound-can-invalidate-the-parent) |
| link inline use | parameter delay | [Known, deferred and ineligible sources](../tests/test_performance.py) |
| link inline use row occurrence | source_time | [Half-open mapping](../../../runtime/wg/sdk-harness/placement-time.md#one-use-at-a-time) |
| controls | actions fps parameters | [Own declarations only](../../../runtime/wg/sdk-harness/inspection.md#what-can-this-bird-do) |
| parameter | name base min max keyed | [Declaration fields](../tests/test_performance.py) |
| Timeline | duration fps index placements track place | [Rows and switches](../tests/test_timeline.py) |
| Timeline | excerpt with_gap | [Copy a selection or open space](../../../runtime/wg/sdk-harness/project-time.md#six-decisions) |
| Timeline | replace_source | [Replace every direct use on a copy](../../../runtime/wg/sdk-harness/delivery.md#keep-both-trims) |
| Timeline | files | [Bundle supplied drawings and indexes](../../../runtime/wg/sdk-harness/delivery-review.md#four-pip-entry-points) |
| Timeline row | marker | [Ruler versus source clock](../../../runtime/wg/sdk-harness/project-time.md#two-kinds-of-marker) |
| row | duration end source source_start start track | [Authored fields](../tests/test_timeline.py) |
| link inline use row | crop move slip replace_window | [Revise a cut without moving its return](test_windows.py) |
| row | trim | [Preserve earlier row crops](../tests/test_timeline.py) |
| receipt | entries sha256 verify | [Recheck a delivery](../../../runtime/wg/sdk-harness/delivery-review.md#a-second-operator) |
| report | definition_ids duration fps inputs missing_families placements uses | [Reopen the chosen entry](../../../runtime/wg/sdk-harness/delivery-review.md#zero-occurrences) |
| occurrence | enabled end path source source_start start track | [Resolved occurrence snapshot](../tests/test_inspection.py) |
