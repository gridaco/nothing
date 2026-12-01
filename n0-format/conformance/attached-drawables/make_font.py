"""Rebuild the arithmetic test face with fontTools. Tests use the committed font."""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def main():
    font = FontBuilder(1000, isTTF=True)
    font.setupGlyphOrder([".notdef", "space", "box"])
    font.setupCharacterMap({ord(" "): "space", **{n: "box" for n in range(33, 127)}})
    box = TTGlyphPen(None)
    box.moveTo((0, -50))
    for point in [(0, 600), (600, 600), (600, -50)]:
        box.lineTo(point)
    box.closePath()
    empty = TTGlyphPen(None).glyph()
    font.setupGlyf({".notdef": empty, "space": empty, "box": box.glyph()})
    font.setupHorizontalMetrics({name: (600, 0) for name in font.font.getGlyphOrder()})
    font.setupHorizontalHeader(ascent=800, descent=-200)
    # Deliberately different from hhea and the ink. A generic face.ascender()
    # may consult USE_TYPO_METRICS instead of selecting the required table.
    font.setupOS2(version=4, fsSelection=0xC0, sTypoAscender=680, sTypoDescender=-320,
                  usWinAscent=1040, usWinDescent=360)
    font.setupNameTable({"familyName": "NCF Arithmetic", "styleName": "Regular"})
    font.setupPost()
    font.font.recalcTimestamp = False
    font.font["head"].created = font.font["head"].modified = 3700000000
    font.save(Path(__file__).with_name("arithmetic.ttf"))


if __name__ == "__main__":
    main()
