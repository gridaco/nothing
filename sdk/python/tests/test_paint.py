"""Keep layer values reusable and each application's edits independent."""

from collections import namedtuple
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing import paint
from _batches import Cursor, Replay, Short


class PaintTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(160, 90, fps=24)
        self.dial = self.scene.circle(at=(80, 45), r=30)

    def test_stops_and_layers_are_captured_once_before_painting(self):
        before = self.scene.freeze()
        stops = [(0, "white"), (1, "red")]
        for values, apply, field in (
            (stops, lambda rows: paint.sweep((0, 0), rows), "stops"),
            (stops[1], lambda row: paint.sweep((0, 0), [stops[0], row]), r"stops\[1\]"),
            (["red", "white"], lambda layers: self.dial.stroke(layers, width=2), "color"),
        ):
            with self.subTest(field=field):
                pending = Cursor(values)
                next(pending)
                with self.assertRaisesRegex(TypeError, field):
                    apply(pending)
                self.assertEqual(pending.position, 1)
                with self.assertRaisesRegex(ValueError, field):
                    apply(Short(values))
                self.assertEqual(self.scene.freeze(), before)
        with self.assertRaisesRegex(ValueError, r"stops\[1\].offset"):
            paint.sweep((0, 0), [stops[0], (2, "red")])
        with self.assertRaisesRegex(ValueError, r"stops\[1\].color"):
            paint.sweep((0, 0), [stops[0], (1, "blue")])
        with self.assertRaisesRegex(TypeError, r"fill\[1\]"):
            self.scene.circle(at=(0, 0), r=4, fill=["red", None])
        self.assertEqual(self.scene.freeze(), before)
        Stop = namedtuple("Stop", ("offset", "color"))
        ramp = paint.diamond((0, 0), Replay([2, 3]), Replay([Stop(0, "white"), Replay([1, "red"])]))
        rim = self.dial.stroke(Replay(["white", ramp]), width=2)
        self.assertEqual(len(rim.paints[1].stops), 2)

    def test_layers_keep_order_and_reusing_a_ramp_does_not_share_tracks(self):
        stops = [(0, "red"), (1, "white")]
        ramp = paint.linear((-30, 0), (30, 0), stops, blend_mode="screen")
        stops.clear()
        self.dial.add_paint("#112233FF")
        face = self.dial.add_paint(ramp)
        rim = self.dial.stroke([ramp, paint.solid("white", blend_mode="multiply")], width=6)
        photo = rim.add_paint(paint.image("../art/wood & stone.PNG"))
        text = self.scene.text("", at=(5, 30), font="Arial", size=16)
        word = text.span("Go", fill=["red", ramp])
        word.add_paint("white").color.hold([(0, "white"), (2, "red")])

        face.blend_mode.hold([(0, "normal"), (8, "multiply")])
        face.stops[0].offset.linear([(0, 0), (8, 0.75)])
        face.stops[1].offset.linear([(0, 1), (8, 0.25)])
        rim.paints[0].stops[1].color.linear([(0, "white"), (8, "red")])
        photo.fit.hold([(0, "xMidYMid slice"), (8, "xMidYMid slice")])
        frozen = self.scene.freeze()
        circle, label = ET.fromstring(frozen.ncf()).findall("shape")
        fill, stroke, span = circle.find("fill"), circle.find("stroke"), label.find("text/span")
        self.assertEqual([p[0].tag for p in fill], ["solid", "gradient"])
        self.assertEqual(fill[1].get("blend-mode"), "screen")
        self.assertEqual(fill[1].find("animate").get("attributeName"), "blend-mode")
        self.assertEqual([s.get("stop-color") for s in fill[1][0]], ["#FF0000FF", "#FFFFFFFF"])
        self.assertEqual([s.find("animate")[1].get("value") for s in fill[1][0]], ["0.75", "0.25"])
        nodes = stroke.findall("paint")
        self.assertEqual([p[0].tag for p in nodes], ["gradient", "solid", "image"])
        self.assertEqual(stroke.findall("paint")[1].get("blend-mode"), "multiply")
        self.assertEqual(stroke.find(".//animate").get("attributeName"), "stop-color")
        image = stroke.find("paint/image")
        self.assertEqual(image.get("href"), "../art/wood & stone.PNG")
        self.assertEqual(image.find("animate").get("attributeName"), "preserveAspectRatio")
        self.assertEqual(span.text, "Go")
        self.assertIsNone(span.find("fill/paint/gradient/stop/animate"))
        self.assertEqual(span.find("fill/paint/solid/animate").get("attributeName"), "color")
        self.dial.paints[1].stops[1].offset.set_key(frame=8, value=0.5)
        self.assertEqual(self.scene.freeze().ncf(), frozen.ncf().replace(b'"0.25"', b'"0.5"'))

    def test_types_share_one_stop_list_and_keep_their_own_geometry(self):
        ramp = paint.gradient("linear", [(0, "red")], start=(0, 0), end=(10, 0),
                              center=(1, 2), r=4, radii=(5, 6))
        layer = self.dial.add_paint(ramp)
        layer.type.hold([(0, "linear"), (4, "sweep"), (8, "radial"), (12, "diamond")])
        layer.units.hold([(0, "userSpaceOnUse"), (12, "userSpaceOnUse")])
        coordinates = ("x1", "y1", "x2", "y2", "cx", "cy", "r", "rx", "ry")
        for i, name in enumerate(coordinates, 1):
            getattr(layer, name).linear([(0, i), (12, 2 * i)])
        for value in (paint.sweep((0, 0), []), paint.radial((1, 2), 7, []),
                      paint.diamond((2, 3), (4, 5), [])):
            self.assertEqual(self.dial.add_paint(value).stops, ())
        ramps = ET.fromstring(self.scene.freeze().ncf()).findall("shape/fill/paint/gradient")
        self.assertEqual([g.get("type") for g in ramps], ["linear", "sweep", "radial", "diamond"])
        self.assertEqual(len(ramps[0].findall("stop")), 1)
        self.assertEqual(
            [t.get("attributeName") for t in ramps[0].findall("animate")],
            ["type", "gradientUnits", *coordinates],
        )
        self.assertEqual(ramps[3].get("rx"), "4")
        self.assertEqual(ramps[3].get("ry"), "5")

    def test_stroke_tracks_and_bottom_solid_stay_with_one_outline(self):
        base = self.dial.stroke("red", width=4, align="inside", miter_limit=2)
        self.dial.stroke("white", width=0)
        base.cap.hold([(0, "square"), (4, "round")])
        base.join.hold([(0, "miter"), (4, "bevel")])
        base.align.hold([(0, "inside"), (4, "outside")])
        base.miter_limit.linear([(0, 2), (4, 1)])
        base.color.linear([(0, "red"), (4, "white")])
        inner, outer = ET.fromstring(self.scene.freeze().ncf()).findall("shape/stroke")
        self.assertEqual(inner.get("stroke-align"), "inside")
        self.assertEqual(inner.get("stroke-miterlimit"), "2")
        self.assertEqual(
            [t.get("attributeName") for t in inner.findall("animate")],
            ["stroke-linecap", "stroke-linejoin", "stroke-align", "stroke-miterlimit"],
        )
        self.assertEqual(inner.find("paint/solid/animate").get("attributeName"), "color")
        self.assertIsNone(outer.find(".//animate"))

    def test_bad_paints_and_edits_leave_no_partial_stacks_or_tracks(self):
        layer = self.dial.add_paint(paint.radial((0, 0), 1, [(0.2, "red")]))
        saved = self.scene.freeze()
        for fail in (
            lambda: self.scene.circle(at=(0, 0), r=1, fill=[]),
            lambda: self.scene.circle(at=(0, 0), r=1, fill=["white", None]),
            lambda: self.dial.stroke(["red", 0], width=1),
            lambda: self.dial.stroke("red", width=1, miter_limit=0.5),
            lambda: self.dial.stroke("red", width=1, align="left"),
            lambda: self.dial.add_paint("<solid/>"),
            lambda: paint.solid("white", blend_mode="pass-through"),
            lambda: paint.linear((1, 2), (1.00000001, 2), []),
            lambda: paint.radial((0, 0), 0, []),
            lambda: paint.diamond((0, 0), (1, -1), []),
            lambda: paint.sweep((0, 0), [(0, "white"), (1.1, "red")]),
            lambda: paint.image("https://example.org/photo.png"),
            lambda: paint.image("assets/http:photo.png"),
            lambda: paint.image("/art/leaf.svg"),
            lambda: paint.image("photo.mp4"),
            lambda: paint.image("photo.jpg", fit="stretch"),
            lambda: layer.color,
            lambda: layer.x1,
            lambda: layer.r.linear([(0, 1), (5, 0)]),
            lambda: layer.stops[0].offset.hold([(0, 0), (5, 1.1)]),
            lambda: layer.type.hold([(0, "radial"), (5, "diamond")]),
        ):
            with (
                self.subTest(line=fail.__code__.co_firstlineno),
                self.assertRaises((ValueError, TypeError)),
            ):
                fail()
            self.assertEqual(self.scene.freeze(), saved)
