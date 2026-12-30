---
name: nothing-film
description: Author or revise a Nothing film by editing composition.timeline and its .nothing scenes. Use for shots, cuts, artwork, character rigs, gesture timing, animation or project covers in a film folder.
---

# Author a Nothing film

Read `composition.timeline` and the scenes it places at the requested time. The index owns output rate, canvas size, tracks and row timing. The starter row `[72,108) V1 scenes/main.nothing` plays the base scene for project frames 72 through 107 after the motion studies and camera close-up. A row without an in-point starts the scene at time zero.

For a first edit, change the word in `scenes/main.nothing` and render frame 72. Lower the frame-23 `translate-y` value in `scenes/period.nothing` for a higher bounce. In the starter timeline, `track V2 off` hides the period in the wide shot and `track A1 on` enables the tap at project frame 88.

Edit a scene for artwork and local animation. Edit a timeline row for the timing of that use. For a standalone `.nothing` master, edit the `<sequence>` that owns the cut. Preserve authored frame or second units on cuts and keys. A shared scene edit reaches every placement. To change the artwork in one use, copy the scene under a new name and retarget that row. Keep media references relative to the file that names them.

This example rectangle fades in over its first 12 authored frames.

```xml
<scene width="1920" height="1080" frame-rate="24" background="#121821FF">
  <shape translate-x="400" translate-y="216" opacity="0">
    <rect width="560" height="240"/>
    <fill><paint><solid color="#64B5F6FF"/></paint></fill>
    <animate attributeName="opacity" fill="freeze">
      <key frame="0" value="0" ease="linear"/>
      <key frame="12" value="1"/>
    </animate>
  </shape>
</scene>
```

Use increasing resolved times for animation keys. Keep at least one placement in the index. For ordinary labels, request installed Arial with `font-family="Arial"`. Use `ncf-fonts.json` to pin specific font files when a project requires reproducible output.

The published guides cover film workflows and scene syntax. [Film authoring](https://nothing.graphics/docs/film) · [.nothing manual](https://nothing.graphics/docs/format)

## Review a standalone 3D shot

On an Apple silicon Mac, [Afterglow](https://nothing.graphics/docs/film/examples/afterglow)
pairs one camera with a rigid USD set. Open `studio/main.nothing` directly.
Look at the moving Draft before requiring `render --final` for the frame
you want to approve. This experimental studio occupies the whole shot and
cannot be placed on a timeline.

## Place and turn artwork

The shape above places its center at (400, 216). Key only the shape's `rotate` to turn it in place. Key only the rectangle's `width` to grow it equally to the left and right. To make a bar grow from its left edge instead, write `anchor-u="0"` on the rectangle. Its omitted vertical axis still selects the midpoint.

For a hinged assembly, put the group origin at the hinge using `translate-x` and `translate-y`. Place each child relative to the hinge and key the group's `rotate`. Editing one child then preserves the hinge. An explicit `pivot-x` or `pivot-y` selects a different turning point in the group's local units.

If the CLI is available, run `nothing check .` and render frames that prove the change. For the fade above, compare frames 0, 6, and 12. Use a new output directory for each render. Use `nothing` on PATH or the absolute executable named by `NOTHING_BIN`. You can open the film in the viewer and scrub to the same frames.

## Paint a shape or bend an image

Choose a PNG, JPEG, static WebP, single-image GIF or static SVG. Match the suffix to the file contents. In a scene under `scenes/`, replace the example rectangle’s solid fill with `<fill><paint><image href="../assets/badge.svg"/></paint></fill>` to center and crop that artwork to the rectangle.

A `mesh` can link the same file and bend it. When replacing a texture, preserve its dimensions, origin and transparent margins. Use the oriented JPEG size or the full GIF canvas. Give an SVG texture a `viewBox` or explicit dimensions and convert text to paths. Use timed sequences for animated GIF or WebP. Run `nothing check .` and review the texture at rest and in motion. [Still images](https://nothing.graphics/docs/format/spec/still-images) · [Painted meshes](https://nothing.graphics/docs/format/spec/painted-meshes)

## Direct a character

For a complete project from scratch, follow [Animate two characters from one drawing](https://nothing.graphics/docs/film/character-motion). It uses a robot with one blink control, one gesture, two placements and a timeline. The [film guide](https://nothing.graphics/docs/film#animate-a-character) shows how to retime Wren’s wave or reverse Arcade’s head turn.

1. Find the timeline row at the requested project frame. Account for its in-point, then follow each `sequence` into the scene it references. Identify the copy the user means before editing.
2. For a shared gesture, keep `animate` tracks on their property owners and give them one action ID. Edit a local key to change every play. Edit a single `play` start to move one occurrence. Leave unrelated tracks alone.
3. For one copy, edit the `performance` inside its referencing `sequence`. Add one if absent. Keep other assignments intact. A delay such as `tilt.delay=6f` shifts all plays of the named action by six source frames. A recording such as `blink=0@16f,1@18f,0@20f` closes and reopens the eyes independently. Confirm those names in the referenced scene. A controllable morph needs both bounds. [Character performances](https://nothing.graphics/docs/format/spec/performances)
4. Run `nothing check .` and compare the same project frames before and after. Include the old and new contact frames, a return to rest and an unchanged copy. In the robot lesson, removing the delay aligns frames 12 and 32 while only the right robot blinks at 18.

## Author a project cover

When the task calls for a cover, edit the starter `thumbnail.nothing` from `nothing init`. For existing projects, add it beside `composition.timeline` or beside the standalone scene opened as the project. Give the cover its own viewport and clock. Place it in a timeline row only if it should also appear in the film. Frame zero is the resting picture in Electron Recent Projects. An animated cover can play on hover. For shared artwork, reference another scene with `<sequence>` and keep the path relative to the cover.

Pass the cover path directly to the CLI.

```sh
nothing_cli=${NOTHING_BIN:-nothing}
"$nothing_cli" check thumbnail.nothing
review=$(mktemp -d)
"$nothing_cli" render thumbnail.nothing --frames 0 --out "$review/cover"
```

For animation, also render a later frame within the cover's own duration that shows the intended motion. The host chooses how to present and refresh its cover.
