# An evening at the lake

![Night falls over a house by a lake. Its reflection ripples, and the windows stay lit.](lake.webp)

Two small [shaders](../../spec/filters.md#shaders) do what no other step of a
filter can. Both are provisional, like the rules they follow.

- [ripple.wgsl](ripple.wgsl) bends the reflection. The [lake](lake.nothing)
  places the same [shore](shore.nothing) twice, and the second one stands on
  its head with the shader in its `filter`. Keys on `phase` move the waves.
- [dusk.wgsl](dusk.wgsl) turns the whole picture from day to night. The camera
  owns it, so it works on the finished frame. Keys on `amount` bring the night
  in between frames 24 and 72. Whatever is almost white keeps its light, so the
  windows stay lit in the house and in the water.

The scene takes 96 frames at 24 fps, and the picture above shows every second
one. Run these from the repository root. A shader is a program, so Nothing runs
it only with your consent:

```sh
(cd runtime && just host-native)
runtime/target/debug/nothing render ncf/examples/shaders/lake.nothing --allow-shaders --frames 0,72 --out /tmp/lake
```

The standalone preview can't run a shader. With `--best-effort` it draws the
lake without them:

```sh
cargo run --locked --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/examples/shaders/lake.nothing --frame 0 --best-effort -o ncf/target/lake.svg
```

## Expected samples

Each value may differ by 2 of 255. Pixels count from the top left corner.

| Pixel | Frame 0 | Frame 72 |
| --- | --- | --- |
| Sky (20, 20) | #BFDCEB | #283B6A |
| Sun or moon (356, 40) | #FFF8E2 | #FFF8E2 |
| Wall (243, 136) | #B9552F | #1A1729 |
| Window (230, 124) | #FFF1C4 | #FFF1C4 |
| Wall in the water (243, 164) | #B07660 | #1B1E36 |
| Window in the water (230, 176) | #E1E3C9 | #E1E3C9 |
| Open water (100, 262) | #9CC3D3 | #21335D |

## Try an edit

Set the ripple's `height` from 5 to 0. The water lies still, and the reflection
is a clean mirror of the shore. At frame 0 the pixel (265, 210) changes from the
chimney, #7A5A54, to the hill behind it, #93B8B3. Nothing above the shore
changes.

The original artwork and both shaders are dedicated to the public domain under
CC0-1.0.
