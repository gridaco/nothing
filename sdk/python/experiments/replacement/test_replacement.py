"""Negative controls. No native process or encoder needed."""

import unittest
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

from producer import paint, texture
from project import create_film, shot
from replay import ObsoleteRequest, approve, required, reserve, validate


class Replacement(unittest.TestCase):
    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.work = Path(temporary.name)
        self.film = self.work / "film"
        create_film(self.film)

    def snapshot(self):
        return {path.name: path.read_bytes() for path in self.film.iterdir()}

    def ready(self, name):
        """Stand in only for a validated movie at the operator boundary."""
        folder = reserve(self.work, self.film, name)
        (folder / "stage").mkdir()
        payload = f"movie {name}".encode()
        (folder / "stage" / f"{name}.mp4").write_bytes(payload)
        (folder / "ready.sha256").write_text(sha256(payload).hexdigest())
        return folder

    def test_changing_the_slot_outside_the_operator_refuses_replacement(self):
        candidate = self.ready("B")
        with (self.film / "shot.nothing").open("ab") as source:
            source.write(b"<!-- artist's note -->")
        before = self.snapshot()
        with self.assertRaisesRegex(ObsoleteRequest, "shot.nothing"):
            approve(self.film, candidate)
        self.assertEqual(self.snapshot(), before)

    def test_a_slip_on_the_second_cut_invalidates_the_review(self):
        candidate = self.ready("B")
        cut = self.film / "composition.timeline"
        cut.write_bytes(cut.read_bytes().replace(b"in 2", b"in 1"))
        before = self.snapshot()
        with self.assertRaisesRegex(ObsoleteRequest, "composition.timeline"):
            approve(self.film, candidate)
        self.assertEqual(self.snapshot(), before)

    def test_newer_request_blocks_B_even_while_the_slot_matches(self):
        b = self.ready("B")
        c = self.ready("C")
        before = self.snapshot()
        with self.assertRaisesRegex(ObsoleteRequest, "Late B"):
            approve(self.film, b)
        self.assertEqual(self.snapshot(), before)
        approve(self.film, c)
        self.assertEqual((self.film / "shot.nothing").read_text(), shot("C.mp4"))

    def test_a_changed_movie_or_missing_approval_record_never_falls_back(self):
        approve(self.film, self.ready("C"))
        before = self.snapshot()
        changed = self.ready("X")
        (changed / "stage" / "X.mp4").write_bytes(b"other")
        with self.assertRaisesRegex(ValueError, "Changed delivery X"):
            approve(self.film, changed)
        cancelled = reserve(self.work, self.film, "D")
        with self.assertRaisesRegex(FileNotFoundError, "Unavailable delivery D"):
            required(cancelled)
        self.assertEqual(self.snapshot(), before)

    def test_require_all_ten_inputs_even_when_a_cut_omits_the_last(self):
        wall = texture("checks")
        for i in range(1001, 1010):
            paint(wall, i).save(self.work / f"{i}.png")
        with self.assertRaisesRegex(FileNotFoundError, "1010"):
            validate(self.work, "checks")
        paint(wall, 1010).save(self.work / "1010.png")
        validate(self.work, "checks")
        paint(wall, 1005).save(self.work / "1006.png")
        with self.assertRaisesRegex(ValueError, "1006"):
            validate(self.work, "checks")
        paint(texture("dots"), 1006).save(self.work / "1006.png")
        with self.assertRaisesRegex(ValueError, "1006"):
            validate(self.work, "checks")


if __name__ == "__main__":
    unittest.main()
