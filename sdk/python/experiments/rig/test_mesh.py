"""A successful render or a successful scene check cannot authorize a repair."""

import os
from pathlib import Path
import tempfile
import unittest

from experiments.attachment import map_case
from mesh_case import counterexample, preview, refuse
from nothing.editor import ConcurrentEditError
from revision import Revision
from test_repair import restore_fold
from wren import rename


@unittest.skipUnless((os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")), "set NOTHING_BIN for native validation")
class MeshTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        map_case.write(self.folder)
        self.path = self.folder / "rebound.nothing"
        self.path.write_bytes((self.folder / "start.nothing").read_bytes())
        registration = preview(Revision.read(self.path), map_case)
        self.assertTrue(registration.save())
        self.path.write_text(map_case.edit(registration.data.decode()))

    def test_stale_repair_cannot_overwrite_a_later_drawing(self):
        plan = preview(Revision.read(self.path))
        plan.check()
        other = self.path.read_bytes().replace(b"176,32", b"208,16")
        self.path.write_bytes(other)
        with self.assertRaises(ConcurrentEditError):
            plan.save()
        self.assertEqual(self.path.read_bytes(), other)
        revised = preview(Revision.read(self.path))
        self.assertTrue(revised.save())
        self.assertIn(b'translate-x="-24" translate-y="8"', self.path.read_bytes())
        self.assertFalse(preview(Revision.read(self.path)).save())

    def test_ordinary_references_can_be_valid_while_a_registration_is_stale(self):
        self.assertTrue(preview(Revision.read(self.path)).save())
        with self.assertRaisesRegex(ValueError, "private driven morph"):
            rename(self.path.read_bytes(), "fold", "crease")
        self.assertIn("registration changed", counterexample(self.folder))

    def test_manual_change_to_a_generated_translation_requires_review(self):
        self.assertTrue(preview(Revision.read(self.path)).save())
        accepted = self.path.read_bytes()
        self.path.write_bytes(accepted.replace(b'translate-x="-40"', b'translate-x="-39"'))
        self.assertIn("generated translations", refuse(self.path))

        def reviewed():
            before = Revision.read(self.path)
            return before.propose(restore_fold(before.data, "attach-ticket", "-40", reviewed_x="-39"))

        stale = reviewed()
        stale.check()
        # Another artist retimed the lift while the correction was under review.
        def retime(data):
            return data.replace(b'frame="10" value="0"', b'frame="7" value="0"')

        self.path.write_bytes(retime(self.path.read_bytes()))
        with self.assertRaises(ConcurrentEditError):
            stale.save()
        self.assertTrue(reviewed().save())
        self.assertEqual(self.path.read_bytes(), retime(accepted))
        self.assertFalse(reviewed().save())
        self.assertFalse(preview(Revision.read(self.path)).save())
