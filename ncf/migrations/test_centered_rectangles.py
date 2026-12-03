import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


MIGRATION = Path(__file__).with_name("2026-12-03T1430Z-centered-rectangles.py")
BOXED = Path(__file__).with_name("2026-12-03-boxed-geometry.py")


class CenteredRectangleMigration(unittest.TestCase):
    def run_migration(self, *args):
        return subprocess.run([sys.executable, MIGRATION, *args], capture_output=True, text=True)

    def test_two_steps_preserve_mask_operand_and_foreign_source(self):
        source = b'''<scene xmlns:h="urn:host"><group>
  <mask type="geometry"><shape><rect x='-2' width='8' height='4'/></shape></mask>
  <shape><boolean type="union"><shape><rect y="3" width="6" height="2">
    <animate attributeName="y"><key time="1/4s" value="4"/></animate>
  </rect></shape></boolean></shape>
  <h:data><shape><rect x="host" width="host" height="host">
    <animate attributeName="x"/>
  </rect></shape></h:data>
</group></scene>'''
        corner = b'<rect anchor-u="0" anchor-v="0"'
        expected = source.replace(b"<rect x='-2'", corner + b" offset-x='-2'")
        expected = expected.replace(b'<rect y="3"', corner + b' offset-y="3"')
        expected = expected.replace(b'attributeName="y"', b'attributeName="offset-y"')
        with tempfile.TemporaryDirectory() as directory:
            scene = Path(directory) / "scene.nothing"
            scene.write_bytes(source)
            for migration in (BOXED, MIGRATION):
                subprocess.run(
                    [sys.executable, migration, "--write", scene], check=True, capture_output=True
                )
            self.assertEqual(scene.read_bytes(), expected)

    def test_each_axis_keeps_its_base_and_tracks(self):
        old = '''<?xml version="1.0" encoding="UTF-8"?>
<scene xmlns:h="urn:host">
  <!-- élève <rect width="17"/> -->
  <shape><rect h:anchor-u="keep" width='40' h:label='&amp; >' height='10'>
    <animate attributeName="anchor-u"><key time="1/4s" value=".25"/></animate>
  </rect></shape>
  <shape><rect anchor-v="-.2" width="2" height="4"/></shape>
  <shape><rect anchor-u="1" width="2" height="4"/></shape>
  <shape><rect anchor-u="1" anchor-v=".5" width="2" height="4"/></shape>
  <shape><circle r="12"/></shape>
  <h:rect/><h:data><shape><rect/></shape></h:data>
</scene>'''.replace("\n", "\r\n").encode()
        expected = old.replace(b"<rect h:", b'<rect anchor-u="0" anchor-v="0" h:')
        expected = expected.replace(b'<rect anchor-v="-.2"', b'<rect anchor-u="0" anchor-v="-.2"')
        expected = expected.replace(b'<rect anchor-u="1" width', b'<rect anchor-v="0" anchor-u="1" width')
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp) / "scene.nothing"
            file.write_bytes(old)
            check = self.run_migration(file)
            self.assertEqual((check.returncode, check.stdout), (0, f"{file}\n"), check.stderr)
            self.assertEqual(file.read_bytes(), old)
            result = self.run_migration("--write", file)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(file.read_bytes(), expected)
            again = self.run_migration("--write", file)
            self.assertEqual((again.returncode, again.stdout), (0, ""), again.stderr)
            self.assertEqual(file.read_bytes(), expected)

    def test_invalid_input_leaves_batch_untouched(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = Path(tmp) / "first.nothing"
            bad = Path(tmp) / "bad.nothing"
            source = b"<scene><shape><rect width='2' height='4'/></shape></scene>"
            first.write_bytes(source)
            invalid = (
                b"<svg/>",
                b"<scene xmlns='urn:other'/>",
                b"<!DOCTYPE scene><scene/>",
                b"<scene>",
                source.decode().encode("utf-16-le"),
            )
            for value in invalid:
                with self.subTest(value=value):
                    bad.write_bytes(value)
                    result = self.run_migration("--write", first, bad)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertEqual(first.read_bytes(), source)
                    self.assertEqual(bad.read_bytes(), value)
