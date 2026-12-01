---
name: n4-film
description: Author or revise an N4 film by editing composition.timeline and its XML sequences. Use for shots, cuts, artwork, or animation in an N4 film folder.
---

# Author an N4 film

Read the film's `composition.timeline` and the sequence files it places at the requested time. The index owns frame rate, canvas size, tracks, and cut timing. A V1 row such as `[0,48) V1 main` plays `main.xml` for project frames 0 through 47. Without an in-point, sequence animation starts at local frame 0 when the placement starts.

Edit a sequence for artwork and local animation. Edit a row for placement or duration. Every placement of a sequence shares its artwork. To change one use, copy the sequence under a new name and retarget that row. Keep media references relative to the file that names them.

For a first shot in the blank starter, expand `main.xml` and add artwork. This rectangle fades in over its first 12 local frames.

```xml
<sequence background="#121821">
  <rect name="Title plate" x="120" y="96" width="560" height="240" fill="#64b5f6">
    <animate attributeName="opacity">
      <key frame="0" value="0"/>
      <key frame="12" value="1"/>
    </animate>
  </rect>
</sequence>
```

Use increasing local frame numbers for animation keys. Keep at least one placement in the index.

If the CLI is available, run `n4 validate .` and render frames that prove the change. For the fade above, compare frames 0, 6, and 12. Use a new output directory for each render. Run the CLI through `n4` on PATH or the absolute executable named by `N4_BIN`. With the viewer alone, open the film and scrub to the same frames.
