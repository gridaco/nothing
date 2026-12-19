"""A brush changes how one stroke uses its contour, trim and paints."""

from collections import UserList
from copy import copy, deepcopy
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from _batches import Cursor, Replay, Short


class BrushTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(160, 90, fps=24)
        self.ring = self.scene.circle(at=(80, 45), r=30)

    def test_profile_refusal_leaves_the_stroke_and_held_keys_editable(self):
        stroke = self.ring.stroke("red", width=3)
        before = self.scene.freeze()
        for name in ("slice", "widths", "positions"):
            with self.subTest(name=name):
                pending = Cursor([0, 1])
                next(pending)
                for batch, error in ((pending, TypeError), (UserList([0, 1]), TypeError),
                                     (Short([0, 1]), ValueError)):
                    with self.assertRaisesRegex(error, name):
                        stroke.brush("nib.svg", **({"widths": (0, 1)} | {name: batch}))
                    self.assertEqual(self.scene.freeze(), before)
                self.assertEqual(pending.position, 1)
        with self.assertRaisesRegex(ValueError, r"positions\[2\]"):
            stroke.brush("nib.svg", widths=[1, 2, 1], positions=[0, 0.8, 0.6])
        nib = stroke.brush("nib.svg", widths=Replay([0, 1]), positions=Replay([0, 1]), slice=2)
        track = nib.widths.hold([(0, [0, 1]), (8, [1, 0])])
        saved = self.scene.freeze()
        pending = Cursor([1, 2])
        next(pending)
        with self.assertRaisesRegex(TypeError, "widths"):
            track.set_key(frame=8, value=pending)
        self.assertEqual(pending.position, 1)
        self.assertEqual(self.scene.freeze(), saved)
        track.set_key(frame=8, value=[1, 2])
        self.assertIn(b'value="1 2"', self.scene.freeze().ncf())

    def test_stretch_is_a_single_static_asset_and_keeps_the_seam(self):
        self.ring.stroke("red", width=5)
        ink = self.ring.stroke("white", width=2, end=1.25)
        ink.brush("./ink.svg")
        a, b = ET.fromstring(self.scene.freeze().ncf()).findall("shape/stroke")
        self.assertIsNone(a.find("brush"))
        self.assertEqual(b.find("brush").attrib, {"href": "./ink.svg", "type": "stretch"})
        self.assertEqual(b.find("trim").attrib, {"start": "0", "end": "1.25"})
        self.assertEqual(b.find("paint/solid").get("color"), "#FFFFFFFF")

    def test_profile_keys_live_on_the_stroke_and_slice_keys_on_the_brush(self):
        ink = self.ring.stroke("red", width=4, end=0)
        widths = [0, 1, 0]
        nib = ink.brush("paper.png", widths=widths, positions=(0, 0.4, 1), slice=(2, 3))
        nib.widths.hold([(0, widths), (6, (1, 2, 1))])
        nib.positions.hold([(0, (0, 0.5, 1)), (6, (0, 0, 1))])
        nib.slice.hold([(0, [1]), (6, (3, 4))])
        nib.type.hold([(0, "stretch"), (6, "stretch-progressive")])
        ink.end.linear([(0, 0), (12, 1)])
        widths.clear()
        stroke = ET.fromstring(self.scene.freeze().ncf()).find("shape/stroke")
        self.assertEqual(stroke.get("stroke-profile-widths"), "0 1 0")
        self.assertEqual(stroke.get("stroke-profile-positions"), "0 0.4 1")
        self.assertEqual(stroke.find("trim/animate").get("attributeName"), "end")
        self.assertEqual(stroke.find("brush").get("slice"), "2 3")
        self.assertEqual(
            [(t.get("attributeName"), t[0].get("value"), t[1].get("value"))
             for t in stroke.findall("animate")],
            [("stroke-profile-widths", "0 1 0", "1 2 1"),
             ("stroke-profile-positions", "0 0.5 1", "0 0 1")],
        )
        self.assertEqual(
            [(t.get("attributeName"), t[0].get("ease"), t[1].get("value"))
             for t in stroke.findall("brush/animate")],
            [("slice", "hold", "3 4"), ("type", "hold", "stretch-progressive")],
        )

    def test_scatter_controls_switch_in_place_without_restarting_the_trim(self):
        ink = self.ring.stroke("white", width=2, end=0)
        ink.end.linear([(0, 0), (24, 1)])
        marks = ink.brush(
            "dot.png", spacing=8, phase=-4, orient="auto", overlap="max",
            seed=42, size_variation=0.25, angle_variation=30,
        )
        marks.type.hold([(0, "stretch"), (6, "scatter")], fill="freeze")
        marks.seed.hold([(0, 0), (12, 2**32 - 1)])
        marks.overlap.hold([(0, "max"), (12, "accumulate")])
        marks.orient.hold([(0, "none"), (12, "auto")])
        marks.phase.linear([(0, -4), (12, 4)])
        marks.spacing.linear([(0, 8), (12, 16)])
        marks.size_variation.linear([(0, 0), (12, 1)])
        marks.angle_variation.linear([(0, 0), (12, 360)])
        stroke = ET.fromstring(self.scene.freeze().ncf()).find("shape/stroke")
        self.assertEqual(stroke.find("trim/animate")[1].get("frame"), "24")
        brush = stroke.find("brush")
        self.assertEqual(brush.attrib, {
            "href": "dot.png", "type": "stretch", "spacing": "8", "phase": "-4",
            "orient": "auto", "overlap": "max", "seed": "42",
            "size-variation": "0.25", "angle-variation": "30",
        })
        self.assertEqual(
            {t.get("attributeName"): t[0].get("ease") for t in brush},
            {"type": "hold", "seed": "hold", "overlap": "hold", "orient": "hold",
             "phase": "linear", "spacing": "linear", "size-variation": "linear",
             "angle-variation": "linear"},
        )

    def test_static_spacing_is_read_only_and_a_new_track_can_be_revised(self):
        ink = self.ring.stroke("red", width=5)
        brush = ink.brush("star.svg", type="scatter", spacing=60)
        before = self.scene.freeze()
        with self.assertRaisesRegex(AttributeError, "spacing"):
            brush.spacing = 30
        with self.assertRaisesRegex(ValueError, "no spacing key at frame 0.*no track"):
            brush.spacing.set_key(frame=0, value=30)
        self.assertEqual(self.scene.freeze(), before)
        brush.spacing.hold([(0, 60), (12, 30)], fill="freeze")
        copy(brush).spacing.set_key(frame=12, value=40)
        deepcopy(brush).spacing.set_key(frame=12, value=50)
        saved = ET.fromstring(self.scene.freeze().ncf()).find("shape/stroke/brush")
        self.assertEqual(saved.get("spacing"), "60")
        self.assertEqual(saved.find("animate")[1].get("value"), "40")

    def test_missing_spacing_names_the_failed_key_and_leaves_the_track_editable(self):
        nib = self.ring.stroke("red", width=5).brush("taper.svg")
        before = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "frame 7.*stroke.*positive spacing"):
            nib.type.hold([(0, "stretch"), (7, "scatter")])
        self.assertEqual(self.scene.freeze(), before)
        nib.type.hold([(0, "stretch"), (7, "stretch-progressive")])
        after = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "frame 7.*positive spacing"):
            nib.type.set_key(frame=7, value="scatter")
        self.assertEqual(self.scene.freeze(), after)
        nib.spacing.linear([(0, 10), (12, 8)], fill="freeze")
        with self.assertRaisesRegex(ValueError, "positive spacing at creation"):
            nib.type.set_key(frame=7, value="scatter")

    def test_invalid_brush_and_profile_values_leave_no_brush_or_stroke_attributes(self):
        ink = self.ring.stroke("red", width=5)
        before = self.scene.freeze()
        for invalid in (
            {"type": "scatter"}, {"type": "scatter", "spacing": 1, "widths": [1]},
            {"spacing": 0}, {"type": "stamp"}, {"spacing": 1e-99},
            {"phase": float("inf")}, {"orient": True}, {"overlap": "sum"}, {"seed": True},
            {"type": "scatter", "spacing": 1, "phase": 2**51, "size_variation": 0.2},
            {"seed": -1}, {"seed": 2**32}, {"angle_variation": -0.1}, {"size_variation": 1.2},
            {"slice": -1}, {"slice": [0, 0, 0]}, {"widths": []}, {"widths": [1, -1]},
            {"positions": [0]}, {"widths": [1, 2], "positions": [0]},
            {"widths": [1, 2], "positions": [1, 0]}, {"href": ""}, {"href": "/tmp/brush"},
        ):
            with self.subTest(invalid=invalid), self.assertRaises((ValueError, TypeError)):
                ink.brush(**({"href": "brush.svg"} | invalid))
            self.assertEqual(self.scene.freeze(), before)

    def test_alignment_and_profile_guards_work_in_both_edit_orders(self):
        inside = self.ring.stroke("white", width=3, align="inside")
        keyed = self.ring.stroke("white", width=3)
        keyed.align.hold([(0, "center"), (6, "outside")])
        lap = self.ring.stroke("white", width=3, end=1.25)
        ink = self.ring.stroke("red", width=2)
        align = ink.align
        nib = ink.brush("ink.svg", widths=[1], spacing=1)
        mark = self.ring.stroke("red", width=1).brush("dot.png", type="scatter", spacing=5)
        before = self.scene.freeze()
        for fail in (
            lambda: inside.brush("ink.svg"),
            lambda: keyed.brush("ink.svg"),
            lambda: lap.brush("ink.svg", type="stretch-progressive"),
            lambda: ink.brush("another.svg"),
            lambda: align.hold([(0, "center"), (2, "inside")]),
            lambda: nib.type.hold([(0, "stretch"), (4, "scatter")]),
            lambda: nib.slice.hold([(0, 1), (4, -1)]),
            lambda: mark.widths.hold([(0, [1]), (4, [2])]),
            lambda: mark.positions.hold([(0, [0]), (4, [1])]),
        ):
            with self.subTest(line=fail.__code__.co_firstlineno), self.assertRaises(ValueError):
                fail()
            self.assertEqual(self.scene.freeze(), before)

    def test_generated_contours_have_no_trim_or_brush(self):
        word = self.scene.text("Go", at=(0, 20), font="Arial", size=12)
        region = self.scene.boolean("subtraction")
        region.circle(at=(0, 0), r=10)
        region.circle(at=(5, 0), r=5)
        for shape in (word, region):
            ink = shape.stroke("red", width=3)
            with self.assertRaises(ValueError):
                ink.brush("taper.svg")
            with self.assertRaises(ValueError):
                ink.end.linear([(0, 0), (1, 1)])
            with self.assertRaises(ValueError):
                shape.stroke("white", width=2, start=0)
        root = ET.fromstring(self.scene.freeze().ncf())
        self.assertEqual(len(root.findall("shape/stroke")), 2)
        self.assertIsNone(root.find(".//trim"))
        self.assertIsNone(root.find(".//brush"))
