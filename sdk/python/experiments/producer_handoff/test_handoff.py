"""Run with the installed wheel. No Blender, media, Pillow or GPU needed."""

from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from nothing import Source

from edit import check_windows, movie_shot, numbered_shot, requests, two_cuts
from shoot import NUMBERS, ordered, validate


class Handoff(unittest.TestCase):
    def test_inventory_order(self):
        names = [f"{n}.png" for n in NUMBERS]
        self.assertEqual(ordered(reversed(list(zip(NUMBERS, names)))), names)
        with self.assertRaises(TypeError):
            ordered([(1001.0, "a.png")])

    def test_a_duplicate_can_hide_the_omitted_last_picture(self):
        rows = [(n, f"first/{n}.png") for n in range(1001, 1010)]
        rows.append((1009, "other/1009.png"))
        self.assertEqual(len(rows), 10)
        for extra in ([], [(1011, "extra.png")]):
            with self.assertRaises(ValueError) as caught:
                ordered(rows + extra)
            for detail in ("missing [1010]", "first/1009.png", "other/1009.png"):
                self.assertIn(detail, str(caught.exception))
            if extra:
                self.assertIn("unexpected [1011]", str(caught.exception))

    def test_wrong_manifest_before_opening_media(self):
        with TemporaryDirectory() as root:
            folder = Path(root)
            (folder / "manifest.json").write_text('{"request":"old","fps":30}')
            with self.assertRaisesRegex(ValueError, "wrong request"):
                validate(folder, "current")

    def test_source_time_and_displayed_picture_are_different_queries(self):
        film, _ = two_cuts()
        # 1003 begins at 2/30 s, between film ticks. Two samples nevertheless use it.
        uses = [
            (f, use.source_time(f).value)
            for use in film.placements
            for f in range(use.start, use.end)
        ]
        self.assertEqual([f for f, t in uses if t == Fraction(2, 30)], [])
        self.assertEqual([f for f, t in uses if Fraction(2, 30) <= t < Fraction(3, 30)], [2, 6])
        self.assertEqual(
            requests(film, [11, 2, 6, 0, 5, 9, 2]), [1009, 1003, 1003, 1001, 1007, 1007, 1003]
        )

    def test_callback_calls_have_identity(self):
        calls = []

        def numbered_call(t):
            calls.append(t)
            return len(calls)

        source = Source(duration=Fraction(1, 3), fps=30, sample=numbered_call)
        self.assertEqual(source.request(frames=[2, 2, 5, 2]), (1, 2, 3, 4))
        with self.assertRaises(ValueError):
            source.request(frames=[0, 1, 10])
        self.assertEqual(len(calls), 4)

    def test_two_different_handoffs_leave_the_edit_intact(self):
        film, later = two_cuts()
        before = film.index()
        for drawing in (numbered_shot(), movie_shot()):
            files = film.files(drawings={"shot.nothing": drawing})
            self.assertEqual(files["composition.timeline"], before)
        self.assertNotEqual(film.replace_source("shot.nothing", "take.mp4").index(), before)
        self.assertEqual(film.index(), before)
        check_windows(film)
        later.slip(source_start=3)
        with self.assertRaisesRegex(ValueError, "first uncovered film frame 11"):
            check_windows(film)
        later.slip(source_start=1)
        check_windows(film)
        later.move(start=9)
        self.assertEqual(requests(film, range(9, 15)), [1002, 1003, 1004, 1006, 1007, 1008])
