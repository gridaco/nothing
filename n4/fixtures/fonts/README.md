# N4 Grid Sans

An original stroke-drawn face for reproducible text layout, the native timeline and the example films. The drawing includes Latin letters, digits, punctuation, an ffi ligature, an accented e, a combining acute and three Hebrew letters used in the bidirectional selection test. The pen coordinates in the generator are the source for the outlines. Both the drawing and the generated font carry the [CC0 dedication](../../LICENSES/CC0-1.0.txt).

The [stroke recipe](N4GridSans.ttf.py) writes `N4GridSans.generated.ttf`. Generate it with `just fixtures` or run the recipe in the [fixture Python environment](../README.md#prepare-fixtures). Signal Atlas and Field Unit carry byte-identical copies so each project opens on its own. Update those copies when changing the drawing.

## N4 IME Witness

The [IME fixture recipe](N4Ime.ttf.py) adds original stroke drawings for a small set of Chinese, Japanese and Korean composition samples to Grid Sans. It provides distinct glyphs for Hangul, kana and Han characters so the editor harness can verify both the draft picture and the committed result with a pinned font. The drawings and generated face carry the same [CC0 dedication](../../LICENSES/CC0-1.0.txt).
