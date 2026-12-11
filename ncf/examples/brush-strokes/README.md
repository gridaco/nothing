# Brushed strokes

One scene for each point that the [review of 2026-12-11](../../rfcs/artistic-strokes/README.md#the-review-of-2026-12-11) settled about [brushed strokes](../../spec/brush-strokes.md). Each is a complete scene beside one artwork file, written to be as short as its picture allows. The format owner approves the stretch rules by looking at these renders.

| Scene | The point | Where to look |
| --- | --- | --- |
| [arrow.nothing](arrow.nothing) | Artwork is a box and its ink. | The small specimen at the top left shows [arrow.svg](assets/arrow.svg) as a picture, in the file's own blue, inside a hairline drawn on its box. The large arrow is the same file laid along a route by a brush, in the stroke's vermilion. The mark has the picture's silhouette and none of its color. |

## Render one

Run these from the repository root. N4 writes PNG frames, and the standalone preview writes one frame as SVG.

```sh
(cd n4 && just host-native)
n4/target/debug/n4 render ncf/examples/brush-strokes/arrow.nothing --frames 0 --out /tmp/arrow
cargo run --manifest-path ncf/Cargo.toml -p ncf-preview -- ncf/examples/brush-strokes/arrow.nothing --frame 0 -o /tmp/arrow.svg
```

## The artwork

Every file under [assets/](assets/) is original work made for these examples and dedicated to the public domain under CC0-1.0. None derives from a film, a photograph or another artist's brush. `arrow.svg` is path data written by hand.
