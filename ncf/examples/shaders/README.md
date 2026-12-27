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
one. Run these from the repository root. A shader is a program, so the engine
runs it only with your consent:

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

| [lake.nothing](lake.nothing) | Frame 0 | Frame 72 |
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

## Recipes

![Six cards with a striped lighthouse, mist over a shore, a print in two inks, a negative, a boat with an outline and a moon that glows.](recipes/recipes.webp)

Six more shaders of a few lines each, for things that come up again and again.
Copy one and change it. [One scene](recipes/recipes.nothing) shows them all.

| Shader | What to take from it |
| --- | --- |
| [stripes.wgsl](recipes/stripes.wgsl) | **A pattern.** Points count from where the tower stands, so they are negative to the left of it and above. `fract` counts on evenly there. `%` keeps the sign, and stripes made with it stop at zero. |
| [mist.wgsl](recipes/mist.wgsl) | **Noise and a clock.** The scene keys `time` from its first frame to its last. The noise comes from whole numbers, so every graphics card gives the same. |
| [two-inks.wgsl](recipes/two-inks.wgsl) | **How dark a color looks.** Add up its three numbers, green the most and blue the least, and take the square root. |
| [negative.wgsl](recipes/negative.wgsl) | **Another color.** Divide by the alpha, change the paint, and multiply again. |
| [outline.wgsl](recipes/outline.wgsl) | **What is near.** `source` finds out, here 48 times for each point, and `reach` makes room for the line. Such looks around take most of a shader's time, so use as few as will do. |
| [light.wgsl](recipes/light.wgsl) | **A glow.** The filter blurs first, and this gives the blur its color. The moon and its glow are two layers, and the one with the glow has `blend-mode="screen"`. |

| [recipes.nothing](recipes/recipes.nothing) | Frame 0 | Frame 12 |
| --- | --- | --- |
| Stripe (130, 93) | #C8402F | #FFFDF6 |
| Stripe left of zero (126, 93) | #C8402F | #FFFDF6 |
| Mist in the sky (248, 20) | #DFECF3 | #C2DDEC |
| Mist on the water (210, 98) | #C5DAE3 | #A4C7D6 |
| Clear water (300, 112) | #9CC3D3 | #9CC3D3 |
| Sky in two inks (350, 20) | #EAD8AD | #EAD8AD |
| Wall in two inks (374, 76) | #393C5E | #393C5E |
| Sky in the negative (30, 140) | #4F2B16 | #4F2B16 |
| Wall in the negative (54, 196) | #56B9D9 | #56B9D9 |
| Outline of the boat (206, 200) | #FFFFFF | #FFFFFF |
| Water beside it (200, 200) | #5FA8C4 | #5FA8C4 |
| Glow (448, 148) | #777383 | #777383 |
| Night beside it (350, 140) | #283B6A | #283B6A |

Each value may differ by 2 of 255 here, too.

## If you know GLSL

| GLSL | WGSL |
| --- | --- |
| `vec2`, `vec4`, `mat2` | `vec2f`, `vec4f`, `mat2x2f` |
| `float x = 1.0;` | `let x = 1.0;`, or `var x = 1.0;` if it changes later |
| `float wave(float x)` | `fn wave(x: f32) -> f32` |
| `if (a) b = c;` | `if a { b = c; }` |
| `a ? b : c` | `select(c, b, a)` |
| `mod(x, y)` | `y * fract(x / y)` |
| `atan(y, x)` | `atan2(y, x)` |
| `fragCoord`, y upward | `p`, in the units of the layer or the frame, y downward |
| `iResolution` | `bounds().zw`, the width and the height of the box |
| `fragCoord / iResolution.xy` | `(p - bounds().xy) / bounds().zw`, y downward |
| `texture(iChannel0, uv)` | `source(p)` |
| `iTime` | A control with keys, as in [mist.wgsl](recipes/mist.wgsl) |
| `uniform`, `#define` | An input of `effect`, `const` |

The original artwork and all shaders are dedicated to the public domain under
CC0-1.0.
