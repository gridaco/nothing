"""A retake must preserve the first blink, the smile and the return to rest."""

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
EXPECTED = SDK / "docs/examples/peach/expected.json"


class Peach(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict("os.environ", NOTHING_BIN="", N4_BIN="", SDK_PICTURES="0"))
        self.folder = Path(self.enterContext(TemporaryDirectory()))
        for args in (["first"], ["revised", "--wink"]):
            subprocess.run([sys.executable, "-EBs", SDK / "python/examples/peach.py", *args],
                           cwd=self.folder, check=True)
        verify("peach", EXPECTED, self.folder)

    def test_each_eye_pose_matters(self):
        for frame, take, wrong in ((14, "First", "Both open"), (55, "Revised", "Both squeeze shut"),
                                   (66, "Revised", "Right eye winks")):
            with self.subTest(frame=frame):
                rows = json.loads(EXPECTED.read_text(encoding="utf-8"))
                next(row for row in rows if row["Frame"] == frame)[take] = wrong
                path = self.folder / "expected.json"
                path.write_text(json.dumps(rows), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, f"{take} frame {frame}"):
                    verify("peach", path, self.folder)

    def test_same_mistimed_blink_in_both_projects(self):
        for take in ("first", "revised"):
            path = self.folder / take / "main.nothing"
            doc = ET.parse(path)
            doc.find(".//morph[@id='blink']/animate/key[@frame='14']").set("frame", "15")
            doc.write(path)
        with self.assertRaisesRegex(ValueError, "blink timing"):
            verify("peach", EXPECTED, self.folder)

    def test_eyes_match_but_smile_lost_its_target(self):
        path = self.folder / "revised/main.nothing"
        doc = ET.parse(path)
        smile = doc.find(".//path[morph-target]")
        smile.remove(smile.find("morph-target"))
        doc.write(path)
        with self.assertRaisesRegex(ValueError, "only the left eye"):
            verify("peach", EXPECTED, self.folder)
