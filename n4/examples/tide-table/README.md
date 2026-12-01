# Tide Table

A five-second harbor gauge. As the water rises, its shape carries the
surface line, current marks, readout, and buoy. At high water the buoy drifts
sideways on its own. The vessel and ruler are fixed. [Scene](tide.nothing) · [Timeline](composition.timeline)

From `n4/`, run `just editor examples/tide-table --frame=67`, or render the
checkpoints after a native build.

```sh
just host-native
review=$(mktemp -d)
target/debug/n4 validate examples/tide-table
target/debug/n4 render examples/tide-table --frames 0,36,60,67,74,108 --out "$review/frames"
```

- **Change the tide.** In the `Water surface` rectangle's `y` track, change
  the keys at `time="5/2s"` and `frame="74"` from `202` to `226`. At frame 60,
  the waterline, readout, and buoy all move down 24 pixels. The ruler holds
  its place, and frames 0 and 108 keep their original low water level.
- **Change the drift.** In the `Drifting buoy` group's `u` track, change
  `frame="74"` from `0.55` to `0.72`. At frame 74, the buoy moves about 60
  pixels to the right, along the same waterline. The water and readout
  stay in place.

The water rectangle supplies the attachment bounds. `v="0"` puts each
attachment on the top edge. `u` chooses a share of the width, from the left
edge at zero to the right edge at one. The readout offsets itself from the
right edge in its own units. The geometry mask on the enclosing group keeps
the water inside the vessel. [Attached drawables](../../../ncf/spec/attached-drawables.md)

The artwork and copy are original to Nothing. The artwork, copy and type are covered by
[CC0 1.0](../../LICENSES/CC0-1.0.txt).

| Asset | Origin |
| --- | --- |
| Aileron Black | Aileron 1.102 by Sora Sagano, shared by the example projects. [Shared font](../../fixtures/fonts/Aileron-Black.otf) |
| N4 Grid Sans | Drawn in this repository. [Font source](../../fixtures/fonts/N4GridSans.ttf.py) |
