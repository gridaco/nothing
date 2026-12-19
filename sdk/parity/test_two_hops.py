"""Protect the first take and the second play's independently checked schedule."""

from contextlib import chdir
import json
from pathlib import Path
from runpy import run_path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from xml.etree import ElementTree as ET

from verify_example import verify


EXAMPLE = Path(__file__).resolve().parents[1] / "docs/examples/two-hops"
EXPECTED = EXAMPLE / "expected.json"


class TwoHops(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict("os.environ", NOTHING_BIN="", N4_BIN="", SDK_PICTURES="0"))
        self.folder = Path(self.enterContext(TemporaryDirectory()))
        with chdir(self.folder):
            run_path(str(EXAMPLE / "main.py"), run_name="__main__")
        verify("two_hops", EXPECTED, self.folder, self.folder)

    def test_timing(self):
        rows = json.loads(EXPECTED.read_text(encoding="utf-8"))
        next(row for row in rows if row["Frame"] == 14)["Revised y"] = 52
        wrong = self.folder / "expected.json"
        wrong.write_text(json.dumps(rows), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "frame 14: expected y = 52, got 68"):
            verify("two_hops", wrong, self.folder, self.folder)
        path = self.folder / "revised.nothing"
        scene = ET.parse(path)
        scene.findall("action/play")[1].set("rate", "1")
        scene.write(path)
        with self.assertRaisesRegex(ValueError, "second play"):
            verify("two_hops", EXPECTED, self.folder, self.folder)

    def test_protected_take(self):
        (self.folder / "first.nothing").write_bytes((self.folder / "revised.nothing").read_bytes())
        with self.assertRaisesRegex(ValueError, "first.nothing: second play"):
            verify("two_hops", EXPECTED, self.folder, self.folder)
