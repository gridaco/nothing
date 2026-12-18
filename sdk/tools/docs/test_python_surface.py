"""Drift controls for the private Python inventory. Run against an installed wheel."""

from pathlib import Path
from runpy import run_path
from typing import Never, get_overloads
import unittest
from unittest.mock import patch

from nothing import Scene
from nothing.animation import seconds

HERE = Path(__file__).parent
SELECTED = run_path(str(HERE / "python_api.py"))["REVIEWED"]


def inventory():
    rows = run_path(str(HERE / "python_surface.py"))["surface"](SELECTED)
    return {row["id"]: row for row in rows}


class PythonSurface(unittest.TestCase):
    def test_member_help_and_value_shapes_have_distinct_sources(self):
        rows = inventory()
        for row in rows.values():
            with self.subTest(name=row["id"]):
                self.assertTrue(row["help"] or row.get("note"))
                self.assertTrue((HERE.parents[2] / row["source"]).is_file())
                self.assertEqual("acquire" in row, not row["exported"])
                self.assertNotRegex(row["signature"], r"nothing\._|~_|NoneType|<omitted>")
        self.assertIn("Vertical radius", rows["nothing.Scene.ellipse().ry"]["help"])
        for field in ("nothing.Source.duration", "nothing.paint.Fill"):
            self.assertFalse(rows[field]["help"])
            self.assertTrue(rows[field]["note"])

    def test_producer_paths_and_inherited_type_arguments(self):
        rows = inventory()
        brush = rows["nothing.Scene.boolean().stroke().brush().spacing"]
        self.assertEqual(brush["owner"], "Brush")
        self.assertIn("scene.path", brush["acquire"])
        self.assertNotIn("boolean", brush["acquire"])
        self.assertIn("pass-through", rows["nothing.Scene.circle().blend_mode"]["signature"])
        self.assertNotIn("pass-through", rows["nothing.Scene.sequence()[link].blend_mode"]["signature"])
        mask = rows["nothing.edit.Composition.masked().mask"]
        self.assertEqual(mask["signature"], "PathMask | Placement")

    def test_overloads_have_stable_receivers_and_real_defaults(self):
        before = inventory()
        with patch("typing.get_overloads", lambda fn: list(reversed(get_overloads(fn)))):
            self.assertEqual(inventory(), before)
        sequence = "nothing.Scene.sequence"
        self.assertNotIn(sequence + "()[link].content", before)
        self.assertIn(sequence + "()[inline].content", before)
        self.assertEqual(before[sequence + "()[link].trim"]["kind"], "retired")
        self.assertEqual(before[sequence]["signature"].count("seconds(0)"), 2)
        with patch.dict(Scene.sequence.__kwdefaults__, source_start=seconds(1, 2)):
            self.assertEqual(inventory()[sequence]["signature"].count("seconds(1, 2)"), 2)

    def test_missing_reference_does_not_hide_new_members(self):
        def stop(self) -> Never:
            raise AssertionError("a survey must not invoke a method")

        @property
        def position(self) -> int:
            raise AssertionError("a survey must not evaluate a property")

        freeze = Scene.freeze
        self.addCleanup(setattr, Scene, "freeze", freeze)
        del Scene.freeze
        with (
            patch.object(Scene, "stop", stop, create=True),
            patch.object(Scene, "position", position, create=True),
        ):
            observed = inventory()
        self.assertNotIn("nothing.Scene.freeze", observed)
        self.assertEqual(observed["nothing.Scene.stop"]["kind"], "method")
        self.assertEqual(observed["nothing.Scene.position"]["signature"], "int")
        self.assertIn("nothing.Scene.action().play().retime", observed)

    def test_public_members_and_help(self):
        with patch.object(Scene.freeze, "__doc__", "Revised help"):
            observed = inventory()
        self.assertEqual(observed["nothing.Scene.freeze"]["help"], "Revised help")
        self.assertIn("nothing.Scene.ellipse().ry", observed)
        self.assertIn("nothing.paint.Fill", observed)
        self.assertIn("nothing.edit.Composition.place().slip", observed)
        self.assertIn("nothing.editor.Project.open", observed)
        self.assertNotIn("_geometry", observed["nothing.recipes.during().pose"]["signature"])
        self.assertIn("width", observed["nothing.Scene"]["signature"])


if __name__ == "__main__":
    unittest.main()
