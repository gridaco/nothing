"""Protect the Station return and the exact boundary between cuts."""

from contextlib import chdir
import json
from pathlib import Path
from runpy import run_path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from xml.etree import ElementTree as ET

from verify_example import verify


EXAMPLE = Path(__file__).resolve().parents[1] / "docs/examples/station"
EXPECTED = EXAMPLE / "expected.json"


class Station(unittest.TestCase):
    def setUp(self) -> None:
        self.enterContext(patch.dict("os.environ", NOTHING_BIN="", N4_BIN="", SDK_PICTURES="0"))
        self.folder = Path(self.enterContext(TemporaryDirectory()))
        with chdir(self.folder):
            run_path(str(EXAMPLE / "main.py"), run_name="__main__")
        verify("station", EXPECTED, self.folder, self.folder)

    def test_return_trip(self) -> None:
        path = self.folder / "main.nothing"
        scene = ET.parse(path)
        scene.getroot()[1].set("source-start", "1/24s")
        scene.write(path)
        with self.assertRaisesRegex(ValueError, "the return"):
            verify("station", EXPECTED, self.folder, self.folder)

    def test_cut_points(self) -> None:
        rows = json.loads(EXPECTED.read_text(encoding="utf-8"))
        next(row for row in rows if row["Film frame"] == 27)["Short cut"] = 42
        wrong = self.folder / "expected.json"
        wrong.write_text(json.dumps(rows), encoding="utf-8")
        with self.assertRaises(ValueError) as failure:
            verify("station", wrong, self.folder, self.folder)
        for writer in ("Python", "TypeScript"):
            self.assertIn(f"{writer}: first.nothing frame 27: expected source 42, got —", str(failure.exception))

        path = self.folder / "main.nothing"
        scene = ET.parse(path)
        scene.getroot()[0].set("source-start", "0.25000000000000000001s")
        scene.write(path)
        with self.assertRaisesRegex(ValueError, "whole source frames"):
            verify("station", EXPECTED, self.folder, self.folder)
