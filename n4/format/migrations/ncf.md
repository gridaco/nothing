# Moving N4 projects to NCF

N4's editable scene format is changing to `.nothing`. The old artwork files
were internal and unreleased. At cutover, use the cutover timestamp as the
version in handoff notes and use the current authoring contract. The NCF
document has no N4 version field. [Project format](../spec/project-format.md) · [NCF Level 1](../../../ncf/spec/README.md)

Migrate in an editable copy of the project so the original can supply picture
and audio references. Use the existing timeline when it owns the edit. For a
standalone master, move the edit into the master once, using nested `<sequence>`
elements. Keep one timing owner per occurrence.

1. Record the timeline rate, canvas size, row intervals and in-points. Sample
   the original on both sides of each cut and at a representative key from
   each effect. Keep the picture frames and 48 kHz PCM for comparison.
2. Translate each shared visual definition once. Write an NCF `<scene>` with
   the intended viewport and authored rate. Put geometry under `<shape>` and
   move fill colors into `<fill><paint><solid color="#RRGGBBAA"/></paint></fill>`.
   Keep strokes separate from geometry. Use the NCF mask's `type` to choose
   filled geometry, alpha or luminance coverage. Put human labels in a
   namespace declared by the host that owns them. [Geometry and masks](../../../ncf/spec/graphics.md)
3. Convert key addresses and easing explicitly. Choose a base value for time
   before the first key. If the legacy pose holds after its last key, add
   `fill="freeze"` where that held endpoint is intended. For a sequence, use
   authored frame units for cuts that must retain their frame addresses and
   seconds for cuts that must retain their instants. Keep each `source-start`
   in exact seconds. [Animation](../../../ncf/spec/animation.md) · [Sequences](../../../ncf/spec/sequences.md)
4. Bind each caption's exact family and weight to its existing media bytes and
   face index in `ncf-fonts.json`. Copy those fonts with the project. Reopen at
   another path and compare a frame with wrapping on more than one line.
5. Move 2D camera views into the scene as named `<camera>` children. Set
   `scene camera` to the base view and translate cuts into held keys on that
   selector. Express each cut on the scene clock. When the view belongs to
   just one of several uses of the artwork, put the selector in a wrapper
   scene that places the shared source. [NCF cameras](../../../ncf/spec/spatial.md#cameras)
6. Change each migrated timeline reference from its extensionless name to
   the explicit `.nothing` path, retaining its row interval and in-point.
   Keep direct timeline movie and sound rows. Use `n4 validate` and `n4 render`
   on the new project, compare picture and PCM at matching instants, then make
   a small edit, undo, save and reopen.

For frosted panels use the drawable’s [backdrop filter](../../../ncf/spec/filters.md#backdrop-blur) and verify that the earlier picture lies in its paint scope.

For layer multiply, put `blend-mode="multiply"` on the drawable. Groups pass through by default. Set `blend-mode="normal"` on a group whose children need an isolated backdrop. [Layer blending](../../../ncf/spec/spatial.md#compositing-and-coverage)

Review alternate winding and multi-contour stroke trim by hand. The canonical decisions for those are tracked in #149.
Other differences can require changing the example or keeping a reference
render until the needed feature lands. [Open parity work](../../wg/todos/ncf.md) · [Nothing #149](https://github.com/gridaco/nothing/issues/149)

## Internal migrations

[Signal Atlas](../../examples/signal-atlas/README.md) is a complete
reference conversion. The timeline retains the edit, the reprise is a
camera wrapper over shared artwork, and the project carries its own font.
The example gives two edits to try at specific frames. The original film,
including the reference media, is in Git at `b95c2ded:n4/examples/signal-atlas`.
The conversion check rendered across both picture and camera cuts, confirmed
that a stroke edit reached both survey placements, and verified that the
original and migrated audio decoded to the same sample count at 48 kHz.

A manual conversion of the Kinetic Headline mark (`b95c2ded:n4/examples/kinetic-headline/mark.xml`)
kept the 30 fps row, copied the path data and split the uniform scale into
two scalar tracks with `fill="freeze"`. On Apple M2 Pro, the background and
interior color probes matched at local frames 0, 8, 26 and 35. Full-frame
RGBA differed at 427, 1,744, 1,028 and 1,028 pixels respectively out of
2,073,600. The exported silent audio decoded to byte-identical PCM. An NCF
fill edit changed the sampled color, undo restored the source byte for byte,
and reopening restored the original sample. This trial covers the mark
shot. The film's other shots include text layout and animation parity cases.
