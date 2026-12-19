"""Compare two read-only calculations on freshly reopened cuts."""

import os
from fractions import Fraction
from hashlib import file_digest
from pathlib import Path
from shutil import copytree, which
from tempfile import TemporaryDirectory
import unittest

from nothing.delivery import inspect
from nothing.timeline import Timeline

import lookup


RUNTIME = Path(__file__).resolve().parents[4] / "runtime"
CLI = (os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or which("nothing") or which("n4") or "nothing")


def inventory(root):
    files = {}
    for path in root.rglob("*"):
        if path.is_file():
            with path.open("rb") as stream:
                files[path.relative_to(root).as_posix()] = file_digest(stream, "sha256").digest()
    return files


class Lookup(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()

    def reopen(self, folder):
        supplied = inventory(folder)
        report = inspect(folder, executable=CLI)
        self.assertEqual(inventory(folder), supplied)
        return report

    def check_hits(self, report, definition, at, expected):
        for query in (lookup.enumerate_hits, lookup.find):
            with self.subTest(query=query.__name__, definition=definition, at=at):
                self.assertEqual(query(report, definition, at), expected)

    def test_mist_cuts_slip_and_missing_footage(self):
        original = copytree(RUNTIME / "examples/mist-cuts", self.root / "original")
        revised = copytree(original, self.root / "slipped")
        index = revised / "composition.timeline"
        row = "[144,204) V1 passage in 36"
        self.assertEqual(index.read_text().count(row), 1)
        index.write_text(index.read_text().replace(row, "[144,204) V1 passage in 24"))
        first = self.reopen(original)
        second = self.reopen(revised)
        drawing = "motion.nothing"
        at = Fraction(36, 24)
        through = (72, "V1:passage@60/V1:inserts@0/V1:motion.nothing@24")
        own = (126, "V1:passage@60/V1:motion.nothing@60")
        again = "V1:passage@144/V1:motion.nothing@60"
        direct = (234, "V1:motion.nothing@204")
        self.check_hits(first, drawing, at, (through, own, (186, again), direct))
        added = (144, "V1:passage@144/V1:inserts@0/V1:motion.nothing@24")
        slipped = (through, own, added, (198, again), direct)
        self.check_hits(second, drawing, at, slipped)
        self.check_hits(second, "assets/cue.wav", 0, ())
        # This standalone cover is supplied but has no definition in the main edit.
        self.assertTrue((revised / "thumbnail.nothing").is_file())

        (revised / "assets/mist.mp4").rename(self.root / "offline.mp4")
        with self.assertRaisesRegex(RuntimeError, r"mist\.mp4"):
            inspect(revised, executable=CLI)
        self.check_hits(second, drawing, at, slipped)
        for query in (lookup.find, lookup.enumerate_hits):
            with self.assertRaisesRegex(RuntimeError, "unavailable"):
                query(None, drawing, at)
            for unknown in ("missing.nothing", "thumbnail.nothing"):
                with self.assertRaisesRegex(KeyError, "unknown definition"):
                    query(second, unknown, at)
        self.check_hits(second, drawing, 999, ())

    def test_route_card_slip_ties_and_excluded_ends(self):
        project = copytree(RUNTIME / "examples/route-card", self.root / "route")
        route = "route.nothing"
        at = Fraction(11, 12)  # 22 film frames, 27.5 drawing frames.
        first = (30, "V2:route.nothing@8")
        again = "V2:route.nothing@52"
        self.check_hits(self.reopen(project), route, at, (first, (60, again)))
        index = project / "composition.timeline"
        # Rebuild the known example on the installed authoring API. Prove we
        # are directing exactly the original rows before slipping one of them.
        film = Timeline(800, 450, fps=24)
        film.marker("route-check", at=24, label="Check the first reveal")
        film.place("map.nothing", start=0, duration=96)
        film.place(route, track="V2", start=8, duration=36)
        later = film.place(route, track="V2", start=52, duration=40, source_start=14)
        self.assertEqual(film.index(), index.read_bytes())
        later.slip(source_start=0)
        index.write_bytes(film.index())
        self.check_hits(self.reopen(project), route, at, (first, (74, again)))

        film.place(route, track="V3", start=8, duration=36)
        index.write_bytes(film.index())
        tied = self.reopen(project)
        self.check_hits(tied, route, at, (first, (30, "V3:route.nothing@8"), (74, again)))
        self.check_hits(tied, route, Fraction(36, 24), ((88, again),))
        self.check_hits(tied, route, Fraction(1, 48), ())

    def test_fractional_film_clock_with_disabled_overlay(self):
        project = copytree(RUNTIME / "examples/route-card", self.root / "fractional")
        route = "route.nothing"
        film = Timeline(800, 450, fps=Fraction(24000, 1001))
        film.place(route, start=2, duration=2, source_start=1)
        film.place(route, track="V2", start=2, duration=2, source_start=1)
        film.track("V2", enabled=False)
        (project / "composition.timeline").write_bytes(film.index())
        snapshot = self.reopen(project)
        self.assertEqual(len(snapshot.uses(route)), 2)
        self.check_hits(snapshot, route, Fraction(1001, 12000), ((3, "V1:route.nothing@2"),))
        self.check_hits(snapshot, route, Fraction(2, 24), ())
        for bad in (-1, True, .125):
            with self.subTest(at=bad), self.assertRaises((TypeError, ValueError)):
                lookup.find(snapshot, route, bad)
