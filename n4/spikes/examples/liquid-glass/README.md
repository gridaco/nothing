# Liquid glass

A six-second fragrance spot for Atelier Oriel, a house that does not exist. Two pieces of clear glass float over marbled silk. A drop approaches a capsule, draws a neck out of its side, settles into one lens and peels away again. The silk drifts under both. The film runs at 1280 × 720 and 30 fps, with an original cue. [Watch the film](preview.mp4)

![Frame 54. A neck of glass has just joined the drop to the capsule, and the threads of the silk bend through it.](poster.jpg)

## What it shows

One keyed number drives a material that belongs to the project.

- `<backdrop source="effects/fusion.wgsl">` in [confluence.xml](confluence.xml) is a layer that reads the picture under it through a shader. The shader draws both bodies, joins them and bends the silk through the result.
- `<param name="gap">` is the distance between the two bodies in pixels. Its keys are the whole performance: the approach, the contact, the overshoot, the rest and the release.
- The silk, the house name and the title are ordinary layers. The glass refracts whatever lies under it.

## Open it

From the N4 checkout:

```sh
just viewer spikes/examples/liquid-glass --frame=54
```

## What to try

| Edit | Where | What to look for |
| --- | --- | --- |
| Hold the two apart longer | `gap`, the key at frame 13 | Move it to frame 30. At **frame 38** the drop has only begun to move. |
| Stop short of joining | `gap`, the keys from 63 to 120 | Set their values to `44`. The neck forms and the two never become one lens. Compare **frame 89**. |
| Change what lies under the glass | `Marbled silk` | Replace `assets/silk.jpg` or move its `translate-x` keys. The lens bends the new picture with no change to the shader. |
| Change the title | `Fragrance name` | The text is live. Put it under the glass by moving it above `Optical window` in the file. |
| Reshape the bodies | [effects/fusion.wgsl](effects/fusion.wgsl), `fusion_field` | The capsule and the drop are two distance fields joined by a smooth union. |

Scrub **0, 47, 54, 89, 146 and 163** for the six poses: apart, near, bridged, joined, pinching and released.

## Where it comes from

This is an N4 study made for animated shader inputs, moved here with a new plate and public-domain typefaces. The glass is an art-directed two-dimensional approximation and not a simulation.

## Asset provenance

Atelier Oriel and Confluence are fictional. The project is original N4 example work, dedicated to the public domain under [CC0 1.0](../../../LICENSES/CC0-1.0.txt).

| File | Origin |
| --- | --- |
| `assets/silk.jpg` | Painted by [generate.py](generate.py) from sums of smooth random fields. Run `python3 generate.py` in this folder to paint it again. It needs NumPy and Pillow. |
| `assets/accord.wav` | An original cue of two bowed tones and struck partials, synthesized by [author/accord.py](author/accord.py). Stereo 48 kHz PCM. Run `python3 author/accord.py` in this folder to make it again. It needs NumPy. |
| `assets/Seshat.otf`, `assets/Aileron-Regular.otf` | Seshat 1.000 and Aileron 1.102 by Sora Sagano, published at [dotcolon.net](https://dotcolon.net/) under CC0 1.0. Each file states "No Rights Reserved". The files are unchanged. |
| `effects/fusion.wgsl` | Written for this project. |
| `poster.jpg`, `preview.mp4` | Frame 54 and the full film, rendered from this project by N4. |
