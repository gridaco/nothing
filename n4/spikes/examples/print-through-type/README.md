# Print through type

An eight-second cycling opener. The riders keep moving through the letters of **RIDE**. Inside each stroke their jerseys, wheels and the road turn into midnight-blue dots on warm paper. On the last beat the photograph falls away and the print fills the frame. The film runs at 1280 × 720 and 24 fps, with an original score. [Watch the film](preview.mp4)

![Frame 60. The peloton passes behind the headline, printed in halftone inside the letters and photographed outside them.](poster.jpg)

## What it shows

One piece of footage is drawn twice, and a live headline decides where each drawing shows.

- [print.xml](print.xml) takes its footage from the `source` of the sequence. The lower `<footage>` layer runs [effects/print.wgsl](effects/print.wgsl), a shader that belongs to this project.
- Above it, an isolated group `<g>` draws the same frame in full colour. The headline in that group uses `blend="destination-out"`, which opens the letter shapes in the group and lets the print show through.
- The headline is editable text. The print follows whatever the letters are.

## Open it

From the N4 checkout:

```sh
just viewer spikes/examples/print-through-type --frame=60
```

## What to try

| Edit | Where | What to look for |
| --- | --- | --- |
| Change the word to `RUN` | [print.xml](print.xml), the `Headline` text | At **frame 60** the print fills the new letters. A wider word needs a smaller `size`. |
| Change the ink and the paper | The first lines of [effects/print.wgsl](effects/print.wgsl) | `ink` and `paper` are colours in linear light. `pitch_px` is the distance between dots and `screen_angle` turns the screen. |
| Hold the photograph longer | `Clean plate`, its `opacity` track | Move the keys at 132 and 153 later. The print takes over at **frame 170** in the original. |
| See the photograph alone | `Ink on paper` | Set `<filter source="effects/print.wgsl" amount="0"/>`. The letters then open onto the same photograph and disappear. |

## Where it comes from

This is an N4 study made for the engine's footage filters, moved here with a new headline and a public-domain typeface. The shader computes the tone at each pixel against a screen of dots 8 pixels apart, turned 17 degrees, so spokes and jersey patterns keep their detail inside a dot.

## Asset provenance

The project is original N4 example work around one public-domain recording, dedicated to the public domain under [CC0 1.0](../../../LICENSES/CC0-1.0.txt).

| File | Origin |
| --- | --- |
| `assets/ride.mp4` | Filmed by Benoît Prieur at the Paris–Tours cycling race on 9 October 2016 and published by him under CC0. [Original and rights statement](https://commons.wikimedia.org/wiki/File:Paris-Tours_2016_-_passage_du_peloton.webm). The plate is frames 129–320 of the original, one continuous shot, cropped to 1280 × 720 at (632, 300), conformed from 30000/1001 to 24 fps and encoded as H.264 without its sound. The original carries no colour tags, and the plate reads it as limited-range BT.709. |
| `assets/score.wav` | An original cue of paper friction, steel tines and press strikes, synthesized by [author/score.py](author/score.py). Stereo 48 kHz PCM. Run `python3 author/score.py` in this folder to make it again. It needs NumPy. |
| `assets/Aileron-Black.otf` | Aileron 1.102 by Sora Sagano, published at [dotcolon.net](https://dotcolon.net/fonts/aileron/) under CC0 1.0. The file states "No Rights Reserved". It is unchanged. |
| `effects/print.wgsl` | Written for this project. |
| `poster.jpg`, `preview.mp4` | Frame 60 and the full film, rendered from this project by N4. The preview is scaled to 960 × 540 and encoded again to keep the checkout small. |
