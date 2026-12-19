import os
from pathlib import Path
import tempfile
import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import patch

from nothing.editor import ConcurrentEditError, NativeError, Project


ROOT = Path(__file__).resolve().parents[3]
BINARY = os.getenv("N4_BIN", str(ROOT / "n4/target/debug/n4"))
SCENE = (
    "<scene width='64' height='64' xmlns:host='urn:host'>\r\n"
    "  <!-- keep these bytes -->\r\n"
    "  <shape host:label='Box &amp; key'><rect width='16' height='24'/>\r\n"
    "    <fill><paint><solid color='#8FC2D6FF'/></paint></fill>\r\n"
    "  </shape>\r\n"
    "</scene>\r\n"
).encode()


@unittest.skipUnless(os.getenv("N4_BIN"), "set N4_BIN to check editing with the native CLI")
class AuthoringTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.file = self.root / "box.nothing"
        self.file.write_bytes(SCENE)
        self.index = self.root / "composition.timeline"
        self.index.write_text("composition fps 24/1 size 64x64\n"
                              "[0,12) V1 box.nothing\n[12,24) V1 box.nothing in 2\n")
        self.project = Project.open(self.root, n4=BINARY)

    def test_ncf_patch_preserves_source_and_shared_rows(self):
        self.assertEqual(self.project.scenes, ("box.nothing",))
        index = self.index.read_bytes()
        scene = self.project.scene("box.nothing")
        self.assertFalse(scene.write())
        scene.set_attribute([0, 0], "width", 20)
        scene.set_attribute([0, 1, 0, 0], "color", "#335577FF")
        scene.validate()
        self.assertEqual(self.file.read_bytes(), SCENE)
        self.assertTrue(scene.write())
        self.assertFalse(scene.write())
        expected = SCENE.replace(b"width='16'", b"width='20'").replace(b"#8FC2D6FF", b"#335577FF")
        self.assertEqual(self.file.read_bytes(), expected)
        self.assertEqual(self.index.read_bytes(), index)
        self.assertEqual(Project.open(self.index, n4=BINARY).scene("box.nothing").source, expected.decode())

    def test_standalone_owner_can_add_an_attribute(self):
        scene = Project.open(self.file, n4=BINARY).scene("box.nothing")
        scene.set_attribute([], "background", "#000000FF")
        self.assertTrue(scene.write())
        self.assertIn(b'background="#000000FF"', self.file.read_bytes())

    def test_invalid_patch_and_draft_do_not_write(self):
        scene = self.project.scene("box.nothing")
        with self.assertRaises(NativeError):
            scene.set_attribute([0, 0], "width", -8)
        self.assertEqual(scene.source.encode(), SCENE)
        scene.source = "<scene>"
        with self.assertRaises(NativeError):
            scene.write()
        self.assertEqual(self.file.read_bytes(), SCENE)

    def test_nested_scene_uses_a_project_relative_id(self):
        chapter = self.root / "chapter"
        chapter.mkdir()
        (chapter / "composition.timeline").write_text(
            "composition fps 24/1 size 64x64\n[0,12) V1 box.nothing\n")
        (chapter / "box.nothing").write_bytes(SCENE)
        self.index.write_text("composition fps 24/1 size 64x64\n[0,12) V1 chapter\n")
        project = Project.open(self.root, n4=BINARY)
        self.assertEqual(project.scenes, ("chapter/box.nothing",))
        with self.assertRaises(KeyError):
            project.scene("box.nothing")
        self.assertEqual(project.scene("chapter/box.nothing").source.encode(), SCENE)

    def test_concurrent_writers_preserve_the_winner(self):
        barrier = threading.Barrier(2)

        def save(width):
            scene = self.project.scene("box.nothing")
            scene.set_attribute([0, 0], "width", width)
            barrier.wait(timeout=5)
            try:
                scene.write()
            except ConcurrentEditError:
                return None
            return width

        with ThreadPoolExecutor(max_workers=2) as pool:
            outcomes = list(pool.map(save, (20, 30)))
        self.assertEqual(outcomes.count(None), 1)
        winner = next(outcome for outcome in outcomes if outcome is not None)
        self.assertIn(f"width='{winner}'".encode(), self.file.read_bytes())

    def test_external_write_during_validation_is_preserved(self):
        scene = self.project.scene("box.nothing")
        scene.set_attribute([0, 0], "width", 20)
        external = SCENE + b"\n"
        native = self.project._run

        def external_save(*args, **kwargs):
            result = native(*args, **kwargs)
            self.file.write_bytes(external)
            return result

        with patch.object(self.project, "_run", side_effect=external_save):
            with self.assertRaises(ConcurrentEditError):
                scene.write()
        self.assertEqual(self.file.read_bytes(), external)
