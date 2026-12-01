"""Text measurers for the layout study.

`Mono` is arithmetic, so a case's expected numbers can be derived by hand and
matched by any other implementation. `Faces` measures real fonts for pictures.
Relational expectations (b.left == a.right + 24) must hold under both.
"""

from __future__ import annotations

import os
from typing import Dict, Tuple

HERE = os.path.dirname(os.path.abspath(__file__))


class Mono:
    """Every character advances 0.6 em. Ascent 0.8 em, descent 0.2 em."""

    name = "mono"

    def advance(self, text: str, font) -> float:
        return 0.6 * font.size * len(text)

    def ascent(self, font) -> float:
        return 0.8 * font.size

    def descent(self, font) -> float:
        return 0.2 * font.size


def default_bindings() -> Dict[Tuple[str, int], str]:
    """PT Serif from the repository's shared font corpus, the family the N0A preview binds by default."""
    root = os.environ.get("N0A_FONTS") or os.path.normpath(
        os.path.join(HERE, "../../../../fixtures/fonts/PT_Serif"))
    return {
        ("PT Serif", 400): os.path.join(root, "PTSerif-Regular.ttf"),
        ("PT Serif", 700): os.path.join(root, "PTSerif-Bold.ttf"),
    }


class Faces:
    """Unshaped advances from a real face. Ascent and descent come from `hhea`."""

    name = "font"

    def __init__(self, bindings: Dict[Tuple[str, int], str] = None):
        self.bindings = bindings or default_bindings()
        self._metrics: Dict[str, Tuple[float, float]] = {}
        self._faces: Dict[Tuple[str, float], object] = {}

    def path(self, font) -> str:
        key = (font.family, font.weight)
        if key not in self.bindings:
            raise KeyError(f"no face bound for {font.family!r} at weight {font.weight}")
        return self.bindings[key]

    def face(self, font, scale: float = 1.0):
        from PIL import ImageFont
        key = (self.path(font), font.size * scale)
        if key not in self._faces:
            self._faces[key] = ImageFont.truetype(key[0], key[1])
        return self._faces[key]

    def _hhea(self, font) -> Tuple[float, float]:
        path = self.path(font)
        if path not in self._metrics:
            from fontTools.ttLib import TTFont
            face = TTFont(path, lazy=True)
            em = face["head"].unitsPerEm
            self._metrics[path] = (face["hhea"].ascent / em, -face["hhea"].descent / em)
        return self._metrics[path]

    def advance(self, text: str, font) -> float:
        # Measure at a large fixed size so hinting does not bend the advance.
        return self.face(font, 1000 / font.size).getlength(text) * font.size / 1000

    def ascent(self, font) -> float:
        return self._hhea(font)[0] * font.size

    def descent(self, font) -> float:
        return self._hhea(font)[1] * font.size
