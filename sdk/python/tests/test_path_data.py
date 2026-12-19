"""Public path authoring preserves source spelling and validates continuous edits."""

from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.edit import Composition


class PathDataTests(TestCase):
    def test_empty_repeated_relative_and_compound_paths_remain_editable(self):
        page = n.Scene(120, 92)
        paths = [
            "", " \r\n\t ", "M0 0", "M0 0 Z", "M0 0 1 1", "m0 0 l1 1",
            "M0 0 L1 1 M2 2 L3 3", "M0 0 L1 1 Z L2 2", "M0 0 L1 1 Z Z",
            "m12 32 8-12 h12 v-4 c4 0 8-4 12-4 s8 4 12 4 q4 0 8 4 t8 4 a8 8 0 018 8 L80 40 H12 z",
            " M.1.2,\n+2e1,-4E-1 H1 2V3,4 L1-2 C5 6 7 8 9 10 S11 12 13 14 Q1 2 3 4 T5 6 ",
            "M0 0 A-8 8 0 0 \t, 1\n, 16 16 8 -8 0 00-4.5.1Z",
        ]
        for d in paths:
            page.path(d)
        root = ET.fromstring(page.freeze().ncf())
        self.assertEqual([p.get("d") for p in root.findall("shape/path")], paths)

    def test_bad_commands_flags_and_separators_never_insert_a_partial_shape(self):
        page = n.Scene(120, 92)
        before = page.freeze()
        for d in (
            "none", "path('M0 0')", "M,0 0", "M0 0, L1 1", "M0 0,,1 1",
            "M0 0 Z 1 2", "M0 0 ,Z", "M0 0 R1 2", "M0 0 q1 2 3 4 5",
            "M0 0 H", "M0 0 T1", "M0 0 S1 2 3", "M0 0 v1e+", "M0 0 h1.",
            "M0 0 A8 8 0 0216 16", "M0 0 A8 8 0 +1 1 16 16",
            "M0 0 a8 8 0 0 , ,1 16 16", "M0 0 a8 8 0 0116",
            "M0 0 a8 8 0 0 , 1 ,", "M0\u00a00", "M0 0v\u0661",
        ):
            with self.subTest(d=d), self.assertRaises(ValueError):
                page.path(d)
        self.assertEqual(page.freeze(), before)

    def test_linear_expands_moves_and_arc_flags_but_preserves_the_written_keys(self):
        page = n.Scene(64, 64, fps=24)
        shape = page.path("M0 0")
        start = "m0 0 4 4A8 8 0 0116 16z"
        middle = "m1,2 l4,4 A8 8 0 0 0 18 14 Z"
        end = "m2 4 6 6 A-8 8 0 1 , 0 20 12z"
        shape.d.linear([(0, start), (12, middle), (24, end)], fill="freeze")
        frozen = page.freeze()
        geometry = ET.fromstring(frozen.ncf()).find("shape/path")
        self.assertEqual(geometry.get("d"), "M0 0")
        track = geometry.find("animate")
        self.assertEqual(track.attrib, {"attributeName": "d", "fill": "freeze"})
        self.assertEqual([key.get("value") for key in track], [start, middle, end])
        self.assertEqual([key.get("ease") for key in track], ["linear", "linear", None])
        for frame in (0, 12, 24):
            for bad in (middle.replace("l", "L"), middle.replace("A", "a"), middle[:-1], "M"):
                with self.subTest(frame=frame, bad=bad), self.assertRaises(ValueError):
                    shape.d.set_key(frame=frame, value=bad)
        self.assertEqual(page.freeze(), frozen)
        shape.d.set_key(frame=12, value=end)
        self.assertEqual(page.freeze().ncf(), frozen.ncf().replace(middle.encode(), end.encode()))

    def test_held_keys_allow_changes_in_command_family_case_and_count(self):
        page = n.Scene(64, 64, fps=24)
        shape = page.path("M1 1 h4")
        before = page.freeze()
        for change in ("M0 0 L4 0", "m0 0 h4", "M0 0 h4 4", "", "M0 0 h4z"):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "hold"):
                shape.d.linear([(0, "M1 1 h4"), (12, change)])
        self.assertEqual(page.freeze(), before)
        shape.d.hold([(0, "M0 0 L4 0"), (12, "")])
        shape.d.set_key(frame=0, value="m1 2 3 4")
        after = page.freeze()
        with self.assertRaises(ValueError):
            shape.d.set_key(frame=12, value="M0 0,")
        self.assertEqual(page.freeze(), after)
        track = ET.fromstring(after.ncf()).find("shape/path/animate")
        self.assertEqual(track[0].get("ease"), "hold")
        self.assertEqual([key.get("value") for key in track], ["m1 2 3 4", ""])

    def test_attachments_count_endpoints_and_compound_trim_cannot_wrap(self):
        page = n.Scene(64, 64)
        curve = page.path("m4 4 1 2h8 9a8 8 0 0116 16")
        curve.at_vertex(4)
        with self.assertRaises(ValueError):
            curve.at_vertex(5)
        for d in ("M0 0h4z M2 2v8z", "M0 0h4z v8z"):
            compound = page.path(d)
            with self.subTest(d=d), self.assertRaises(ValueError):
                compound.stroke("white", width=1, end=1.25)

    def test_geometry_masks_require_every_drawn_subpath_to_close(self):
        film = Composition(64, 64, fps=24)
        film.masked("M1 1h8v8z m2 2h4v4Z")
        for d in ("M1 1h8v8 m2 2h4v4Z", "M1 1h8v8z m2 2h4v4", "M1 1h8v8z l2 2"):
            with self.subTest(d=d), self.assertRaises(ValueError):
                film.masked(d)

    def test_held_path_edits_keep_boolean_operands_closed(self):
        page = n.Scene(64, 64, fps=24)
        region = page.boolean("intersection", fill="white")
        region.circle(at=(16, 16), r=10)
        clip = region.path("M1 1h24v24z")
        clip.d.hold([(0, "M1 1h24v24z"), (12, "M12 0L24 32H0Z")])
        before = page.freeze()
        with self.assertRaisesRegex(ValueError, "close"):
            clip.d.set_key(frame=12, value="M1 1h8v8 M2 2h4v4z")
        self.assertEqual(page.freeze(), before)
