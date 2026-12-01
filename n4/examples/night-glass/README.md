# Night Glass

A reflection travels across a coated optical plate. The word is cut through
the plate, exposing the mint line behind it. One fill stacks the coating,
a multiply shade, and a screen reflection on the same cutout. The translucent coating softens the mint line underneath it. The line stays sharp in the letters and beyond the plate.
[Scene](glass.nothing) · [Timeline](composition.timeline)

From `n4/`, open `just editor examples/night-glass --frame=24` or render the
review frames with the native CLI.

```sh
just host-native
review=$(mktemp -d)
target/debug/n4 validate examples/night-glass
target/debug/n4 render examples/night-glass --frames 11,12,24,36,48 --out "$review/frames"
```

The scene authors its keys at 30 fps and the timeline plays at 24 fps. The
reflection starts at authored frame 15, which lands at timeline frame 12.
It crosses the glass on a spline, reaches its final position at `1.5s`
(timeline frame 36), and holds there.
[Paint stacks](../../../ncf/spec/graphics.md#paint) · [Key addresses](../../../ncf/spec/animation.md#key-addresses)

Try these edits in a copy of the project.

1. In the Reflection paint, change `#E2FFEDDC` to `#FF7E3BDC` and compare
   frame 36. The right-hand glint warms. The coating on the far left and the
   exposed line keep their colors.
2. Change the Reflection track's `time="1.5s"` to `time="2s"` and render
   frames 36 and 48. The highlight is still arriving at frame 36. It
   reaches the original final position at 48.
3. Replace `LUMEN` with `PRISM` in the text operand and render frame 24.
   The new word punches through the same three paints and reveals the line.
   [Boolean geometry](../../../ncf/spec/graphics.md#boolean-geometry)
4. At timeline frame 24, change the coated glass’s backdrop blur from
   `sigma="6"` to `sigma="0"`. Follow the mint line from the left edge into
   the plate. It comes into focus under the coating while the cutout letters
   keep their sharp edges. [Backdrop blur](../../../ncf/spec/filters.md#backdrop-blur)

The artwork and Grid Sans face are original to Nothing and dedicated under
[CC0 1.0](../../LICENSES/CC0-1.0.txt). [Shared font](../../fixtures/fonts/N4GridSans.ttf) · [Font binding](ncf-fonts.json)
