"""Use real source. Host checks require NOTHING_BIN, no renderer."""

import os
from pathlib import Path
import shutil
import tempfile
import unittest

from nothing.editor import ConcurrentEditError, NativeError
from revision import Revision
from wren import rename

RUNTIME = Path(__file__).resolve().parents[4] / "runtime"
WREN = RUNTIME / "examples/wren"
OLD = "knee-L-depth"
NEW = "knee-L-profile"


class SourceTest(unittest.TestCase):
    data = (WREN / "wren.nothing").read_bytes()

    def test_one_declaration_and_seven_targets_on_each_of_three_anonymous_paths(self):
        edit = rename(self.data, OLD, NEW)
        self.assertEqual([len(lines) for _, lines in edit.uses], [7, 7, 7])
        self.assertEqual(self.data.count(OLD.encode()), 22)
        self.assertEqual(edit.data, self.data.replace(OLD.encode(), NEW.encode()))
        self.assertEqual(rename(edit.data, NEW, OLD).data, self.data)
        self.assertEqual(rename(self.data, OLD, OLD).data, self.data)

    def test_preserve_comment_host_fields_whitespace_and_quotes(self):
        note = b"""<!-- Wren \xe2\x98\x85 knee-L-depth -->\r\n    """
        source = self.data.replace(b'<morph id="knee-L-depth">',
            note + b"""<morph xmlns:h="urn:review" h:id="knee-L-depth" """
            b"""h:note='> id="knee-L-depth"' id = 'knee-L-&#100;epth'>""")
        result = rename(source, OLD, NEW).data
        self.assertIn(note, result)
        self.assertEqual(result, source.replace(b"knee-L-&#100;epth", NEW.encode())
                         .replace(b'morph="knee-L-depth"', b'morph="knee-L-profile"'))

    def test_refuse_collision_unknown_control_and_indirect_use(self):
        for name in ("stage", "cam", "knee-R-depth", "with space"):
            with self.assertRaises(ValueError):
                rename(self.data, OLD, name)
        with self.assertRaises(ValueError):
            rename(self.data, "absent", NEW)
        indirect = self.data.replace(b"<shape>", b"""<morph id="also">
          <combine by="product" morphs="knee-L-depth knee-R-depth"/>
        </morph><shape>""", 1)
        with self.assertRaisesRegex(ValueError, "combine at line"):
            rename(indirect, OLD, NEW)


@unittest.skipUnless((os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")), "set NOTHING_BIN for native validation")
class HostTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        folder = shutil.copytree(WREN, Path(temp.name) / "copy")
        self.before = Revision.read(folder, "wren.nothing")
        self.path = self.before.path
        self.plan = self.before.propose(rename(self.before.data, OLD, NEW).data)

    def test_preview_and_validation_are_read_only_then_save_exact_bytes_once(self):
        self.assertIn(NEW, self.plan.diff())
        self.plan.check()
        self.assertEqual(self.path.read_bytes(), self.before.data)
        self.assertTrue(self.plan.save())
        self.assertEqual(self.path.read_bytes(), self.plan.data)
        with self.assertRaises(ConcurrentEditError):
            self.plan.save()
        after = Revision.read(self.before.project, self.before.key)
        stat = self.path.stat()
        self.assertFalse(after.propose(after.data).save())
        self.assertEqual(self.path.stat().st_ino, stat.st_ino)

    def test_valid_xml_missing_references_cannot_be_published(self):
        partial = self.before.propose(self.before.data.replace(OLD.encode(), NEW.encode(), 1))
        for operation in partial.check, partial.save:
            with self.assertRaises(NativeError):
                operation()
            self.assertEqual(self.path.read_bytes(), self.before.data)

    def test_even_a_noop_must_notice_another_writer(self):
        self.plan.check()
        other = self.before.data + b"<!-- new revision -->\n"
        self.path.write_bytes(other)
        for change in self.plan, self.before.propose(self.before.data):
            with self.assertRaises(ConcurrentEditError):
                change.save()
            self.assertEqual(self.path.read_bytes(), other)
