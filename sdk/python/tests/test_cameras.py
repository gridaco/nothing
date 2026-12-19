"""The saved drawing keeps named 2D views separate from their selection."""

from fractions import Fraction
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n


class CameraTests(TestCase):
    def test_one_axis_can_follow_the_enclosing_viewport_before_the_first_key(self):
        page = n.Scene(fps=24)
        horizontal = page.camera("pan", center=(12, None))
        horizontal.center_y.linear([(8, 16), (16, 32)])
        page.camera("rise", center=[None, 0])
        pan, rise = ET.fromstring(page.freeze().ncf()).findall("camera")
        self.assertEqual(pan.get("center-x"), "12")
        self.assertNotIn("center-y", pan.attrib)
        self.assertEqual(pan.find("animate").get("attributeName"), "center-y")
        self.assertNotIn("center-x", rise.attrib)
        self.assertEqual(rise.get("center-y"), "0")

    def test_no_camera_keeps_the_original_bytes_and_the_first_view_needs_no_clock(self):
        page = n.Scene(101, 73)
        self.assertEqual(page.freeze().ncf(), b'<scene width="101" height="73" />\n')
        wide = page.camera("Wide_1-a")
        page.camera("wide_1-a", center=(120, -3.5), zoom=2, roll=90)
        still = page.freeze()
        root = ET.fromstring(still.ncf())
        self.assertEqual(root.get("camera"), "Wide_1-a")
        self.assertEqual([node.tag for node in root], ["camera", "camera"])
        # Let the reader resolve the center from the viewport, including odd sizes.
        self.assertEqual(root[0].attrib, {"id": "Wide_1-a", "zoom": "1", "roll": "0"})
        self.assertEqual(root[1].attrib, {
            "id": "wide_1-a", "center-x": "120", "center-y": "-3.5",
            "zoom": "2", "roll": "90",
        })
        with self.assertRaisesRegex(ValueError, "fps"):
            wide.center_x.linear([(0, 10), (5, 15)])
        with self.assertRaisesRegex(ValueError, "fps"):
            page.cut(to=wide, at=5)
        self.assertEqual(page.freeze(), still)

    def test_recut_changes_only_one_address_and_keeps_both_pans_and_the_subject(self):
        def build(cut):
            scene = n.Scene(160, 90, fps=Fraction(30000, 1001))
            subject = scene.group()
            subject.circle(at=(0, 45), r=4, fill="red")
            subject.x.linear([(0, 5), (60, 155)], fill="freeze")
            wide = scene.camera("wide")
            detail = scene.camera("detail", center=(5, 45), zoom=2)
            wide.center_x.linear([(0, 80), (60, 90)], fill="freeze")
            detail.center_x.linear([(0, 5), (60, 155)], fill="freeze")
            scene.cut(to=detail, at=cut)
            first = scene.freeze()
            scene.cut(to=wide, at=48)
            return first.ncf(), scene.freeze().ncf()

        first, original = build(24)
        root = ET.fromstring(original)
        self.assertEqual(root.get("frame-rate"), "30000/1001")
        self.assertEqual(root.get("camera"), "wide")
        self.assertEqual([c.get("id") for c in root.findall("camera")], ["wide", "detail"])
        for path in ("group", "camera[@id='wide']", "camera[@id='detail']"):
            self.assertEqual([k.get("frame") for k in root.findall(f"{path}/animate/key")],
                             ["0", "60"])
        # NCF holds each outgoing segment until the next exact key. Freeze
        # keeps the last key selected at and beyond the end of the track.
        selector, = root.findall("animate")
        self.assertEqual(selector.attrib, {"attributeName": "camera", "fill": "freeze"})
        self.assertEqual([k.attrib for k in selector], [
            {"frame": "0", "value": "wide", "ease": "hold"},
            {"frame": "24", "value": "detail", "ease": "hold"},
            {"frame": "48", "value": "wide"},
        ])
        previous = ET.fromstring(first).find("animate")
        self.assertEqual(previous.get("fill"), "freeze")
        self.assertEqual(len(previous), 2)
        self.assertEqual(previous[-1].attrib, {"frame": "24", "value": "detail"})
        _, revised = build(30)
        self.assertEqual(revised, original.replace(b'frame="24"', b'frame="30"', 1))

    def test_one_view_has_four_independent_tracks_and_copies_its_inputs(self):
        scene = n.Scene(160, 90, fps=24)
        center = [60, 40]
        camera = scene.camera("roll", center=center)
        keys = [[0, 1], [12, 2.5]]
        camera.center_x.linear([(0, 60), (12, -10)])
        camera.center_y.hold([(0, 40), (12, 50)], fill="freeze")
        zoom = camera.zoom.linear(keys, fill="freeze")
        camera.roll.linear([(0, -90), (12, 360)])
        center.clear()
        keys[-1][1] = 0
        first = scene.freeze()
        saved = first.ncf()
        root = ET.fromstring(saved)
        self.assertIsNone(root.find("animate"))
        view = root.find("camera")
        self.assertEqual((view.get("center-x"), view.get("center-y")), ("60", "40"))
        self.assertEqual(
            [(a.get("attributeName"), a.get("fill"), a[0].get("ease"), a[1].get("value"))
             for a in view.findall("animate")],
            [("center-x", "remove", "linear", "-10"), ("center-y", "freeze", "hold", "50"),
             ("zoom", "freeze", "linear", "2.5"), ("roll", "remove", "linear", "360")],
        )
        zoom.set_key(frame=12, value=3)
        self.assertEqual(scene.freeze().ncf(), saved.replace(b'value="2.5"', b'value="3"'))
        self.assertEqual(first.ncf(), saved)

    def test_invalid_declarations_leave_no_base_or_reserved_name(self):
        scene = n.Scene(160, 90)
        before = scene.freeze()
        for name in ("", "a.b", "a b", "a\n", "é", False, 1):
            with self.subTest(name=name), self.assertRaises((TypeError, ValueError)):
                scene.camera(name)
        for args in ({"center": [1]}, {"center": (1, True)}, {"center": (1, 1e39)},
                     {"roll": float("inf")}, {"roll": "15"}):
            with self.subTest(args=args), self.assertRaises((TypeError, ValueError)):
                scene.camera("wide", **args)
        self.assertEqual(scene.freeze(), before)
        scene.camera("wide")
        valid = scene.freeze()
        with self.assertRaisesRegex(ValueError, "duplicate"):
            scene.camera("wide")
        self.assertEqual(scene.freeze(), valid)

    def test_positive_zoom_is_required_at_declaration_track_creation_and_key_edit(self):
        for value in (0, -1, False, "1", float("nan"), 1e39, 2**-150):
            with self.subTest(value=value):
                scene = n.Scene(160, 90, fps=24)
                blank = scene.freeze()
                with self.assertRaises((TypeError, ValueError)):
                    scene.camera("wide", zoom=value)
                self.assertEqual(scene.freeze(), blank)
                view = scene.camera("wide")
                before = scene.freeze()
                with self.assertRaises((TypeError, ValueError)):
                    view.zoom.linear([(0, 1), (8, value)])
                self.assertEqual(scene.freeze(), before)
                view.zoom.hold([(0, 1), (8, 2)])
                valid = scene.freeze()
                with self.assertRaises((TypeError, ValueError)):
                    view.zoom.set_key(frame=8, value=value)
                with self.assertRaisesRegex(ValueError, "already"):
                    view.zoom.linear([(0, 1), (8, 2)])
                self.assertEqual(scene.freeze(), valid)

    def test_only_local_handles_and_increasing_positive_frame_addresses_can_cut(self):
        scene = n.Scene(160, 90, fps=24)
        wide = scene.camera("wide")
        detail = scene.camera("detail")
        foreign = n.Scene(160, 90, fps=24).camera("detail")
        before = scene.freeze()
        for target in (foreign, "detail", detail.zoom, None):
            with self.subTest(target=target), self.assertRaises((TypeError, ValueError)):
                scene.cut(to=target, at=1)
        for frame in (True, 1.0, Fraction(1), 0, -1, 2**32):
            with self.subTest(frame=frame), self.assertRaises((TypeError, ValueError)):
                scene.cut(to=detail, at=frame)
        self.assertEqual(scene.freeze(), before)
        scene.cut(to=detail, at=2)
        valid = scene.freeze()
        for frame in (1, 2):
            with self.subTest(frame=frame), self.assertRaisesRegex(ValueError, "increasing"):
                scene.cut(to=wide, at=frame)
        self.assertEqual(scene.freeze(), valid)
        scene.cut(to=wide, at=2**32 - 1)
        self.assertIn(b'frame="4294967295" value="wide"', scene.freeze().ncf())
