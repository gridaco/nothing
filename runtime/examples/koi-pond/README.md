# Koi Pond

Two koi cross a pond painted in ink and wash on warm paper, seen from above.
Every mark in the film is a brushed stroke: a path, a width, and artwork laid
along it. The film is 1920 × 1080 at 24 fps and runs six seconds.
[Scene](pond.nothing) · [Timeline](composition.timeline) · [Brush strokes](../../../ncf/spec/brush-strokes.md)

- **0–1 s.** The brush lays the open water, the far bank and the deep water
  in drawings held for two frames. The reeds follow blade by blade, then the
  lily pads. The larger koi slides in from the right.
- **1–3 s.** The larger koi crosses the pond. The smaller one comes in along
  the bottom, under the lily pads.
- **3 s.** The larger koi turns. A ring writes itself round the turn and a
  second follows. Both spread and fade.
- **4 s.** The smaller koi turns up out of the deep water, and its rings
  follow.
- **4.5–6 s.** The larger koi swims off along the far bank. The smaller one
  heads up the middle. The reeds sway throughout.

From `runtime/`, open `just editor examples/koi-pond --frame=90` or render the
review frames with the native CLI.

```sh
just host-native
review=$(mktemp -d)
target/debug/nothing check examples/koi-pond
target/debug/nothing render examples/koi-pond --frames 0,12,24,48,72,90,102,120,143 --out "$review/frames"
```

## How each part is brushed

| Part | Artwork | What the brush does |
| --- | --- | --- |
| Koi | `koi.png`, `koi-back.png` and `koi-spots-a.svg` or `koi-spots-b.svg`, three strokes on one route | The box holds the tail fin at its start and the head at its end. `slice="144 272"` keeps both whole while the body bends through each turn. The trim end carries the head along the route and the start follows six frames behind, so the fish swims. The three strokes share the trim, so the spots stay on the body. [Protected ends](../../../ncf/spec/brush-strokes.md#protected-ends) |
| Ripples | `ripple.svg` on a circle | The trim runs 1.14 laps, so the dry end of the line passes over the bead where the brush landed. The circle's radius grows while the line writes on. [Closing a loop](../../../ncf/spec/brush-strokes.md#closing-a-loop) |
| Reeds | `reed.svg` | The band has no taper of its own. `stroke-profile-widths` and `stroke-profile-positions` swell it, pinch it and draw it to a point, where its dry strands flick out. [Width along a piece](../../../ncf/spec/brush-strokes.md#width-along-a-piece) |
| Water and lily pads | `wash.png`, `lily-pad.png` | The brush reads each PNG by its alpha as tone, so one wash paints the water in three colors. A lily pad is one lap round a circle whose radius is half the stroke width. The trim stops short of a full lap to leave the notch. [Tonal artwork](../../../ncf/spec/brush-strokes.md#tonal-artwork) |

Each brush here uses `type="stretch"`. Refitting keeps the head and tail
on the moving koi, and lets a ripple travel past its starting point. The
spots, ripples and reeds use opaque SVG ink. The koi bodies, water and pads
use PNG alpha. The paper is an ordinary image fill.

## Edits to try

Try these edits in a copy of the project.

1. Drag one anchor of the larger koi's route. In its path, replace
   `1720 540 1380 580C1180 603` with `1720 740 1380 780C1180 803`. This moves
   the anchor at (1380, 580) and both of its handles down by 200. Compare
   frames 24 and 48. The koi now slides under the large lily pad and climbs
   into its turn. Its body bends along the new curve, and its head and tail
   fin keep their shape. Trim positions count in lengths of the route, so on
   the longer path the koi swims a little faster and keeps its timing.
2. In `Ripple A, outer ring`, change the last `end` key from `1.69` to `1.55`
   and compare frame 96. The ring now stops after exactly one lap, so its dry
   end meets the bead instead of running over it.

## Assets

`tools/artwork.py` writes every file under `assets/` with the Python standard
library. A fixed seed feeds an integer hash, and the generator computes its
own sines and compresses its own PNG rows, so each file comes out byte for
byte the same on every machine. Run the check from this folder.

```sh
for f in assets/*; do python3 -I tools/artwork.py "${f#assets/}" | cmp - "$f"; done
```

| File | Origin |
| --- | --- |
| `koi.png` | One koi seen from above, its body laid as one loaded stroke that runs drier toward the tail. Original procedural art. |
| `koi-back.png` | The darker stroke along the koi's back, in the same box. Original procedural art. |
| `koi-spots-a.svg`, `koi-spots-b.svg` | The ink patches and eyes of each koi, pressed strand by strand. Original procedural art. |
| `wash.png` | A broad stroke of diluted ink that lands, spreads and runs dry. Original procedural art. |
| `lily-pad.png` | A lily pad unrolled: rim at the top, center at the bottom, and veins running between them. Original procedural art. |
| `reed.svg` | The strands of a reed blade, parting toward a dry end. Original procedural art. |
| `ripple.svg` | A brush-pen line that lands as a bead and parts into dry hairs. Original procedural art. |
| `paper.png` | The paper's tone, darker toward its edges. Original procedural art. |

The scene, the generator and every asset are original to this example and
dedicated under [CC0 1.0](../../LICENSES/CC0-1.0.txt).
