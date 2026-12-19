"""Author and revise controls, corrective weights and linked drawings without a reader."""

from typing import get_type_hints
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds


class MorphTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(240, 120, fps=24)
        self.face = self.scene.group()
        self.turn = self.face.morph("turn", min=-1, max=1)
        self.eye = self.face.ellipse(at=(80, 44), rx=9, ry=6, fill="white")

    def test_authoring_signatures_resolve_from_the_installed_package(self):
        self.assertIs(get_type_hints(self.eye.x.target)["morph"], type(self.turn))
        self.assertIs(get_type_hints(self.turn.drive_angle)["end"], type(self.face))
        self.assertIs(get_type_hints(self.turn.input)["return"], type(self.turn.input(x=1)))
        self.assertIn("parts", get_type_hints(self.face.pose))

    def test_one_property_of_one_stop_changes_independently_of_the_keys(self):
        blink = self.face.morph("blink")
        self.turn.weight.linear([(0, 0), (24, 1)], fill="freeze")
        blink.weight.linear([(15, 0), (18, 1), (21, 0)])
        self.eye.x.target(self.turn, 124)
        self.eye.y.target(self.turn, 40, at=1.0)
        middle = self.eye.x.target(self.turn, 96, at=.5)
        self.eye.y.target(self.turn, 43, at=.5)
        self.eye.ry.target(self.turn, 4)
        self.eye.ry.target(blink, 0)
        first = self.scene.freeze()
        before = first.ncf()
        root = ET.fromstring(before)
        self.assertEqual([stop.attrib for stop in root.findall("group/shape/morph-target")], [
            {"morph": "turn", "at": "1", "translate-x": "124", "translate-y": "40"},
            {"morph": "turn", "at": "0.5", "translate-x": "96", "translate-y": "43"},
        ])
        self.assertEqual([target.get("morph") for target in root.findall(".//ellipse/morph-target")],
                         ["turn", "blink"])
        middle.set(101)
        updated = before.replace(b'translate-x="96"', b'translate-x="101"')
        self.assertEqual(self.scene.freeze().ncf(), updated)
        self.turn.set_weight(.25)
        self.turn.weight.set_key(frame=24, value=2)
        self.eye.transform(at=(82, 44))
        revised = ET.fromstring(self.scene.freeze().ncf())
        self.assertEqual(revised.find("group/morph").get("weight"), "0.25")
        self.assertEqual(revised.find(".//key[@frame='24']").get("value"), "2")
        self.assertEqual(revised.find("group/shape").get("translate-x"), "82")
        self.assertEqual(revised.find(".//morph-target[@at='0.5']").get("translate-x"), "101")
        self.assertEqual(first.ncf(), before)

    def test_range_applies_to_explicit_bases_and_names_are_document_wide(self):
        self.face.morph("positive", min=2, max=3)
        self.scene.action("turn", duration=8).play(start=0)
        before = self.scene.freeze()
        for invalid in ({"min": -1}, {"max": 1}, {"min": 2, "max": 2},
                        {"min": 1, "max": 0}, {"min": 0, "max": 1, "weight": 2},
                        {"min": -1, "max": float("inf")}, {"weight": True}):
            with self.assertRaises((ValueError, TypeError)):
                self.face.morph("bad", **invalid)
        with self.assertRaisesRegex(ValueError, "base weight"):
            self.turn.set_weight(-2)
        for declare in (self.face.morph, self.scene.camera,
                        lambda name: self.scene.group(name=name)):
            with self.assertRaisesRegex(ValueError, "duplicate"):
                declare(self.turn.name)
        self.assertEqual(self.scene.freeze(), before)

    def test_stops_and_tracks_exclude_each_other_even_for_overlap_and_actions(self):
        action = self.scene.action("look", duration=8)
        action.play(start=0)
        keys = [(0, 0), (8, 1)]
        action.linear(self.eye.y, keys)
        held = action.hold(self.turn.weight, keys)
        held.set_key(frame=8, value=.5)
        self.eye.x.target(self.turn, 120)
        before = self.scene.freeze()
        self.assertEqual(ET.fromstring(before.ncf()).find("group/morph/animate").get("action"),
                         "look")
        for at in (-.5, 0, 1.01, True, float("nan"), float("inf"), 1):
            with self.assertRaises((TypeError, ValueError)):
                self.eye.x.target(self.turn, 100, at=at)
        with self.assertRaisesRegex(ValueError, "at 1"):
            self.eye.rx.target(self.turn, 1, at=.5)
        with self.assertRaisesRegex(ValueError, "track"):
            self.eye.y.target(self.turn, 2)
        with self.assertRaisesRegex(ValueError, "target"):
            self.eye.x.hold(keys, overlap=True)
        with self.assertRaisesRegex(ValueError, "target"):
            action.linear(self.eye.x, keys, overlap=True)
        self.assertEqual(self.scene.freeze(), before)

    def test_eligible_properties_keep_their_own_base_and_value_rules(self):
        box = self.face.rect(at=(0, 0), width=30, height=40)
        line = self.face.text("one ", at=(0, 30), font="Arial", size=18)
        span = line.span("two")
        line.append(" three")
        line.size.target(self.turn, 20)
        stop = self.eye.opacity.target(self.turn, .25)
        box.radius.target(self.turn, 4)
        before = self.scene.freeze()
        for prop in (box.top_left_radius, line.line_height, span.size, self.eye.u):
            with self.assertRaisesRegex(ValueError, "base"):
                prop.target(self.turn, 1)
        with self.assertRaisesRegex(ValueError, "opacity.*turn"):
            stop.set(2)
        with self.assertRaisesRegex(ValueError, "width"):
            box.width.target(self.turn, -1)
        for prop in (line.value, line.weight, self.eye.paints[0].color,
                     self.scene.background, self.turn.weight):
            self.assertFalse(hasattr(prop, "target"))
        self.assertEqual(self.scene.freeze(), before)
        self.assertEqual("".join(ET.fromstring(before.ncf()).find(".//text").itertext()),
                         "one two three")

    def test_path_and_point_targets_interpolate_from_the_base_even_on_revision(self):
        path = self.face.path("M0 0 2 3 A4 4 0 0 1 8 3Z")
        stroke = self.face.polyline([(0, 0), (3, 4)])
        end = path.d.target(self.turn, "M0 0 L3 3 A5 5 0 0 1 9 3z")
        bend = stroke.points.target(self.turn, [(0, 0), (1, 8)])
        before = self.scene.freeze()
        for invalid in ("M0 0L1 1Z", "M0 0 l2 3 A4 4 0 0 1 8 3Z", "M0 0 2 3 A4 4 0 1 1 8 3Z"):
            with self.assertRaisesRegex(ValueError, "target"):
                end.set(invalid)
            with self.assertRaisesRegex(ValueError, "target"):
                path.d.target(self.turn, invalid, at=.5)
        with self.assertRaisesRegex(ValueError, "points"):
            bend.set([(0, 0), (1, 1), (3, 4)])
        self.assertEqual(self.scene.freeze(), before)

    def test_reach_stops_at_content_but_keeps_placement_mask_and_filter(self):
        placement = self.face.sequence(start=0, duration=24)
        inner = placement.content.group()
        local = inner.morph("local")
        inner.rotation.target(local, 90)
        self.face.x.target(self.turn, 1)
        placement.x.target(self.turn, 9)
        placement.blur(1).sigma.target(self.turn, 2)
        mask = placement.mask().circle(at=(0, 0), r=10)
        mask.r.target(self.turn, 12)
        other = n.Scene(40, 40).group().morph("turn")
        sibling = self.scene.group().morph("sibling")
        look = self.scene.action("look", duration=8)
        look.play(start=0)
        before = self.scene.freeze()
        for prop, control in ((inner.x, self.turn), (placement.x, local), (self.eye.u, sibling),
                              (self.eye.x, other), (mask.r, local)):
            with self.assertRaisesRegex(ValueError, "enclosing group"):
                prop.target(control, 2)
        with self.assertRaisesRegex(ValueError, "timeline"):
            look.hold(local.weight, [(0, 0), (8, 1)])
        with self.assertRaisesRegex(ValueError, "enclosing group"):
            local.drive_weight(self.turn, [(0, 0), (1, 1)])
        self.assertEqual(self.scene.freeze(), before)

    def test_correctives_take_curves_and_repeated_inputs(self):
        upper = self.face.group(name="upper")
        lower = upper.group(name="lower")
        helper = self.face.group(name="helper")
        bend = self.face.morph("bend")
        bend.drive_angle(upper, lower, [(-90, 0), (0, .2), (90, 1)])
        lift = self.face.morph("lift")
        lift.drive_weight(self.turn, [(-2, 1), (2, -1)])
        squint = self.face.morph("squint")
        squint.combine([lift, lift], by="product")
        both = self.face.morph("both")
        both.combine([squint, bend], by="min")
        helper.rotation.target(both, 30)
        upper.opacity.target(bend, .75)
        self.eye.ry.target(squint, 2)
        root = ET.fromstring(self.scene.freeze().ncf())
        self.assertEqual([drive.attrib for drive in root.iter("drive")], [
            {"from": "upper", "to": "lower", "angle": "-90 0 90", "weight": "0 0.2 1"},
            {"morph": "turn", "weight-at": "-2 2", "weight": "1 -1"},
        ])
        self.assertEqual([node.attrib for node in root.iter("combine")], [
            {"morphs": "lift lift", "by": "product"},
            {"morphs": "squint bend", "by": "min"},
        ])
        before = self.scene.freeze()
        for prop in (upper.rotation, self.face.x, self.eye.x):
            with self.assertRaises(ValueError):
                prop.target(both, 2)
        self.assertEqual(self.scene.freeze(), before)

    def test_failed_writers_and_cycles_leave_no_partial_expression(self):
        one, two, three = (self.face.morph(name) for name in ("one", "two", "three"))
        held = one.weight
        one.drive_weight(two, [(0, 0), (1, 1)])
        two.combine([three, self.turn], by="min")
        keyed = self.face.morph("keyed")
        keyed.weight.hold([(0, 0), (2, 1)])
        explicit = self.face.morph("explicit", weight=0)
        invalid = self.face.morph("invalid")
        self.eye.x.target(invalid, 1)
        before = self.scene.freeze()
        for source in (one, three):
            with self.assertRaisesRegex(ValueError, "cycle"):
                three.drive_weight(source, [(0, 1), (1, 0)])
        for morph in (self.turn, keyed, explicit, invalid, one):
            with self.assertRaises(ValueError):
                morph.combine([three, three], by="product")
        with self.assertRaisesRegex(ValueError, "drive"):
            held.linear([(0, 0), (1, 1)])
        with self.assertRaisesRegex(ValueError, "drive"):
            one.set_weight(0)
        self.assertEqual(self.scene.freeze(), before)
        three.set_weight(.25)

    def test_invalid_angle_source_and_late_reader_are_refused_before_commit(self):
        a = self.face.group(name="a")
        b = a.group(name="b")
        factor = self.face.morph("factor")
        candidate = self.face.morph("candidate")
        anonymous = self.face.group()
        placed = self.face.group(name="placed").locate(u=1)
        before = self.scene.freeze()
        for group in (anonymous, placed, n.Scene(30, 10).group(name="a")):
            with self.assertRaises(ValueError):
                candidate.drive_angle(group, b, [(0, 0), (45, 1)])
        for curve in ([(-181, 0), (0, 1)], [(0, 0), (181, 1)], [(0, 1)], [(0, 1), (0, 2)],
                      [(1, 1), (0, 1)], [(0, 1), (1, float("inf"))]):
            with self.assertRaises(ValueError):
                candidate.drive_angle(a, b, curve)
        self.assertEqual(self.scene.freeze(), before)
        factor.drive_weight(self.turn, [(0, 0), (1, 1)])
        a.x.target(factor, 8)
        before = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "read"):
            candidate.drive_angle(b, b, [(0, 0), (45, 1)])
        self.assertEqual(self.scene.freeze(), before)

    def test_linked_pose_revisions_preserve_exclusivity_and_order(self):
        arm = self.face.group(name="arm", opacity=None)
        sleeve = self.scene.group(name="sleeve")
        bent = self.face.group(name="bent")
        alt = self.face.group(name="alt")
        choice = self.face.morph("choice")
        pose = self.face.pose(choice, parts=[(arm, sleeve), bent], fade=seconds(1, 4))
        arm.order.target(self.turn, 2)
        before = self.scene.freeze()
        self.assertEqual(ET.fromstring(before.ncf()).find("group/pose").attrib,
                         {"morph": "choice", "parts": "arm,sleeve bent", "fade": "1/4s"})
        for parts in ([arm], [arm, ()], [arm, (arm, bent)], [bent, sleeve],
                      [arm, n.Scene(32, 32).group(name="foreign")]):
            with self.assertRaises(ValueError):
                pose.set_parts(parts)
        with self.assertRaisesRegex(ValueError, "pose"):
            self.face.pose(self.turn, parts=[sleeve, alt])
        with self.assertRaisesRegex(ValueError, "pose"):
            choice.combine([self.turn, self.turn], by="min")
        with self.assertRaises(ValueError):
            pose.set_fade(-1)
        self.assertEqual(self.scene.freeze(), before)
        pose.set_parts([arm, (bent, sleeve)])
        pose.set_fade(0)
        self.assertEqual(ET.fromstring(self.scene.freeze().ncf()).find("group/pose").attrib,
                         {"morph": "choice", "parts": "arm bent,sleeve", "fade": "0f"})

    def test_pose_fades_in_frames_need_a_clock_even_after_creation(self):
        still = n.Scene(30, 30)
        group = still.group()
        control = group.morph("show")
        parts = [group.group(name="a"), group.group(name="b")]
        with self.assertRaisesRegex(ValueError, "fps"):
            group.pose(control, parts=parts, fade=1)
        pose = group.pose(control, parts=parts, fade=seconds(1, 4))
        before = still.freeze()
        with self.assertRaisesRegex(ValueError, "fps"):
            pose.set_fade(0)
        self.assertEqual(still.freeze(), before)
