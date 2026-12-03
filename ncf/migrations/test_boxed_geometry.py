import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


MIGRATION = Path(__file__).with_name("2026-12-03-boxed-geometry.py")


class BoxedGeometryMigration(unittest.TestCase):
    def run_migration(self, *args):
        return subprocess.run(
            [sys.executable, MIGRATION, *args], capture_output=True, text=True
        )

    def test_dry_run_and_byte_preservation(self):
        source = b'''<?xml version="1.0"?>
<scene xmlns:host="urn:fixture">
  <!-- <circle cx='9' /> -->
  <shape translate-x='8'>
    <rect x = '3.00' y="4" host:x="5" width="10" height="8">
      <animate attributeName = "x"><key time='1/2s' value='3.00'/></animate>
    </rect>
  </shape>
  <shape><circle cx="6" cy='7' r="3"/></shape>
</scene>
'''
        expected = source.replace(b" x =", b" offset-x =").replace(b" y=", b" offset-y=")
        expected = expected.replace(b'attributeName = "x"', b'attributeName = "offset-x"')
        expected = expected.replace(b' cx="6" cy=', b' offset-x="6" offset-y=')
        with tempfile.TemporaryDirectory() as directory:
            scene = Path(directory) / "art.nothing"
            scene.write_bytes(source)
            dry_run = self.run_migration(scene)
            self.assertEqual(dry_run.returncode, 0, dry_run.stderr)
            self.assertEqual(dry_run.stdout, f"{scene}\n")
            self.assertEqual(scene.read_bytes(), source)
            write = self.run_migration("--write", scene)
            self.assertEqual(write.returncode, 0, write.stderr)
            self.assertEqual(scene.read_bytes(), expected)

    def test_rejection_leaves_the_entire_batch_untouched(self):
        source = b"<scene><shape><rect x='1' width='2' height='3'/></shape></scene>"
        rejected = [
            (b"<svg><rect x='1' width='2' height='3'/></svg>", "NCF <scene> root"),
            (b"<scene xmlns='urn:foreign'/>", "NCF <scene> root"),
            (b"<scene><rect x='1' anchor-u='0.5'/></scene>", "already uses anchor-u"),
        ]
        with tempfile.TemporaryDirectory() as directory:
            scene = Path(directory) / "art.nothing"
            scene.write_bytes(source)
            invalid = Path(directory) / "other.nothing"
            for content, diagnostic in rejected:
                with self.subTest(content=content):
                    invalid.write_bytes(content)
                    result = self.run_migration("--write", scene, invalid)
                    self.assertEqual(result.returncode, 1, result.stderr)
                    self.assertIn(diagnostic, result.stderr)
                    self.assertEqual(scene.read_bytes(), source)
                    self.assertEqual(invalid.read_bytes(), content)
