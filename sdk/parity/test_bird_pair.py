"""Direct only the right link and preserve the received artwork."""

from contextlib import chdir
from pathlib import Path
from runpy import run_path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from xml.etree import ElementTree as ET

from bird_pair import ART
from verify_example import verify


EXAMPLE = Path(__file__).resolve().parents[1] / "docs/examples/bird-pair"
EXPECTED = EXAMPLE / "expected.json"


class BirdPair(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict("os.environ", NOTHING_BIN="", N4_BIN="", SDK_PICTURES="0"))
        self.folder = Path(self.enterContext(TemporaryDirectory()))
        (self.folder / ART.name).write_bytes(ART.read_bytes())
        with chdir(self.folder):
            run_path(str(EXAMPLE / "main.py"), run_name="__main__")
        verify("bird_pair", EXPECTED, self.folder, self.folder)

    def test_independent_uses(self):
        path = self.folder / "revised.nothing"
        scene = ET.parse(path)
        left, right = scene.getroot()
        cue = right.find("performance")
        left.append(cue)
        scene.write(path)
        with self.assertRaisesRegex(ValueError, "leave the left bird untouched"):
            verify("bird_pair", EXPECTED, self.folder, self.folder)
        left.remove(cue)
        cue.set("inputs", "blink=0@10f,1@8f,0@18f hop.delay=6f")
        scene.write(path)
        with self.assertRaisesRegex(ValueError, "blink at frame 14"):
            verify("bird_pair", EXPECTED, self.folder, self.folder)

    def test_source_preserved(self):
        (self.folder / ART.name).write_bytes(ART.read_bytes().replace(b'begin="0f"', b'begin="6f"'))
        with self.assertRaisesRegex(ValueError, "preserve the received"):
            verify("bird_pair", EXPECTED, self.folder, self.folder)
