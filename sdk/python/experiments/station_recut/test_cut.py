"""Regression controls for the installed wheel. No files or renderer required."""

from fractions import Fraction
import unittest

from nothing import Scene
from nothing.animation import seconds
from nothing.edit import Composition, Shot
from nothing.timeline import Timeline

from cut import EARLY, ORIGINAL, assemble, chapters, hold, shorten


class Station(unittest.TestCase):
    def test_drop_six_frames_from_the_sky(self):
        sky = Scene(160, 90, fps=24)
        sky.circle(at=(80, 45), r=8, fill="white")
        shot = Shot("sky", sky.freeze(), frames=48)
        row = Timeline(160, 90, fps=24).place("sky.nothing", start=0, duration=24, source_start=12)
        scene = Scene(160, 90, fps=24)
        layer = scene.sequence("sky.nothing", start=0, duration=24, source_start=seconds(1, 2))
        copy = Composition(160, 90, fps=24).place(shot, start=0, duration=24, source_start=12)

        before = scene.freeze()
        with self.assertRaisesRegex(TypeError, "move"):
            layer.trim(start=6)
        self.assertEqual(scene.freeze(), before)
        layer.move(start=6)
        self.assertEqual(layer.source_time(6), seconds(12, 24))
        self.assertEqual(layer.source_time(29), seconds(35, 24))
        layer.move(start=0)

        for use in (row, layer, copy):
            use.crop(start=6)
            for frame in range(31):
                if 6 <= frame < 24:
                    self.assertEqual(use.source_time(frame), seconds(12 + frame, 24))
                else:
                    with self.assertRaises(ValueError):
                        use.source_time(frame)

    def test_edit_twice(self):
        # A further four-frame cut must use the current handles and current length.
        film, rows = assemble()
        shorten(rows, 48)
        self.assertEqual(film.index(), assemble(48)[0].index())
        shorten(rows, 44)
        self.assertEqual(chapters(film, rows).index(), chapters(*assemble(44)).index())
        self.assertEqual(rows["harbor"].end, 488)
        self.assertEqual(film.duration, 504)
        self.assertEqual(assemble(48, sound=False)[0].duration, 492)

    def test_revising_issued_chapters(self):
        film, rows = assemble()
        chapters(film, rows)
        shorten(rows, 48)
        self.assertEqual(rows["window"].start, 258)
        self.assertIn(b"marker window at 270f", film.index())
        before = film.index()
        with self.assertRaisesRegex(ValueError, "already belongs"):
            film.marker("window", at=258)
        self.assertEqual(film.index(), before)
        self.assertIn(b"marker window at 258f", chapters(*assemble(48)).index())

    def test_failed_last_move_leaves_the_approved_edit_alone(self):
        film, approved = assemble()
        film.place("crossing.nothing", track="V2", start=264, duration=18)
        original = chapters(film, approved).index()
        draft = film.excerpt(start=0, duration=film.duration)
        rows = {row.source.removesuffix(".nothing"): row for row in draft.placements
                if row.track == "V1" or row.source == "caption.nothing"}
        with self.assertRaisesRegex(ValueError, "V2.*overlaps"):
            shorten(rows, 48)
        self.assertEqual(rows["window"].start, 258)  # Earlier operations survived.
        self.assertEqual(rows["caption"].start, 282)
        self.assertEqual(approved["window"].start, 270)
        self.assertEqual(film.index(), original)

    def test_hold_and_next_edit(self):
        self.assertEqual(hold(ORIGINAL, old=60, new=48, tail=9), EARLY)
        self.assertEqual(hold(ORIGINAL, old=60, new=44, tail=9),
                         ((0, 460), (4, 516), (27, 932), (35, 966), (43, 966)))
        # Rounding the rounded copy again moves the 932 px key one frame late.
        self.assertEqual(hold(EARLY, old=48, new=44, tail=9)[2], (28, 932))
        tie = ((0, 0), (1, 1), (3, 2), (4, 3), (6, 3), (7, 3))
        self.assertEqual(hold(tie, old=8, new=10, tail=4),
                         ((0, 0), (2, 1), (4, 2), (6, 3), (8, 3), (9, 3)))

    def test_hold_refusals(self):
        with self.assertRaisesRegex(ValueError, "keys 0 and 6 both land on 0"):
            hold(ORIGINAL, old=60, new=10, tail=9)
        for bad in ((), ORIGINAL[1:], ORIGINAL[:-1], ORIGINAL[:3] + ORIGINAL[-1:],
                    ORIGINAL[::-1], (*ORIGINAL[:-1], (59, 950)),
                    (*ORIGINAL[:1], (Fraction(9, 2), 1), *ORIGINAL[1:])):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                hold(bad, old=60, new=48, tail=9)
        for tail in (-1, 0, True, 48):
            with self.assertRaises(ValueError):
                hold(ORIGINAL, old=60, new=48, tail=tail)
