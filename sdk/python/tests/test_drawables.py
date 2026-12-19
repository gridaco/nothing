"""Editable relationships in the saved document, independent of layout or rendering."""

from fractions import Fraction
from typing import get_args, get_type_hints
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds


def tracks(node):
    return {track.get("attributeName"): track for track in node.findall("animate")}


class AttachmentTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(320, 180, fps=Fraction(24000, 1001))

    def test_revising_the_contour_changes_only_its_points(self):
        route = self.scene.polyline([(2, 0), (2, 10), (12, 10)])
        badge = route.attached(vertex=1.5, orient="auto").circle(at=(0, -4), r=3)
        badge.vertex.linear([(0, 0.25), (12, 2)])
        badge.orient.hold([(0, "auto"), (12, "none")])
        label = route.attached(u=1).group()
        label.u.linear([(0, 1), (12, -0.25)])
        picture = route.attached(along=0.5).sequence("pass.nothing", start=4, duration=24)
        picture.along.linear([(4, 0.5), (seconds(1), 1)])
        before = self.scene.freeze().ncf()
        route.set_points([(42, 0), (42, 10), (52, 10)])
        self.assertEqual(self.scene.freeze().ncf(), before.replace(
            b"2,0 2,10 12,10", b"42,0 42,10 52,10"
        ))
        _, dot, group, placement = ET.fromstring(before)[0]
        self.assertEqual(dot.attrib, {
            "translate-x": "0", "translate-y": "-4", "vertex": "1.5", "orient": "auto",
        })
        self.assertEqual(set(tracks(dot)), {"vertex", "orient"})
        self.assertNotIn("v", group.attrib)
        self.assertEqual(tracks(group)["u"][1].get("value"), "-0.25")
        self.assertEqual(placement.get("along"), "0.5")
        self.assertEqual(placement.get("href"), "pass.nothing")
        self.assertEqual(tracks(placement)["along"][1].get("time"), "1s")

    def test_scene_and_intervening_group_sequence_and_mask_pass_through_the_host(self):
        self.scene.group().locate(along=-1.25, orient="auto")
        path = self.scene.path("M0 0 C10 10 20 20 30 10 Z")
        inline = path.attached(vertex=-0.5).sequence(start=8, duration=20)
        inline.vertex.linear([(8, 0.25), (22, 3)])
        layer = inline.content.group().locate(along=3)
        marker = layer.text("Label", font="Arial", size=11).locate(vertex=2.5)
        marker.vertex.linear([(0, 2), (12, 1)])
        source = inline.mask().circle(at=(0, 0), r=3).locate(vertex=-2)
        source.vertex.linear([(8, 1), (22, -1)])
        tree = ET.fromstring(self.scene.freeze().ncf())
        self.assertEqual(tree[0].get("along"), "-1.25")
        seq = tree.find("shape/sequence")
        self.assertEqual(seq.get("vertex"), "-0.5")
        self.assertEqual(tracks(seq)["vertex"][0].get("frame"), "8")
        self.assertEqual(seq.find("group").get("along"), "3")
        self.assertEqual(seq.find("group/shape").get("vertex"), "2.5")
        self.assertEqual(tracks(seq.find("group/shape"))["vertex"][0].get("frame"), "0")
        self.assertEqual(tracks(seq.find("mask/shape"))["vertex"][0].get("frame"), "8")

    def test_painting_behind_preserves_geometry_style_and_operand_ownership(self):
        label = self.scene.text("A", size=24, font="Arial", fill="red")
        behind = label.attached(v=1, behind=True)
        behind.rect(at=(0, 0), width=1, height=2)
        behind.group()
        label.span("B")
        label.size.linear([(0, 18), (1, 20)])
        label.stroke("white", width=3)
        region = self.scene.boolean("union")
        region.attached(u=0.5, behind=True).circle(at=(0, 0), r=8)
        operand = region.circle(at=(0, 0), r=4)
        region.circle(at=(1, 1), r=4)
        before = self.scene.freeze()
        first, second = ET.fromstring(before.ncf())
        self.assertEqual([c.tag for c in first], ["shape", "group", "text", "fill", "stroke"])
        self.assertEqual(first.find("text/span").text, "B")
        self.assertEqual(set(tracks(first.find("text"))), {"font-size"})
        self.assertIsNone(first.find("stroke/trim"))
        self.assertEqual(len(second.findall("boolean/shape")), 2)
        for fail in (lambda: operand.locate(u=0), lambda: operand.attached(v=1)):
            with self.assertRaisesRegex(ValueError, "operand"):
                fail()
        self.assertEqual(self.scene.freeze(), before)

    def test_incompatible_locators_and_keys_leave_no_partial_edits(self):
        route = self.scene.path("M0 0 L0 10 L10 10")
        compound = self.scene.path("M0 0 L0 10 M10 0 V10")
        compound.attached(u=0).group()
        mark = route.attached(vertex=1).group()
        track = mark.vertex.linear([(0, 0.5), (12, 2)])
        loose = self.scene.group()
        before = self.scene.freeze()
        for fail in (
            lambda: route.attached(u=0, along=1),
            lambda: route.attached(vertex=1, v=0),
            lambda: route.attached(along=1, vertex=1),
            lambda: route.attached(vertex=-0.25),
            lambda: route.attached(along=2),
            lambda: route.attached(u=0, orient="auto"),
            lambda: compound.attached(along=0),
            lambda: mark.locate(u=1),
            lambda: track.set_key(frame=12, value=2.5),
            lambda: mark.along.linear([(0, 0), (12, 1)]),
            lambda: loose.locate(vertex=0),
            lambda: loose.locate(u=float("nan")),
            lambda: loose.v.linear([(0, 0), (12, 1)]),
            lambda: loose.orient.hold([(0, "none"), (12, "auto")]),
        ):
            with self.subTest(line=fail.__code__.co_firstlineno), self.assertRaises(ValueError):
                fail()
            self.assertEqual(self.scene.freeze(), before)

    def test_order_on_a_composited_group_keeps_the_shape_and_sequence_independent(self):
        layer = self.scene.group(name="ink", order=-1)
        layer.order.linear([(0, -1), (8, 1)])
        layer.rect(at=(10, 20), width=10, height=30).transform(order=0.5)
        shot = layer.sequence("plain.nothing", start=0, duration=10, order=1)
        shot.order.hold([(0, 1), (5, -1)])
        open_group = layer.group(opacity=None)
        before = self.scene.freeze()
        node = ET.fromstring(before.ncf())[0]
        self.assertEqual(node.get("id"), "ink")
        self.assertEqual(node.get("order"), "-1")
        self.assertEqual(node.find("shape").get("order"), "0.5")
        self.assertEqual(tracks(node.find("sequence"))["order"][1].get("value"), "-1")
        self.assertNotIn("opacity", node.find("group").attrib)
        for fail in (
            lambda: self.scene.camera("ink"),
            lambda: self.scene.group(name="ink"),
            lambda: layer.group(name="bad name"),
            lambda: self.scene.group(opacity=None, order=0),
            lambda: open_group.order.linear([(0, 0), (12, 1)]),
            lambda: layer.transform(at=(9, 9), order=float("nan")),
        ):
            with self.assertRaises(ValueError):
                fail()
            self.assertEqual(self.scene.freeze(), before)
        open_group.transform(opacity=1, order=0)


class MaskTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(320, 180, fps=24)

    def test_mask_modes_and_handle_type_are_discoverable_at_runtime(self):
        owner = self.scene.group()
        hints = get_type_hints(owner.mask)
        self.assertEqual(get_args(hints["mode"]), ("geometry", "alpha", "luminance"))
        self.assertIs(hints["return"], type(owner.mask()))

    def test_geometry_alpha_and_luminance_share_one_editable_source(self):
        for owner in (
            self.scene.rect(at=(0, 0), width=20, height=40),
            self.scene.group(),
            self.scene.sequence("shot.nothing", start=8, duration=24),
        ):
            mask = owner.mask()
            source = mask.text("F", font="Arial", size=30, fill="red")
            source.locate(u=0.5, v=0.5)
            source.x.linear([(8, 2), (seconds(1), 20)])
            mask.mode.hold([(8, "geometry"), (16, "alpha"), (24, "luminance")])
            owner.backdrop_blur(2)
            mask.mode.set_key(frame=16, value="luminance")
        for item in ET.fromstring(self.scene.freeze().ncf()):
            mask = item.find("mask")
            self.assertEqual(mask.get("type"), "geometry")
            self.assertEqual(tracks(mask)["type"][1].get("value"), "luminance")
            self.assertEqual(mask.find("shape/text").text, "F")
            self.assertEqual(mask.find("shape").get("u"), "0.5")
            self.assertEqual(tracks(mask.find("shape"))["translate-x"][0].get("frame"), "8")
            self.assertEqual(item.find("backdrop-filter/blur").get("sigma"), "2")

    def test_failed_source_and_stale_builders_never_install_a_second_mask(self):
        owner = self.scene.group()
        before = self.scene.freeze()
        mask = owner.mask()
        stale = owner.mask()
        for fail in (
            lambda: mask.line((0, 0), (2, 2)),
            lambda: mask.path("M0 0 H4 V3"),
            lambda: mask.text("", font=" ", size=11),
            lambda: owner.backdrop_blur(2),
        ):
            with self.assertRaises(ValueError):
                fail()
            self.assertEqual(self.scene.freeze(), before)
        mask.circle(at=(0, 0), r=4)
        one = self.scene.freeze()
        for fail in (owner.mask, lambda: mask.circle(at=(0, 0), r=1),
                     lambda: stale.circle(at=(0, 0), r=1)):
            with self.assertRaises(ValueError):
                fail()
            self.assertEqual(self.scene.freeze(), one)

    def test_a_mode_change_and_a_path_revision_check_each_other_in_both_directions(self):
        closed, opened = "M0 0 H4 V3 Z", "M0 0 H4 V3"
        mask = self.scene.group().mask(mode="alpha")
        shape = mask.path(closed, fill="white")
        d = shape.d.hold([(0, closed), (12, opened)])
        mode = mask.mode.hold([(0, "alpha"), (8, "luminance")])
        before = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "geometry mask"):
            mode.set_key(frame=8, value="geometry")
        self.assertEqual(self.scene.freeze(), before)
        d.set_key(frame=12, value=closed)
        mode.set_key(frame=8, value="geometry")
        after = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "mask"):
            d.set_key(frame=12, value=opened)
        self.assertEqual(self.scene.freeze(), after)

    def test_only_the_installed_mask_keeps_its_pending_mode_handles_live(self):
        owner = self.scene.group()
        before = self.scene.freeze()
        first, second = owner.mask(), owner.mask()
        mode = first.mode
        keys = [(0, "geometry"), (8, "alpha")]
        stale = mode.hold(keys)
        live = second.mode.hold(keys)
        with self.assertRaisesRegex(ValueError, "closed"):
            second.line((0, 0), (2, 2))
        live.set_key(frame=8, value="luminance")
        self.assertEqual(self.scene.freeze(), before)

        second.circle(at=(0, 0), r=4)
        installed = self.scene.freeze()
        for edit in (
            lambda: first.circle(at=(0, 0), r=6),
            lambda: stale.set_key(frame=8, value="luminance"),
            lambda: mode.set_key(frame=8, value="luminance"),
            lambda: mode.hold(keys, overlap=True),
            lambda: first.mode.hold(keys, overlap=True),
        ):
            with self.assertRaisesRegex(ValueError, "mask"):
                edit()
            self.assertEqual(self.scene.freeze(), installed)
        live.set_key(frame=8, value="alpha")
        self.assertEqual(self.scene.freeze().ncf(), installed.ncf().replace(
            b'value="luminance"', b'value="alpha"'
        ))
        second.mode.set_key(frame=8, value="luminance")
        self.assertEqual(self.scene.freeze(), installed)
