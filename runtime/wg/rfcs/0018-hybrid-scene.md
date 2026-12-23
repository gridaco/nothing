# RFC 0018 — Is a scene a stack or a space?

**Problem definition · 22 December 2026.** The question below is
ratified and its answer is deferred. The rest of this page explains the
question. No format change, renderer choice or milestone follows from
it.

> Is a finished Nothing scene a stack that can hold 3D, or a space that
> can hold flat art?

“Finished” means Nothing as it should eventually become: a creative
engine for graphics, animation and film that draws both 2D and 3D
itself. Today's limits are not a reason for either answer.

A scene that holds both is a **hybrid scene**. The name follows
[hybrid animation](https://www.routledge.com/Hybrid-Animation-Integrating-2D-and-3D-Assets/OHailey/p/book/9780415718707),
the production term for combining 2D and 3D.

## Two rules for one picture

Flat art and 3D each bring a rule for what covers what. Apple Motion
[names them](https://support.apple.com/en-lb/guide/motion/motn369b0783/mac).

- **Layer order.** The stack decides, however far away each thing is.
- **Depth order.** Distance from the camera decides, whatever the stack
  says.

In a hybrid scene the two can disagree.

| In the shot | If the stack decides | If distance decides |
| --- | --- | --- |
| A title is layered over a car that drives toward the camera. | The title stays on top. | The car covers the title once it is nearer. |
| A drawn character walks around a pillar. | The character changes places in the stack mid-shot. | The character needs a real position for the whole walk, which then decides. |
| Ten flat layers make up one drawing. | Each covers the one beneath it. | All ten are equally far away, so something else has to break the tie. |
| A drawing is layered between two models. | One model is always behind it and the other always in front. | All three cover each other by where they stand. |
| A layer darkens or blurs what is behind it. | “Behind” is everything layered beneath it, near or far. | “Behind” is whatever is farther from the camera in that frame. |

Light and the lens bring the same conflict. On a flat page, artwork
keeps the colors and edges it was given. In a space, light can change
its color and focus can soften its edges.

## What the answer has to settle

1. **Which holds which.** What a scene is when it holds a single
   drawing, when its first model is added, and when a flat layer first
   gains depth.
2. **What covers what.** Where the stack decides, where distance
   decides, and what happens where the two meet.
3. **What light and the lens may change.** Whether flat art keeps its
   own color and sharpness or takes on the scene's light and focus.
4. **How much of the space 2D knows.** 2D here means flat artwork and
   the part of Nothing that draws it.

| 2D knows | What that means | What it asks of 2D | Precedent |
| --- | --- | --- | --- |
| None of it | 2D and 3D are two pipelines. One hands the other a finished picture. | No new rules. To pass behind a model, a title has to move to the 3D side or be cut out with a matte. | [Nuke](https://learn.foundry.com/nuke/content/reference_guide/3d_nodes/scanlinerender.html) renders a 3D scene to a flat image, then composites it. |
| Only its own sheet | 2D's rules hold inside a flat sheet. The scene decides where the sheet stands. | No new rules inside the sheet. The art has to hold up at any size and angle. | [CSS](https://drafts.csswg.org/css-transforms-2/#3d-rendering-contexts) paints each 3D element on its own plane, in the usual painting order. |
| All of it | Every shape has its own depth and can take light. | New rules for order, blending and masks. | [Blender](https://docs.blender.org/manual/en/latest/grease_pencil/properties/strokes.html) can order strokes by each one's location in 3D. |

The question names two answers. Others remain possible, such as letting
each scene choose. Whether an answer can be built, how fast it would run
and how a file would spell it are separate questions.

An answer needs to bring:

- a reason drawn from what Nothing should become
- precedents and studies, and a plain statement where there are none
- an outcome for each shot in the first table
- its choice for how much 2D knows, and what that changes for the
  [current 2D painting work](https://github.com/gridaco/nothing/issues/154)

## Our own drafts disagree

- [RFC 0006](0006-spatial-rendering.md#ownership-and-rendering-contract)
  draws a caption in the 2D stack after a spatial group. The picture is
  a stack with a space inside it.
- The [scene camera draft](../../../ncf/rfcs/spatial-cameras.md) lets
  each scene choose. A scene is flat or spatial, and can show another
  scene's finished picture. The draft's open question about the
  composition boundary is a narrower form of this one.
- The [studio trial](../../spec/spatial-trial.md) fills the whole
  picture with one 3D studio. The scene is a space without flat art.

Each was written for its own case. Together they show that the question
is open. They are not evidence for any one answer.

## Other tools disagree too

| Tool | A scene is | Where the two rules meet |
| --- | --- | --- |
| Unity | A space | A canvas can [sit on the screen or stand in the world](https://docs.unity3d.com/Packages/com.unity.ugui@2.0/manual/UICanvas.html). Flat sprites keep a [sorting order](https://docs.unity3d.com/Manual/2d-renderer-sorting.html) of their own. |
| Blender | A space | A drawing's strokes follow [their layer list or their 3D locations](https://docs.blender.org/manual/en/latest/grease_pencil/properties/strokes.html). Each drawing can [ignore the lights](https://docs.blender.org/manual/en/latest/grease_pencil/properties/object.html). |
| After Effects | A stack | Neighboring 3D models share a space. [A flat layer between them](https://community.adobe.com/bug-reports-528/after-effects-glb-import-3d-overlapping-vs-stacking-order-1216104) starts a new one, so the stack still decides. |
| Motion | A stack by default | Each group is set to [layer order or depth order](https://support.apple.com/en-lb/guide/motion/motn369b0783/mac). |
| CSS | A stack by default | An element can open a [3D space](https://drafts.csswg.org/css-transforms-2/#3d-rendering-contexts). Its planes sort by depth, and planes at the same depth keep painting order. |

## The studies leave it open

A short search found no study that compares the two for people making
films or motion graphics. The nearest work answers other questions.

- [Tory and others, 2006](https://eprints.cs.univie.ac.at/4976/1/2006_-_visualization_task_performance.pdf)
  compared 2D, 3D and combined views of data. 3D views with cues such as
  shadows suited approximate placement, and were mostly poor for precise
  placement. Some combined views did as well or better. The tasks were
  about reading data, not making pictures.
- [Rivers, Igarashi and Durand, 2010](https://dspace.mit.edu/handle/1721.1/73111)
  gave each stroke of a cartoon a 3D position, so that a character drawn
  from a few views could turn. It shows what flat art can gain from
  depth, not how a scene should hold it.
- [Duff, 1985](https://history.siggraph.org/learning/compositing-3-d-rendered-images-by-duff/)
  joined layer compositing with a stored depth, so one picture can carry
  both rules. It is a rendering method, not a study of how people work.
