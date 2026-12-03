---
name: n4-film
description: Author or revise an N4 film by editing composition.timeline and its .nothing scenes. Use for shots, cuts, artwork, or animation in an N4 film folder.
---

# Author an N4 film

Read `composition.timeline` and the scenes it places at the requested time. The index owns output rate, canvas size, tracks and row timing. A V1 row such as `[0,48) V1 main.nothing` plays `main.nothing` for project frames 0 through 47. A row without an in-point starts the scene at time zero.

Edit a scene for artwork and local animation. Edit a timeline row for the timing of that use. For a standalone `.nothing` master, edit the `<sequence>` that owns the cut. Preserve authored frame or second units on cuts and keys. A shared scene edit reaches every placement. To change the artwork in one use, copy the scene under a new name and retarget that row. Keep media references relative to the file that names them.

Expand `main.nothing` to add the first shot. This rectangle fades in over its first 12 authored frames.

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

## Place and turn artwork

The shape above places its center at (400, 216). Key only the shape's `rotate` to turn it in place. Key only the rectangle's `width` to grow it equally to the left and right. To make a bar grow from its left edge instead, write `anchor-u="0"` on the rectangle. Its omitted vertical axis still selects the midpoint.

For a hinged assembly, put the group origin at the hinge using `translate-x` and `translate-y`. Place each child relative to the hinge and key the group's `rotate`. Editing one child then preserves the hinge. An explicit `pivot-x` or `pivot-y` selects a different turning point in the group's local units.

If the CLI is available, run `n4 validate .` and render frames that prove the change. For the fade above, compare frames 0, 6, and 12. Use a new output directory for each render. Run the CLI through `n4` on PATH or the absolute executable named by `N4_BIN`. With the viewer alone, open the film and scrub to the same frames.
