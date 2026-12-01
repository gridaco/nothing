# Map explainer

Eleven seconds of an explainer about Saltmere, a town that does not exist. A mounted print lies on drafting paper. The camera cuts in and the engraving comes into focus. A highlighter marks two old streets while the focus moves from one name to the other. Then the grid of the New Town is drawn over the fields, one street at a time. The film runs at 1920 × 1080 and 24 fps, with no sound. [Watch the film](preview.mp4)

![Frame 100. The highlighter has marked Rope Walk, and the rest of the plan falls out of focus above and below it.](poster.jpg)

## What it shows

One drawing is seen through four cameras, and everything laid over the plan stays registered to it.

- [plan.xml](plan.xml) holds the plate and all the ink in the plate's own pixels. Four `<camera>` elements frame it, and the `CAM` rows of [composition.timeline](composition.timeline) cut between them.
- A `<source-blur>` on the plate brings it into focus. A second one with a `<focus-band>` keeps one street sharp and moves to the next.
- Each highlighter is a path with `blend="multiply"`, so the engraved name shows through. Its `stroke-end` is keyed.
- The New Town is nineteen named paths in one turned group. Each street has its own start, length and direction.

## Open it

From the N4 checkout:

```sh
just editor examples/map-explainer --frame=100
```

## What to try

| Edit | Where | What to look for |
| --- | --- | --- |
| Mark Rope Walk more slowly | `Rope Walk · highlighter` | Move the last `stroke-end` key from 22 to 40. At **frame 100** the stroke has not reached the end of the name. A key counts from where its layer starts. This one starts 54 frames into `The plate`, which starts at film frame 24, so key 22 is film frame 100. |
| Delay one street | `Street 7` in `The New Town` | Move both its later keys 20 frames on. At **frame 190** that street has barely begun and the others are where they were. |
| Turn the whole grid | `The New Town`, `rotation` | Change `-5` to `-12`. Every street and the title turn together over the same fields. Compare **frame 250**. |
| Cut to the streets sooner | The `CAM` rows of [composition.timeline](composition.timeline) | Change `[24,78) CAM survey` and `[78,156) CAM streets` to meet at 66. The plate, its focus and the ink keep their own timing. |
| Move the focus | The `<focus-band>` of the plate | `center-y` is a height on the plate, in its pixels. Rope Walk lies near 1195 and Tanners Row near 1520. |

The streets of the engraving are part of the picture. The two that the film marks are listed as points at the top of [generate.py](generate.py), and the highlighter paths follow the same points.

## Where the motion comes from

The beats follow a private study of the opening of an editorial explainer about a city's street plan: the taped print, the cut into a blurred plate, the highlighter over two engraved names with a travelling focus, and a grid drawn street by street. That study and its source stay outside this repository. The town, its plan, the names, the framing and the type here are new, and no historical map was used.

## Asset provenance

Saltmere is fictional. The project is original N4 example work, dedicated to the public domain under [CC0 1.0](../../LICENSES/CC0-1.0.txt).

| File | Origin |
| --- | --- |
| `assets/plan.jpg`, `assets/plan-small.jpg`, `assets/desk.jpg` | Drawn by [generate.py](generate.py): the shore, the roads, the houses, the lettering and the aged paper all come from the numbers in that file. Run `python3 generate.py` in this folder to draw them again. It needs NumPy and Pillow. |
| `assets/Seshat.otf` | Seshat 1.000 by Sora Sagano, published at [dotcolon.net](https://dotcolon.net/fonts/seshat/) under CC0 1.0. The file states "No Rights Reserved". It is unchanged. The generator letters the plate with it and the film sets the New Town's title in it. |
| Highlighter, grid, mat and tape | Drawn as paths and rectangles in [plan.xml](plan.xml). |
| `poster.jpg`, `preview.mp4` | Frame 100 and the full film, rendered from this project by N4. The preview is encoded again at a lower rate to keep the checkout small. |
