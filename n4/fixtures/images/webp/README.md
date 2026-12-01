# WebP controls

Run `just fixtures` or use the adjacent recipe for a single output. [Shared drawing and ICC profile](controls.py) · [Fixture setup](../../README.md#prepare-fixtures)

The decal carries the authored pixels. The opaque and alpha lossy PNGs record libwebp's decoded pixels. The linear RGB PNG records LittleCMS's conversion to sRGB. The tests compare every pixel after premultiplying, require exact alpha, and allow one RGB code value for lossy reconstruction or ICC conversion. The two-frame animation covers variable holds and color conversion.

The [patch recipe](patches.webp.py) paints three 2×2 opaque patches on a 4×2 transparent canvas with 40/80/20 ms holds. After red clears on disposal, the left half shows the footage underneath the green frame. The container omits the alpha flag.
