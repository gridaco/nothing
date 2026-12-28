"""Keep an editable retail label and detect stale word placements after a face change."""

import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from nothing import Scene
from nothing.typography import measure

from playback import native_cli, sample


FONTS = Path(__file__).resolve().parents[3] / "runtime/fixtures" / "fonts"
STYLE = dict(font="Pip Sans", weight=900)
BASE = "Double Cherry"


class RetailLabel(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        self.entry = root / "label.nothing"
        self.entry.write_bytes(Scene(384, 96, fps=24).freeze().ncf())
        self.face = root / "face"
        binding = [dict(family=STYLE["font"], weight=900, path=self.face.name)]
        (root / "ncf-fonts.json").write_text(json.dumps(binding), encoding="utf-8")

    def line(self, copy, size=42):
        return measure(copy, **STYLE, size=size, entry=self.entry, executable=native_cli())

    def picture(self, drawing, frames=(0,)):
        self.entry.write_bytes(drawing.ncf())
        return sample(self.entry, frames)

    def test_fit_both_copies_then_revise_only_the_last_hold(self):
        with self.assertRaisesRegex(RuntimeError, "ncf-fonts.json"):
            self.line(BASE)
        self.face.write_bytes((FONTS / "Aileron-Black.otf").read_bytes())
        self.assertAlmostEqual(self.line(BASE).advance, 301.938, places=3)
        self.assertLessEqual(self.line(BASE, 41).advance, 296)
        self.assertGreater(self.line(BASE + "!", 40).advance, 296)
        for copy in (BASE, BASE + "!", "Cherry"):
            self.assertLessEqual(self.line(copy, 39).advance, 296)

        def label(copy):
            page = Scene(384, 96, fps=24)
            text = page.text(copy, **STYLE, size=39, at=(192, 60), anchor="middle", fill="white")
            return page, text

        page, text = label(BASE)
        track = text.value.hold([(0, BASE), (6, BASE + "!")], fill="freeze")
        first = page.freeze()
        track.set_key(frame=6, value="Cherry")
        (start,) = self.picture(label(BASE)[0].freeze())
        ends = set()
        for drawing, last in ((first, BASE + "!"), (page.freeze(), "Cherry")):
            (end,) = self.picture(label(last)[0].freeze())
            ends.add(end)
            self.assertTrue(self.picture(drawing, (6, 5, 0, 6)) == (end, start, start, end), last)
        self.assertEqual(len(ends | {start}), 3)

    def test_retry_outside_the_warp_and_switch_both_words_on_the_lift(self):
        self.face.write_bytes((FONTS / "Aileron-Black.otf").read_bytes())
        original, corrected = self.line(BASE, 39), self.line(BASE + "!", 39)
        place = dict(at=(192, 60), anchor="middle", fill="white", by="word")
        page = Scene(384, 96, fps=24)
        grid = page.warp(width=384, height=96, columns=1, rows=1).group()
        before = page.freeze()
        with self.assertRaisesRegex(ValueError, "warp"):
            original.draw(grid, **place)
        self.assertEqual(page.freeze(), before)

        # Punctuation moves the first word too. Reuse the lift on both layouts.
        for i, line in enumerate((original, corrected)):
            layer = page.group()
            _, word = line.draw(layer, **place)
            layer.opacity.hold([(0, 1 - i), (6, i)], fill="freeze")
            word.group.y.linear([(0, word.y), (6, word.y - 8), (12, word.y)], fill="freeze")

        def still(line, lift):
            card = Scene(384, 96, fps=24)
            _, word = line.draw(card, **place)
            word.group.transform(at=(word.x, word.y - lift))
            return self.picture(card.freeze())[0]

        start, peak, end = still(original, 0), still(corrected, 8), still(corrected, 0)
        self.assertEqual(len({start, peak, end}), 3)
        self.assertTrue(self.picture(page.freeze(), (6, 0, 12, 6)) == (peak, start, end, peak))

    def test_empty_point_list_places_a_word_at_the_origin(self):
        self.face.write_bytes((FONTS / "Aileron-Black.otf").read_bytes())
        word = self.line("Cherry", 39)
        page = Scene(384, 96, fps=24)
        label = page.group(at=(192, 60))
        empty = label.path("")
        before = page.freeze()
        with self.assertRaisesRegex(ValueError, "single contour"):
            word.follow(empty, fill="white", by="word")
        self.assertEqual(page.freeze(), before)
        word.follow(label.polyline([]), fill="white", by="word")

        card = Scene(384, 96, fps=24)
        word.draw(card, at=(192, 60), anchor="middle", fill="white", by="word")
        actual = self.picture(page.freeze())
        self.assertTrue(actual == self.picture(card.freeze()))
        self.assertFalse(actual == self.picture(before))

    def test_equal_advance_cannot_validate_old_pivots(self):
        def layout(line):
            page = Scene(296, 120, fps=24)
            words = line.draw(page, at=(148, 50), anchor="middle", fill="white", by="word")
            path = page.line((0, 104), (296, 104))
            riders = line.follow(path, fill="white", by="word")
            self.assertEqual([part.text for part in words], ["Fizz", "Pop"])
            return page.freeze(), [p.x for p in words], [p.along for p in riders]

        self.face.write_bytes((FONTS / "NothingGridSans.ttf").read_bytes())
        old, x, along = layout(self.line("Fizz Pop"))
        original = self.picture(old)
        # Now both queries read the very same saved label and manifest.
        retained = self.line("Fizz Pop")
        self.face.write_bytes((FONTS / "Aileron-Black.otf").read_bytes())
        fresh = self.line("Fizz Pop")
        self.assertAlmostEqual(fresh.advance, 170.772, places=3)
        self.assertAlmostEqual(fresh.advance, retained.advance, places=6)
        self.assertEqual(layout(retained), (old, x, along))
        new, revised_x, revised_along = layout(fresh)
        for values, expected in (
            (x, (105.202, 196.153)),
            (revised_x, (103.669, 192.751)),
            (along, (0.249385, 0.781972)),
            (revised_along, (0.240408, 0.762051)),
        ):
            for actual, pivot in zip(values, expected, strict=True):
                self.assertAlmostEqual(actual, pivot, delta=0.000001)
        # The old file also resolves the new face. Isolate stale positions by
        # comparing the two layouts with exactly the same final binding.
        stale = self.picture(old)
        self.assertFalse(stale == original)
        self.assertFalse(stale == self.picture(new))
