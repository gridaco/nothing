# Creator fixtures

These projects exercise native edits against original graphics and synthetic media dedicated to [CC0 1.0](../../../LICENSES/CC0-1.0.txt). The Gaussian blur shader was the engine's own, under the [software license](../../../LICENSE).

**They are records.** They are written in JSON, as projects were before NCF, with titles, rectangles, paths and SVGs as layers. `nothing` stopped opening them when scenes moved to NCF (`0f9e99a9c`), and the engine's tests read them last in `c2b8bce08`. What a scene can't do of it yet is in the [NCF backlog](../../../wg/todos/ncf.md).

## Product edit

The two takes simulate an audio application's hum removal. Take A switches at frame 48, Take B at 78. Each has a matching 48 kHz mono FLAC stem. The revised project swaps takes and lengthens the title. Inspect frame 60 for the changed switch state and line breaks. [Original](product.json) · [Revision](product-revised.json)

## Synthetic chart

Seven invented readings drive an SVG line over separate axes and two synthesized stems. The revision moves the reveal from frames 18–171 to 24–177 and raises the axes' ink effect from 16% to 82%. The chart and material project share an H.264 plate. [Original](chart.json) · [Revision](chart-revised.json)

## Gradient and wrapped backplate

The [material project](material.json) combines an [SVG illustration](stereo-field.svg) with a wrapped paragraph. The SVG overlaps paths inside a group at 65% opacity and uses a gradient stroke. The title's backplate follows the longest measured line and laid-out height with authored padding.

## Running the trials

- The [path edit](path.json) clips four fills with a curved mask. Its check moves a control point and the group, undoes both, reopens the project and compares the export.
- The [frosted caption](frost.json) blurs the video under an animated card. Scrub frames 45–120 to see the trace cross the caption.
- The [exposure edit](exposure.json) samples moving graphics four times over a 360° shutter and holds the source picture across each interval. Frame 8 checks the moving reveal. Frames 10–13 check the hard cut and source holds.

They need a program from before `0f9e99a9c`, called `$OLD` here. Run them from `runtime/` on a Metal-capable Mac with FFmpeg and Python with Pillow and NumPy. Use fresh output directories.

```sh
just fixtures
python3 -B fixtures/projects/creator/verify.py "$OLD" /tmp/nothing-creator-review --movies
python3 -B fixtures/projects/creator/exposure-check.py --cli "$OLD" --out /tmp/nothing-exposure-review
python3 -B fixtures/projects/creator/material-check.py "$OLD" /tmp/nothing-material-review
python3 -B fixtures/projects/creator/path-check.py "$OLD" /tmp/nothing-path-review
python3 -B fixtures/projects/creator/frost-check.py "$OLD" /tmp/nothing-frost-review
```

The JSON projects, SVG artwork and shaders are the authored test inputs. Each movie or stem has an adjacent Python source that builds its local `*.generated.*` file. For example, run `python3 -B fixtures/projects/creator/take-b.mp4.py` to rebuild Take B's picture. The take picture sources use the generated fixture font.
