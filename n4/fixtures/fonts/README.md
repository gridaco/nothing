# N4 Grid Sans

An original stroke-drawn face for reproducible text layout, the native timeline and the example films. The drawing includes Latin letters, digits, punctuation, an ffi ligature, an accented e, a combining acute and three Hebrew letters used in the bidirectional selection test. The pen coordinates in the generator are the source for the outlines. Both the drawing and the generated font carry the [CC0 dedication](../../LICENSES/CC0-1.0.txt).

The [stroke recipe](N4GridSans.ttf.py) writes `N4GridSans.generated.ttf`. Generate it with `just fixtures` or run the recipe in the [fixture Python environment](../README.md#prepare-fixtures). The tracked [Grid Sans fixture](N4GridSans.ttf) is the shared font for the examples and the SDL timeline. Compare the generated font with the fixture when changing the drawing.

## Aileron Black

[Aileron Black](Aileron-Black.otf) is Sora Sagano’s Aileron 1.102. The original file states “No Rights Reserved” and was published under CC0 1.0. [Original typeface](https://dotcolon.net/fonts/aileron/)

## N4 IME Witness

The [IME fixture recipe](N4Ime.ttf.py) adds original stroke drawings for a small set of Chinese, Japanese and Korean composition samples to Grid Sans. It provides distinct glyphs for Hangul, kana and Han characters so the editor harness can verify both the draft picture and the committed result with a pinned font. The drawings and generated face carry the same [CC0 dedication](../../LICENSES/CC0-1.0.txt).
