from dataclasses import FrozenInstanceError
from fractions import Fraction
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n


class SceneTests(TestCase):
    def test_still_uses_a_transparent_canvas_and_a_centered_rectangle_by_default(self):
        page = n.Scene(160, 90)
        page.rect(at=(40, 32), width=0, height=27.5, fill="white")
        page.circle(at=(-2.5, 20), r=0, fill="#33669980")
        root = ET.fromstring(page.freeze().ncf())
        self.assertEqual(root.tag, "scene")
        self.assertEqual(root.attrib, {"width": "160", "height": "90"})
        bar, dot = root
        self.assertEqual(bar.attrib, {"translate-x": "40", "translate-y": "32"})
        self.assertEqual(
            bar.find("rect").attrib,
            {
                "width": "0",
                "height": "27.5",
                "anchor-u": "0.5",
                "anchor-v": "0.5",
            },
        )
        self.assertEqual(dot.attrib, {"translate-x": "-2.5", "translate-y": "20"})
        self.assertEqual(dot.find("circle").attrib, {"r": "0"})
        self.assertEqual(dot.find("fill/paint/solid").get("color"), "#33669980")

    def test_attachment_and_linear_track_survive_a_value_only_edit(self):
        page = n.Scene(200, 80, fps=Fraction(30000, 1001), background="#223344FF")
        bar = page.rect(
            at=(20, 40), anchor=(0, 0.5), width=30, height=12, fill="#008080FF"
        )
        track = bar.width.linear([(3, 30), (9, 50), (15, 70)], fill="freeze")
        bar.circle(uv=(1, 0.5), r=6, fill="white")
        page.circle(at=(50, 40), r=2, fill="red")
        original = page.freeze()
        payload = original.ncf()
        self.assertIsInstance(original, n.Drawing)
        self.assertIs(type(payload), bytes)
        root = ET.fromstring(payload)
        self.assertEqual(root.get("background"), "#223344FF")
        self.assertEqual(root.get("frame-rate"), "30000/1001")
        bar_node, pin = root.findall("shape")
        self.assertEqual([node.tag for node in bar_node], ["rect", "fill", "shape"])
        self.assertEqual(bar_node.find("rect").get("anchor-u"), "0")
        pointer = bar_node.find("shape")
        self.assertEqual(pointer.attrib, {"u": "1", "v": "0.5"})
        self.assertEqual(pointer.find("circle").get("r"), "6")
        self.assertEqual(pointer.find("fill/paint/solid").get("color"), "#FFFFFFFF")
        self.assertEqual(pin.attrib, {"translate-x": "50", "translate-y": "40"})
        self.assertEqual(pin.find("fill/paint/solid").get("color"), "#FF0000FF")
        animation = bar_node.find("rect/animate")
        self.assertEqual(animation.attrib, {"attributeName": "width", "fill": "freeze"})
        self.assertEqual(
            [key.attrib for key in animation],
            [
                {"frame": "3", "value": "30", "ease": "linear"},
                {"frame": "9", "value": "50", "ease": "linear"},
                {"frame": "15", "value": "70"},
            ],
        )
        track.set_key(frame=15, value=100)
        revised = page.freeze()
        self.assertEqual(revised.ncf(), payload.replace(b'value="70"', b'value="100"'))
        track.set_key(frame=15, value=70)
        self.assertEqual(page.freeze(), original)
        self.assertEqual(original.ncf(), payload)
        self.assertNotEqual(revised, original)
        with self.assertRaises(FrozenInstanceError):
            original._payload = b"other"
        with self.assertRaises(TypeError):
            n.Drawing(bytearray(payload))

    def test_handles_target_one_instance_among_identical_siblings_and_pages(self):
        def add_bar(scene):
            bar = scene.rect(at=(7, 9), width=2, height=3, fill="white")
            return bar.width.linear([(0, 2), (1, 4)])

        page = n.Scene(24, 24, fps=30)
        other = n.Scene(24, 24, fps=30)
        left = add_bar(page)
        add_bar(page)
        add_bar(other)
        before = other.freeze()
        left.set_key(frame=1, value=8)
        root = ET.fromstring(page.freeze().ncf())
        tracks = root.findall("shape/rect/animate")
        self.assertEqual([track.get("fill") for track in tracks], ["remove", "remove"])
        self.assertEqual([track[-1].get("value") for track in tracks], ["8", "4"])
        self.assertEqual(other.freeze(), before)

    def test_mutating_input_lists_does_not_change_a_working_drawing(self):
        at, anchor, uv = [7, 9], [0, 1], [1.25, -0.5]
        keys = [[0, 2], [1, 4]]
        page = n.Scene(24, 24, fps=30)
        bar = page.rect(at=at, anchor=anchor, width=2, height=3, fill="white")
        bar.width.linear(keys)
        bar.circle(uv=uv, r=2, fill="white")
        page.circle(at=at, r=1, fill="red")
        before = page.freeze()
        keys[-1][1] = -2
        keys.clear()
        at.clear()
        anchor.reverse()
        uv[0] = 8
        self.assertEqual(page.freeze(), before)

    def test_viewport_and_clock_can_be_omitted_independently(self):
        self.assertEqual(n.Scene().freeze().ncf(), b"<scene />\n")
        scene = n.Scene(fps=24)
        scene.group().x.linear([(0, 0), (12, 30)])
        self.assertEqual(ET.fromstring(scene.freeze().ncf()).attrib, {"frame-rate": "24"})
        self.assertEqual(ET.fromstring(n.Scene(.5, 120.25).freeze().ncf()).attrib,
                         {"width": "0.5", "height": "120.25"})
        for one_axis in ({"width": 160}, {"height": 90}):
            with self.assertRaisesRegex(ValueError, "width and height together"):
                n.Scene(**one_axis)

    def test_invalid_canvas_clock_and_background_are_rejected(self):
        for value in (0, -1, False, "4", float("inf"), float("nan"), 2**-150, 1e39):
            with (
                self.subTest(dimension=value),
                self.assertRaises((TypeError, ValueError)),
            ):
                n.Scene(4, value)
        for rate in (False, 0, -1, 23.976, "24", 2**32, Fraction(1, 2**32)):
            with self.subTest(fps=rate), self.assertRaises((TypeError, ValueError)):
                n.Scene(2, 4, fps=rate)
        for color in ("#fff", "#888888", "black", "#zz0011ff", "red\n", 1):
            with (
                self.subTest(background=color),
                self.assertRaises((TypeError, ValueError)),
            ):
                n.Scene(2, 4, background=color)

    def test_invalid_shape_or_attachment_is_never_partially_added(self):
        page = n.Scene(24, 24)
        bar = page.rect(at=(7, 9), width=2, height=3, fill="white")
        before = page.freeze()
        for value in (-1, True, float("inf"), float("nan"), 10**400, "3"):
            with self.subTest(value=value), self.assertRaises((TypeError, ValueError)):
                page.circle(at=(1, 2), r=value, fill="red")
        with self.assertRaises(TypeError):
            page.rect(at=(1, 2), width=4, height=6, anchor=(0,), fill="white")
        with self.assertRaises(ValueError):
            bar.circle(uv=(0, 0), r=1, fill="missing")
        with self.assertRaises(ValueError):
            bar.width.linear([(0, 2), (1, 4)])
        self.assertEqual(page.freeze(), before)

    def test_failed_track_creation_and_edit_preserve_the_last_valid_state(self):
        page = n.Scene(24, 24, fps=30)
        width = page.rect(at=(7, 9), width=2, height=3, fill="white").width
        before = page.freeze()
        for keys in (
            [],
            [(1, 2)],
            [(2, 3), (2, 4)],
            [(3, 1), (2, 4)],
            [(0, 2), (3, -1)],
            [(0, 2), (True, 4)],
            [(0, 2), (2**32, 4)],
            [(0, 2), b"24"],
        ):
            with self.subTest(keys=keys), self.assertRaises((TypeError, ValueError)):
                width.linear(keys)
        with self.assertRaises(ValueError):
            width.linear([(0, 2), (4, 4)], fill="hold")
        self.assertEqual(page.freeze(), before)
        track = width.linear([(0, 2), (4, 4)])
        valid = page.freeze()
        with self.assertRaises(ValueError):
            width.linear([(0, 2), (4, 5)])
        for frame, value in ((3, 99), (False, 2), (4, -1), (4, float("nan"))):
            with self.subTest(frame=frame), self.assertRaises((TypeError, ValueError)):
                track.set_key(frame=frame, value=value)
        self.assertEqual(page.freeze(), valid)
        track.set_key(frame=4, value=5)
        self.assertNotEqual(page.freeze(), valid)
