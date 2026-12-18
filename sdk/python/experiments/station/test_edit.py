"""Check Station's V1 cut recipe using only the installed SDK and standard library."""

import unittest
from fractions import Fraction

import edit
import nothing as n


def card(color="white", *, fps=24, size=(1280, 720)):
    scene = n.Scene(*size, fps=fps)
    scene.circle(at=(10, 10), r=5, fill=color)
    return scene.freeze()


class StationEdits(unittest.TestCase):
    def test_cut_owns_duration_and_hands_off_both_drawings_unchanged(self):
        a, b = card(), card("red")
        cut = edit.sequence(fps=24)
        cut.append(a, frames=144)
        first = cut.files({a: "base/station.nothing"})
        cut.append(b, frames=144)
        files = cut.files({a: "base/station.nothing", b: "revised/station.nothing"})
        self.assertEqual(
            files,
            {
                "base/station.nothing": a.ncf(),
                "revised/station.nothing": b.ncf(),
                "composition.timeline": (
                    b"#timeline 0.9\ncomposition fps 24/1 size 1280x720\n"
                    b"[0,144) V1 base/station.nothing\n"
                    b"[144,288) V1 revised/station.nothing\n"
                ),
            },
        )
        self.assertEqual(len(first), 2)
        self.assertNotIn(b"revised", first["composition.timeline"])

    def test_recut_reuses_one_file_with_two_different_source_windows(self):
        cut = edit.sequence(fps=24)
        cut.append(card(), frames=72)
        cut.append(card(), start=64, frames=48)
        files = cut.files({card(): "station.nothing"})
        self.assertEqual(len(files), 2)
        self.assertEqual(
            files["composition.timeline"].splitlines()[2:],
            [b"[0,72) V1 station.nothing", b"[72,120) V1 station.nothing in 64"],
        )

    def test_fractional_clock_and_quoted_targets_survive_an_unclocked_still(self):
        rate = Fraction(24000, 1001)
        a, b = card(fps=rate), card(fps=None)
        cut = edit.sequence(fps=rate)
        cut.append(a, frames=1)
        cut.append(b, frames=1)
        files = cut.files({a: "title #1.nothing", b: "card.nothing"})
        self.assertIn(
            b'composition fps 24000/1001 size 1280x720\n[0,1) V1 "title #1.nothing"\n',
            files["composition.timeline"],
        )
        self.assertEqual(files["title #1.nothing"], a.ncf())

    def test_rejected_placement_leaves_the_cut_unchanged(self):
        for rate in (0, -1, False, 24.0, 241, Fraction(1, 2**32)):
            with self.subTest(rate=rate), self.assertRaises((TypeError, ValueError)):
                edit.sequence(fps=rate)
        a = card()
        cut = edit.sequence(fps=24)
        with self.assertRaises(ValueError):
            cut.files({})
        cut.append(a, frames=12)
        before = cut.files({a: "station.nothing"})
        for drawing in (n.Scene(1, 1), card(fps=30), card(size=(640, 360))):
            with self.assertRaises((TypeError, ValueError)):
                cut.append(drawing, frames=12)
        for start, frames in (
            (0, 0),
            (-1, 1),
            (True, 1),
            (0, 1.0),
            (0, 2**32 - 12),
            (2**32 - 1, 2),
        ):
            with (
                self.subTest(start=start, frames=frames),
                self.assertRaises((TypeError, ValueError)),
            ):
                cut.append(a, start=start, frames=frames)
        self.assertEqual(cut.files({a: "station.nothing"}), before)
        with self.assertRaises(ValueError):
            edit.sequence(fps=24).append(card(size=(8193, 1)), frames=1)

    def test_paths_cannot_escape_inject_a_row_or_overwrite_another_drawing(self):
        a, b = card(), card("red")
        cut = edit.sequence(fps=24)
        cut.append(a, frames=1)
        cut.append(b, frames=1)
        with self.assertRaises(TypeError):
            cut.files([a, b])
        with self.assertRaises(ValueError):
            cut.files({a: "a.nothing"})
        for path in (
            "/b.nothing",
            "../b.nothing",
            "x/../b.nothing",
            "x\\b.nothing",
            "a.nothing",
            "A.nothing",
            "b.nothing\n[2,3) V1 c.nothing",
            "composition.timeline",
            'bad".nothing',
        ):
            with self.subTest(path=path), self.assertRaises(ValueError):
                cut.files({a: "a.nothing", b: path})
