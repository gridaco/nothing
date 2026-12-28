# Arcade · A painted character rig

This 30-layer study isolates individual rig controls and provides the
[PNG and WebP comparison](../../../runtime/docs/arcade-webp.md). For the finished
portrait and its editable timeline, open [Arcade V3](../../../runtime/examples/arcade/README.md).

Open [the scene](arcade.nothing) at 24 fps. The eyes move first. The head
follows, the lids close on the turn, and the earrings keep moving as she
looks back and smiles. The four-second loop runs entirely from keys in
the scene. It needs no tracker.

![Arcade turns, blinks and smiles as her hair settles](arcade.webp)

The rig uses [NCF Level 1](../../spec/README.md#character-and-rig-motion).
It explores the layering and motion used in Live2D-style portraits. The
standalone preview and Nothing both read the same scene and PNGs.

For a full body with skinned limbs and two IK chains, try
[Wren](wren.nothing). The [character studies](studies.md) compare the
two rigs and show which parts of each performance still need hand edits.

The [performance studies](performance.md) extend these scenes with a
[delayed wave](acting/README.md), [two independent copies](performers/README.md)
and [a multidirectional face](portrait/README.md). The [visual review](review/README.md) records the owner’s approval of
[character performances](../../spec/performances.md) for Level 1.

## Render the loop

Start in the repository root with Rust and FFmpeg on the path. The
preview embeds [shared fonts](../../tools/ncf-preview/README.md#first-build)
at compile time. The scene itself needs only the supplied PNGs.

```sh
git submodule update --init --checkout third_party/externals/fixtures
bin/check-fixtures
cd ncf
cargo build --release --locked -p ncf-preview
rig=rfcs/rig-primitives
target/release/ncf-preview "$rig/arcade.nothing" --frames 0..95 --png -o - |
  ffmpeg -f image2pipe -framerate 24 -c:v png -i - -an -c:v libx264 -pix_fmt yuv420p arcade.mp4
```

To inspect the smile at frame 68, run the following from the same directory.
Try adding `--set blink=1` to close the eyes without changing the mouth.

```sh
target/release/ncf-preview "$rig/arcade.nothing" --frame 68 --png -o smile.png
```

## Edit the performance

The [scene](arcade.nothing) starts with eight bounded weights. Change the
keys in a copy of the scene, or edit `TAKE` in the [builder](build_examples.py)
and run `python3 build_examples.py` from this folder to regenerate the six painted
scenes and [host.args](host.args). The builder uses Python 3.9 or newer
and its standard library. Run it with `--check` to verify the generated
files and texture dimensions without writing anything.

| Controls | What to look for |
| --- | --- |
| `look`, `turn` | At frame 8 the eyes already look right. The head reaches the same side at frame 24. Both controls run from −1 to 1. |
| `blink`, `lift` | The white folds under the lashes at frames 38–39. Set `blink` from 0 to 1 to close both eyes. Set `lift` from −1 to 1 to move the brows. |
| `mouth`, `jaw` | Mouth 0 is a smile, 1 is open and 2 is round. The jaw opens from 0 to 1. The switch happens near closure so only one outline shows. |
| `tilt`, `breath` | The head tilts toward screen left at frame 68 as the shoulders relax. A tilt of ±1 rolls the head ±6°. Breath runs from 0 to 1. |

## Five focused scenes

Each uses the same [painted parts](art/parts.txt). The columns give the
texture name, left, top, width and height in pixels on the 960 × 920 stage.
The [meshes and warps](../../spec/painted-meshes.md) keep the face, front
hair and back hair at different depths through a turn.

| Scene | What to check |
| --- | --- |
| [Draw order](draw-order.nothing) | Compare frames 0, 24 and 60. The far lock passes behind the face. The brows ride the face warp and tint the bangs from above. [Rule](../../spec/draw-order.md) |
| [Poses](poses.nothing) | The held key at frame 14 switches from smile to round over 0.2 seconds, skipping the open mouth. [Rule](../../spec/poses.md) |
| [Clips](clips.nothing) | The whites clip the irises and highlights. The face clips the moving shadow cast by the fringe. [Rule](../../spec/clips.md) |
| [Host](host.nothing) | A host supplies the turn, gaze and mouth. The scene has no keys. [Rule](../../spec/parameters.md) |
| [Physics](physics.nothing) | Replay the same inputs. Each side has a two-link spring. The roots sway and the tips follow as the turn stops. [Rule](../../spec/physics.md) |

Compare the two host scenes at frame 24. Run this from `ncf/`.

```sh
rig=rfcs/rig-primitives
for scene in host physics; do
  target/release/ncf-preview "$rig/$scene.nothing" $(cat "$rig/host.args") \
    --frame 24 --png -o "$scene.png"
done
```

## Artwork

Arcade is an original character made with image generation. The 30
[PNG textures](art/) group painted layers that move together. The
[animated preview](arcade.webp) is a reduced render of the scene in Nothing.
The project dedicates its rights in these textures and this preview to
the public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
