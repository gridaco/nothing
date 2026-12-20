# RALLY

A 12-second launch film for a fictional table-tennis club in Seoul.
A ball bounces off the letters, becomes the dot in a question mark
and returns as part of the club logo. The same five cuts run at
60 fps in widescreen and portrait.

## Direct the type

| Film frames | Shot | Edit |
| --- | --- | --- |
| 0–119 | READY? | The ball compresses E and D. The baseline stays fixed. Adjust the squash in `ready`. |
| 120–239 | SERVE | One word supplies every moving strip. Change it once in `serve.nothing`. |
| 240–389 | SPIN | Two rings rotate in opposite directions around a readable center. Change either rotation in `spin`. |
| 390–509 | SMASH | The type compresses on impact, then leaves a stack of alternating prints. Change the spacing in `smash`. |
| 510–719 | RALLY | A wall of flyers clears to one wordmark. Change the four location and opening keys in `lockup`. |

Try changing `SERVE` to `DRIVE` in a copy of `serve.nothing`.
Open the **project folder** to see the complete result. That one source
is deliberately only a strip tall. Compare frames 144 and 168, then
check that 119 and 240 stayed the same. The tall layout uses the same
word three times. Rebuilding from Python creates a new project.

The timing of the hits lives in [effects.py](effects.py). The optional
track contains only short plastic taps, a paddle impact and air movement.
It uses the Python standard library. There is no music or narration.

## Make both cuts

Use Python 3.11+ with the local [libnothing trial](../../README.md).
Run from `runtime/` and choose fresh output folders. A compatible Nothing build,
Metal and Helvetica Neue are required to render. The wide design is
1920 × 1080. The tall design is 1080 × 1920.

```sh
python ../sdk/python/experiments/rally/rally.py .local/rally-wide --sound
python ../sdk/python/experiments/rally/rally.py .local/rally-tall --vertical --sound
python -IB -m unittest discover -s ../sdk/python/experiments/rally
nothing check .local/rally-wide
nothing render --strict .local/rally-wide --frames 19,96,144,168,316,424,465,630 --out .local/rally-review
nothing export --strict .local/rally-wide --out .local/wide.mp4
nothing export --strict .local/rally-tall --out .local/tall.mp4
```

Omit `--sound` for picture only. Each timeline references plain NCF
drawings and optional PCM audio. The cover references the last shot
at its local frame 120, corresponding to film frame 630.

## What transferred

[DIA’s Nike Statement House](https://dia.tv/project/nike-statement-house/)
derived type movement from basketball. [Tendril’s So Many Ways To Air](https://tendril.studio/work/nikemanywaystoair/)
explores how type can participate in the action. Here the ball gives
the type its timing, weight and direction. No material from either
campaign is used in the film.

The word widths and curved lettering in [rally.py](rally.py) are
art-directed for these particular capitals in Helvetica Neue on macOS.
New words or fonts can need new spacing. The cut uses the public
Python API. No text measurement or per-glyph selection is implied.
See the [trial results](../../../../runtime/wg/sdk-harness/film-animation.md#rally).

Original vector artwork, lettering layouts and foley for this example
are dedicated under [CC0 1.0](../../../../runtime/LICENSES/CC0-1.0.txt).
No font files are bundled.
