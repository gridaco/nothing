"""Negative controls for the two independent writer checks in the moving-light guide."""

from contextlib import chdir
import json
from pathlib import Path
from runpy import run_path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from xml.etree import ElementTree as ET

from verify_example import verify


EXAMPLE = Path(__file__).resolve().parents[1] / "docs/examples/first-cut"
EXPECTED = EXAMPLE / "expected.json"


class FirstCut(unittest.TestCase):
    def setUp(self) -> None:
        self.enterContext(patch.dict("os.environ", NOTHING_BIN="", N4_BIN="", SDK_PICTURES="0"))
        self.folder = Path(self.enterContext(TemporaryDirectory()))
        with chdir(self.folder):
            run_path(str(EXAMPLE / "main.py"), run_name="__main__")
        # Reuse one set of bytes for both roles. Agreement must never be sufficient.
        verify("first_cut", EXPECTED, self.folder, self.folder)

    def test_another_revision(self) -> None:
        # The same checks apply to a new destination and its own reviewed table.
        path = self.folder / "revised.nothing"
        scene = ET.parse(path)
        scene.find("./group/animate/key[@frame='12']").set("value", "112")
        scene.write(path)
        rows = json.loads(EXPECTED.read_text(encoding="utf-8"))
        rows[1]["Revised take · x"] = 68
        rows[2]["Revised take · x"] = 112
        alternate = self.folder / "expected.json"
        alternate.write_text(json.dumps(rows), encoding="utf-8")
        verify("first_cut", alternate, self.folder, self.folder)
        with self.assertRaisesRegex(ValueError, "frame 12: expected x = 96, got 112"):
            verify("first_cut", EXPECTED, self.folder, self.folder)

    def test_incomplete_evidence(self) -> None:
        with self.assertRaisesRegex(ValueError, "Python, TypeScript"):
            verify("first_cut", EXPECTED, self.folder)
        with patch.dict("os.environ", SDK_PICTURES="1"), self.assertRaisesRegex(ValueError, "requires NOTHING_BIN"):
            verify("first_cut", EXPECTED, self.folder, self.folder)
        rows = json.loads(EXPECTED.read_text(encoding="utf-8"))
        rows[1]["Frame"] = 0
        wrong = self.folder / "expected.json"
        wrong.write_text(json.dumps(rows), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "expected frame 6"):
            verify("first_cut", wrong, self.folder, self.folder)

    def test_midpoint(self) -> None:
        rows = json.loads(EXPECTED.read_text(encoding="utf-8"))
        rows[1]["Revised take · x"] = 61
        wrong = self.folder / "expected.json"
        wrong.write_text(json.dumps(rows), encoding="utf-8")
        with self.assertRaises(ValueError) as failure:
            verify("first_cut", wrong, self.folder, self.folder)
        for language in ("Python", "TypeScript"):
            self.assertIn(f"{language}: revised.nothing frame 6: expected x = 61, got 60", str(failure.exception))

    def test_protected_capture(self) -> None:
        first = self.folder / "first.nothing"
        original = first.read_bytes()
        for name, value, reason in (("translate-x", "15", "group origin"), ("opacity", "0", "opaque")):
            with self.subTest(name=name):
                scene = ET.fromstring(original)
                shape, = scene.findall("group/shape")
                shape.set(name, value)
                first.write_bytes(ET.tostring(scene))
                with self.assertRaisesRegex(ValueError, reason):
                    verify("first_cut", EXPECTED, self.folder, self.folder)
        first.write_bytes((self.folder / "revised.nothing").read_bytes())
        with self.assertRaisesRegex(ValueError, "first.nothing frame 12: expected x = 136, got 96"):
            verify("first_cut", EXPECTED, self.folder, self.folder)
