"""Damage an edit after running each Python download, then check the saved result."""

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from xml.etree import ElementTree as ET

from verify_example import verify


SDK = Path(__file__).resolve().parents[1]


class Retakes(unittest.TestCase):
    def run_guide(self, name):
        self.enterContext(patch.dict("os.environ", NOTHING_BIN="", N4_BIN="", SDK_PICTURES="0"))
        self.folder = Path(self.enterContext(TemporaryDirectory()))
        example = SDK / "docs/examples" / name
        self.expected = example / "expected.json"
        program = json.loads((example / "example.json").read_bytes())
        source = SDK / program["source"] if "source" in program else example / "main.py"
        for args in program.get("runs", [[]]):
            subprocess.run([sys.executable, "-EBs", source, *args], cwd=self.folder,
                           stdout=subprocess.PIPE, check=True)
        verify(name, self.expected, self.folder)

    def test_brush_spacing(self):
        self.run_guide("lullaby")
        path = self.folder / "dense/main.nothing"
        scene = ET.parse(path)
        scene.find(".//brush").set("spacing", "59")
        scene.write(path)
        with self.assertRaisesRegex(ValueError, "Dense frame"):
            verify("lullaby", self.expected, self.folder)

    def test_gentle_target(self):
        self.run_guide("visit")
        # Even two identical rigs can be aiming at the wrong group.
        for take in ("first", "gentle"):
            path = self.folder / take / "flower.nothing"
            scene = ET.parse(path)
            scene.find(".//ik").set("target", "bee")
            scene.write(path)
        with self.assertRaisesRegex(ValueError, "flower rig"):
            verify("visit", self.expected, self.folder)

    def test_sent_edges(self):
        self.run_guide("sent")
        path = self.folder / "late/main.nothing"
        scene = ET.parse(path)
        scene.find("shape/group").set("translate-x", "-58")
        scene.write(path)
        with self.assertRaisesRegex(ValueError, "opposite edges"):
            verify("sent", self.expected, self.folder)

    def test_handoff_source_windows(self):
        self.run_guide("handoff")
        path = self.folder / "sunset/review/ending/composition.timeline"
        path.write_bytes(path.read_bytes().replace(b"in 24", b"in 23"))
        with self.assertRaisesRegex(ValueError, "ending: check both windows"):
            verify("handoff", self.expected, self.folder)
