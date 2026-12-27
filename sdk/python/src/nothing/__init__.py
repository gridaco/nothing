"""Author editable drawings with libnothing. Run python -m nothing for a film and guide.

    import nothing as n
    scene = n.Scene(640, 360, fps=24)
    scene.circle(at=(320, 180), r=40, fill="#FF8054FF")
    drawing = scene.freeze()

Save drawing.ncf() for this immutable Drawing. Keep editing the Scene.
Use linear or hold to animate a property. Pass lists or tuples for
keys and polyline points, including each pair. Source samples a Python
function on its own clock. Source.request and render accept other ordered
frame sequences too, such as range. Use render with the Nothing CLI.
Keep the track returned by an action to edit its keys with set_key.
Read group.fps before adding keys in mixed units to a borrowed group.
Use nothing.editor.Project with the Nothing CLI to edit a saved source.

Read the full guide and examples offline after installing the wheel.
    from importlib.metadata import metadata
    print(metadata("libnothing")["Description"])

Try the experimental helpers in nothing.recipes. Use during for a
visibility interval and cue to highlight a word.
Keep explicit opacity and fill tracks before sharing a group or span.
Use pages with stable Word IDs and a reusable break_before sequence.
Use nothing.timing to plan parallel and sequential motion in scene frames.
Try nothing.animation.seconds for exact cues. Pass a Spline or one ease
per interval to animate. To repeat or overlap tracks on scene.background
or other properties, use repeat=2 or overlap=True and keep each handle.
Try nothing.exposure.Sheet (experimental) to hold drawings on twos or vary
the frame count per drawing. Seek a cel with at or trim holds with spans.
Use nothing.timeline.Timeline (experimental) to build a new project,
place picture or sound, mark cues and take an excerpt. Map a parent
frame with clip.source_time(frame). Try film.replace_source for a new
cut. Use nothing.delivery (experimental) to deliver a fresh folder.
Save the receipt's entries and sha256 for nothing.delivery.verify.
Use inspect with Nothing for definition_ids, inputs and placements.
Use nothing.edit (experimental)
to layer and dissolve between shots inside one drawing.
Use Composition.masked for a moving opening or Composition.matte to
reveal pictures through a shared shot's alpha or luminance.
Use nothing.typography.measure (experimental) with the Nothing CLI to position
letters or words as independent groups, on a baseline or along a contour.
Pass entry= to measure with a specific edit's font bindings.
On text and nested spans, try value.hold to switch copy and size.linear
to change font size. Key copy on a run without child spans.
Try Scene.boolean with two shapes for a cutout, Scene.ellipse with rx and
ry tracks, or Scene.line, Scene.polyline, Scene.polygon and Scene.path for
editable contours. Key a contour's points or a path's d. Use transform to
set the placement, pivot and blend mode of a shape or group.
Try nothing.recipes.vertex_progress(points) for local distance fractions
at the vertices of a static open polyline (experimental).
Try nothing.paint for gradients and image fills. Add a stroke, key its
start, end, width and color or call stroke.brush to fit artwork. Follow a
contour with attach. Try shape.attached for a child on an edge or vertex.
Use scene.sequence for a timed picture or an inline layer, mask to give a
drawable its own reveal, or clip to follow the paint of a named scene.mesh.
Try blur and drop_shadow on a group or box_shadow
on a rectangle. These shape and appearance controls are experimental.
Try shader on a drawable or a camera (provisional) to repaint it with your
own function in a WGSL file. Key its controls by name.
Try Scene.camera and Scene.cut (experimental) to pan,
zoom, roll and switch between named 2D views on one scene clock.
Use scene.view.hold to repeat cuts. Try Scene.action (experimental) to
replay local keys with independent rates, repeats and fades.
Try group.morph and property.target to blend a drawing or group.pose to
switch parts. A morph's weight takes keys, a drive, a combine or a spring.
Use group.aim and group.follow to track a named group. Try scene.ik
for a two-bone chain and scene.spring for secondary motion. Bind points
with skin or move painted meshes with warp. Rig controls are experimental.
Use nothing.edit.controls on a frozen drawing or .nothing path to find the
parameters and actions you can direct with placement.parameter and placement.delay.
"""

from ._render import render
from ._scene import Drawing, Scene
from ._source import Source

__all__ = ["Drawing", "Scene", "Source", "render"]
