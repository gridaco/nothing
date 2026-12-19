"""Exercise authored hierarchy and copy without a renderer or font files."""

from fractions import Fraction
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds


class GroupTests(TestCase):
    def test_group_rate_is_exact_and_read_only_even_on_an_unfinished_draft(self):
        for rate in (None, 24, Fraction(48000, 2002)):
            scene = n.Scene(320, 180, fps=rate)
            group = scene.group().group()
            if rate is not None:
                pending = scene.action("unfinished", duration=12)
                with self.assertRaisesRegex(ValueError, "play"):
                    scene.freeze()
                self.assertIsInstance(group.fps, Fraction)
            self.assertEqual(group.fps, rate)
            with self.assertRaises(AttributeError):
                group.fps = Fraction(30)
            self.assertEqual(group.fps, rate)
            if rate is not None:
                pending.play(start=0)
            self.assertEqual(scene.freeze().ncf().count(b"<group "), 2)

    def test_equal_rates_do_not_grant_access_to_other_timelines_or_shapes_in_a_warp(self):
        scene = n.Scene(320, 180, fps=12)
        placement = scene.sequence(start=20, duration=12, source_start=seconds(1, 2))
        inline = placement.content.group()
        warped = scene.warp(width=20, height=20, columns=1, rows=1).group()
        outer = scene.group()
        other = n.Scene(320, 180, fps=12)
        foreign = other.group()
        hop = scene.action("hop", duration=12)
        hop.play(start=20)
        before = scene.freeze(), other.freeze()
        self.assertEqual(placement.source_time(20).frame(fps=inline.fps), 6)
        keys = [(0, 24), (6, 72)]
        for group in (foreign, inline):
            self.assertEqual(group.fps, outer.fps)
            with self.assertRaisesRegex(ValueError, "timeline"):
                hop.linear(group.x, keys)
        self.assertEqual(warped.fps, outer.fps)
        with self.assertRaisesRegex(ValueError, "warp"):
            warped.circle(at=(0, 0), r=2)
        self.assertEqual((scene.freeze(), other.freeze()), before)
        hop.linear(outer.x, keys).set_key(frame=6, value=48)
        self.assertIn(b'frame="6" value="48"', scene.freeze().ncf())

    def test_nested_tracks_and_fixed_copy_survive_one_value_edit(self):
        page = n.Scene(320, 180, fps=24)
        outer = page.group(at=(80, 60), scale=(-1, 2), rotation=15, opacity=0.75)
        inner = outer.group()
        inner.rect(at=(0, 0), width=80, height=12, radius=20, fill="red")
        move = inner.x.linear([(0, 6), (8, 12)], fill="freeze")
        inner.y.hold([(2, -3), (8, 12), (15, 6)])

        line = page.text(
            "  ",
            at=(160, 150),
            font="Arial",
            size=24,
            weight=700,
            anchor="middle",
            fill="white",
        )
        left = line.span("안녕 <&>", fill="red")
        line.span(" ", fill="white")
        right = line.span("世界\t  ", fill="red")
        left.fill.hold([(0, "#FF000000"), (5, "red")], fill="freeze")
        right.fill.linear([(0, "white"), (5, "red")])
        first = page.freeze()
        saved = first.ncf()
        root = ET.fromstring(saved)
        self.assertEqual([child.tag for child in root], ["group", "shape"])
        self.assertEqual(
            root[0].attrib,
            {
                "translate-x": "80",
                "translate-y": "60",
                "scale-x": "-1",
                "scale-y": "2",
                "rotate": "15",
                "opacity": "0.75",
            },
        )
        group = root.find("group/group")
        self.assertEqual(group.find("shape/rect").get("corner-radius"), "20")
        x, y = group.findall("animate")
        self.assertEqual(x.attrib, {"attributeName": "translate-x", "fill": "freeze"})
        self.assertEqual(y.attrib, {"attributeName": "translate-y", "fill": "remove"})
        self.assertEqual([k.get("ease") for k in x], ["linear", None])
        self.assertEqual([k.get("ease") for k in y], ["hold", "hold", None])

        text = root.find("shape/text")
        self.assertEqual(text.get("text-anchor"), "middle")
        self.assertEqual(text.get("font-weight"), "700")
        self.assertEqual("".join(text.itertext()), "  안녕 <&> 世界\t  ")
        self.assertEqual([s.text for s in text], ["안녕 <&>", " ", "世界\t  "])
        tracks = text.findall("span/fill/paint/solid/animate")
        self.assertEqual([t.get("attributeName") for t in tracks], ["color", "color"])
        self.assertEqual([t.get("fill") for t in tracks], ["freeze", "remove"])
        self.assertEqual([t[0].get("ease") for t in tracks], ["hold", "linear"])
        self.assertEqual(tracks[0][0].get("value"), "#FF000000")
        self.assertIn(b"\n  <group", saved)

        # Both axes end a segment at (8, 12). Only the first axis changes.
        move.set_key(frame=8, value=24)
        moved = saved.replace(b'value="12"', b'value="24"', 1)
        self.assertEqual(page.freeze().ncf(), moved)
        left.fill.set_key(frame=5, value="#F0A080FF")
        self.assertEqual(
            page.freeze().ncf(),
            moved.replace(b'value="#FF0000FF"', b'value="#F0A080FF"', 1),
        )
        self.assertEqual(first.ncf(), saved)

    def test_group_defaults_and_independent_axes_use_the_scene_clock(self):
        page = n.Scene(40, 30, fps=25)
        group = page.group()
        group.circle(at=(1, 2), r=1, fill="white")
        bar = group.rect(at=(0, 0), height=1, width=2, fill="red")
        bar.width.hold([(0, 2), (5, 8)])
        zoom = [[0, 1], [9, -2]]
        group.scale_x.linear(zoom)
        group.scale_y.linear(zoom)
        group.rotation.hold([(0, 0), (4, 360)])
        group.opacity.linear([(0, 0), (7, 1)])
        zoom.clear()
        group.scale_y.set_key(frame=9, value=0)
        node = ET.fromstring(page.freeze().ncf()).find("group")
        self.assertEqual(
            node.attrib,
            {
                "translate-x": "0",
                "translate-y": "0",
                "scale-x": "1",
                "scale-y": "1",
                "rotate": "0",
                "opacity": "1",
            },
        )
        self.assertEqual(node.find("shape/circle").get("r"), "1")
        self.assertEqual(node.find("shape/rect/animate/key").get("ease"), "hold")
        self.assertEqual(
            {
                a.get("attributeName"): a[-1].get("value")
                for a in node.findall("animate")
            },
            {"scale-x": "-2", "scale-y": "0", "rotate": "360", "opacity": "1"},
        )

    def test_plain_text_preserves_escaped_copy_and_one_family_name(self):
        page = n.Scene(80, 40)
        family = 'Alpha & "Beta" <Test>'
        copy = '  </text><group/> & "copy" ]]>  '
        page.group().text(copy, at=(-2, 30), font=family, size=10.5, fill="red")
        shape = ET.fromstring(page.freeze().ncf()).find("group/shape")
        text = shape.find("text")
        self.assertEqual(
            text.attrib,
            {
                "x": "-2",
                "y": "30",
                "font-family": family,
                "font-size": "10.5",
                "font-weight": "400",
                "text-anchor": "start",
            },
        )
        self.assertEqual(text.text, copy)
        self.assertEqual(len(text), 0)
        self.assertEqual(shape.find("fill/paint/solid").get("color"), "#FF0000FF")

    def test_invalid_children_are_never_attached(self):
        page = n.Scene(80, 40)
        group = page.group()
        options = {"at": (0, 0), "font": "Arial", "size": 12, "fill": "white"}
        line = group.text("", **options)
        before = page.freeze()
        for args in (
            {"at": (1,)},
            {"scale": 2},
            {"rotation": float("inf")},
            {"opacity": -0.1},
            {"opacity": 1.1},
            {"opacity": True},
        ):
            with self.subTest(args=args), self.assertRaises((TypeError, ValueError)):
                group.group(**args)
        for args in (
            {"weight": 0},
            {"weight": 1001},
            {"weight": True},
            {"size": 0},
            {"font": " "},
            {"font": "X\x00Y"},
            {"anchor": "center"},
            {"fill": "x"},
        ):
            with self.subTest(args=args), self.assertRaises((TypeError, ValueError)):
                group.text("test", **(options | args))
        for bad in ("\0", "\x0b", "\x0c", "\x1f", "\ud800", "\uffff", b""):
            with self.subTest(copy=bad):
                with self.assertRaises((TypeError, ValueError)):
                    group.text(bad, **options)
                with self.assertRaises((TypeError, ValueError)):
                    line.span(bad, fill="white")
        with self.assertRaises(ValueError):
            line.span("text", fill="#xyz")
        with self.assertRaises(ValueError):
            group.rect(at=(0, 0), height=1, width=2, radius=-1, fill="white")
        with self.assertRaises(ValueError):
            group.x.hold([(0, 1), (2, 0)])
        self.assertEqual(page.freeze(), before)

    def test_failed_track_and_key_edits_leave_both_owners_unchanged(self):
        page = n.Scene(80, 40, fps=24)
        group = page.group()
        line = group.text("", at=(0, 0), font="Arial", size=12, fill="white")
        span = line.span("Go", fill="red")
        before = page.freeze()
        with self.assertRaises(ValueError):
            group.opacity.hold([(0, 0), (2, 1.1)])
        with self.assertRaises(ValueError):
            span.fill.linear([(0, "red"), (2, "#fff")])
        with self.assertRaises(ValueError):
            span.fill.set_key(frame=2, value="white")
        self.assertEqual(page.freeze(), before)

        group.opacity.hold([(0, 0), (2, 1)])
        span.fill.hold([(0, "red"), (2, "white")])
        valid = page.freeze()
        with self.assertRaises(ValueError):
            group.opacity.linear([(0, 0), (3, 1)])
        with self.assertRaises(ValueError):
            group.opacity.set_key(frame=2, value=-1)
        with self.assertRaises(ValueError):
            group.rotation.set_key(frame=2, value=20)
        with self.assertRaises(ValueError):
            span.fill.set_key(frame=2, value="#fff")
        self.assertEqual(page.freeze(), valid)
