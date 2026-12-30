# Afterglow

A three-second camera move around a tabletop television. Watch the sunset
cross the left edge of the chrome ball. Change one material and follow its
light from the picture to the ball.

[Play the shot](../../docs/media/afterglow/preview.mp4) ·
[Frame 36](../../docs/media/afterglow/poster.webp) ·
[See the color edit](../../docs/media/afterglow/edit.webp) ·
[How Nothing uses N3](../../adapters/n3/README.md)

## Render a copy

Use an Apple silicon Mac with Metal and Node.js 24. If you have the project
ZIP, unzip it and start beside the `studio` folder. Otherwise, start
in an empty directory. The npm package supplies the CLI, OpenUSD, N3,
the movie tools and the editable scene. Each run makes a fresh working copy.

```sh
npm install --save-exact libnothing@0.9.12
bin="$(node --input-type=module -e 'import {resolveRuntime} from "libnothing/runtime"; console.log(resolveRuntime().directory)')"
work="$(mktemp -d ./afterglow.XXXXXXXX)"
if [ -d studio ]; then cp -R studio "$work/shot"; else cp -R "$bin/../examples/afterglow" "$work/shot"; fi
cd "$work"
"$bin/nothing" check shot/main.nothing
"$bin/nothing" render shot/main.nothing --strict --frames 0,36,71 --out live
"$bin/nothing" render shot/main.nothing --strict --frames 0,36,71 --final --out finished
"$bin/nothing" export shot/main.nothing --strict --out afterglow.mp4
```

On a fresh copy, compare `live/001-f0036.png` with `finished/001-f0036.png`.
The same sunset lights both. The moving view uses fewer samples on a
smaller grid. The Final uses 64 samples per pixel at 1280 × 720. Look for
`trace.graphics.n3_live` and `trace.graphics.n3_final` in the respective
`receipt.json` files. Each has a value of one on the matching frame.
The movie contains all 72 Finals at 24 fps.

For the interactive player, follow the [checkout setup](../../adapters/n3/README.md#build-from-source)
and run `just inspect examples/afterglow/studio/main.nothing` from
`runtime/`. Press Space to play. Pause to watch N3 refine a frame.

## Turn the sun blue

In the copy of [paint.usda](studio/paint.usda), find the `Sun` material.
Change its `inputs:emissiveColor` from `(3.4, 0.68, 0.066)` to
`(0.025, 0.72, 3.4)`. Save and run

```sh
"$bin/nothing" render shot/main.nothing --strict --frames 36 --final --out blue
```

Compare `blue/000-f0036.png` to `finished/001-f0036.png`. The disk and
the indicator under the dial share a material. Both turn blue. Their
reflection is a separate light path. The tiny disk near (885, 519) in the
ball should turn blue too. The sky above the clouds stays violet. The
[installed worker check](../../tools/release/verify-examples.mjs) tests
these four places in a temporary copy.

## Source

- [main.nothing](studio/main.nothing) owns the camera move, four area lights
  and sample count. It uses the [standalone studio trial](../../spec/spatial-trial.md).
  This example uses a single shot. There is no timeline or camera baked into the model.
- [paint.usda](studio/paint.usda) defines the materials over
  [set.usdc](studio/set.usdc). The landscape is a stack of thin shapes
  inside the bezel. It uses no bitmap or video.
- [build.py](build.py) makes the geometry, including the LED, ball and
  curved backdrop. To rebuild, put OpenUSD 26.05’s `usdcat` on PATH
  and run `python3 examples/afterglow/build.py` from `runtime/`.
  No generator or SDK is needed to open the checked-in files.
- The scene, geometry, materials, stills and movie were made for Nothing
  and are dedicated to the public domain under [CC0 1.0](../../LICENSES/CC0-1.0.txt).
  [Asset record](../../docs/assets.md)
