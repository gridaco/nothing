"""Public authoring calls preserve live group relationships and independent keys."""

from fractions import Fraction
from typing import get_args, get_type_hints
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds


class ConstraintTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(240, 180, fps=24)
        self.rig = self.scene.group()
        self.upper = self.rig.group(name="upper", at=(72, 80))
        self.lower = self.upper.group(name="lower", at=(56, 0))
        self.dot = self.scene.group(name="goal", at=(176, 80))
        self.bones = [self.upper, self.lower]

    def ik(self):
        return self.rig.ik(self.bones, target=self.dot, tip=(48, 0), bend="cw")

    def test_live_group_and_morph_annotations_are_discoverable(self):
        for method in (self.scene.ik, self.rig.aim, self.rig.follow):
            self.assertIs(get_type_hints(method)["target"], type(self.dot))
        self.assertEqual(get_args(get_type_hints(self.scene.spring)["bones"]), (type(self.dot),))
        morph = self.rig.morph("turn")
        hints = get_type_hints(self.rig.morph_spring)
        self.assertEqual(get_args(hints["morphs"]), (type(morph),))
        self.assertEqual(get_args(hints["inputs"]), (type(morph.input()),))

    def test_one_target_key_moves_without_rewriting_the_hand_eyes_or_pendant(self):
        arm = self.ik()
        eye = self.rig.group().aim(self.dot)
        tag = self.rig.group().follow(self.dot, axis="x", mix=0.5)
        self.assertIsNone(self.rig.name)
        self.assertEqual(self.dot.name, "goal")
        x = self.dot.x.linear([(0, 176), (18, 122)], fill="freeze")
        self.dot.y.linear([(0, 80), (18, 40)])
        arm.mix.linear([(0, 0), (6, 1)], fill="freeze")
        eye.mix.hold([(0, 1), (18, 0)])
        grab = self.scene.action("grab", duration=12)
        take = grab.linear(tag.mix, [(0, 0), (12, 1)])
        grab.play(start=6)
        pendant = self.lower.group(name="charm")
        self.lower.spring([pendant], frequency=2, damping=0.2, reach=18)
        first = self.scene.freeze()
        before = first.ncf()
        root = ET.fromstring(before)
        self.assertEqual(root.find("group/ik").attrib, {
            "bones": "upper lower", "target": "goal", "tip-x": "48",
            "tip-y": "0", "bend": "cw", "mix": "1",
        })
        self.assertEqual(root.find(".//aim").attrib, {"target": "goal", "mix": "1"})
        self.assertEqual(root.find(".//follow").attrib,
                         {"target": "goal", "axis": "x", "mix": "0.5"})
        self.assertEqual(root.find(".//follow/animate").get("action"), "grab")
        self.assertEqual(root.find(".//spring").get("bones"), "charm")
        x.set_key(frame=18, value=140)
        moved = before.replace(b'value="122"', b'value="140"')
        self.assertNotEqual(moved, before)
        self.assertEqual(self.scene.freeze().ncf(), moved)
        tag.set_mix(0.75)
        take.set_key(frame=12, value=0.8)
        self.assertEqual(self.scene.freeze().ncf(), moved.replace(b'mix="0.5"', b'mix="0.75"')
                         .replace(b'frame="12" value="1"', b'frame="12" value="0.8"'))
        self.assertEqual(first.ncf(), before)

    def test_mix_keeps_its_range_on_every_write_even_at_zero_influence(self):
        hand = self.ik()
        eye = self.rig.group()
        before = self.scene.freeze()
        for bad in (-1, 1.1, float("nan"), True):
            for edit in (lambda: hand.set_mix(bad), lambda: eye.aim(self.dot, mix=bad),
                         lambda: hand.mix.linear([(0, 1), (1, bad)])):
                with self.assertRaises((TypeError, ValueError)):
                    edit()
        self.assertEqual(self.scene.freeze(), before)
        control = eye.follow(self.dot, mix=0)
        track = control.mix.hold([(0, 0), (2, 1)])
        saved = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "mix"):
            track.set_key(frame=2, value=2)
        self.assertEqual(self.scene.freeze(), saved)
        self.assertEqual(ET.fromstring(saved.ncf()).find(".//follow").get("axis"), "xy")

    def test_rejected_chain_has_no_partial_setup_or_claim_on_the_bones(self):
        child = self.lower.group(name="finger")
        before = self.scene.freeze()
        valid = dict(bones=self.bones, target=self.dot, tip=(48, 0), bend="cw")
        for change in (
            dict(bones=[]), dict(bones=[self.upper]), dict(bones=[self.upper, child]),
            dict(bones=[self.dot, self.lower]), dict(target=child), dict(target=self.upper),
            dict(tip=(0, 0)), dict(tip=(0, float("inf"))), dict(mix=-0.1), dict(bend="left"),
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.rig.ik(**(valid | change))
        with self.assertRaisesRegex(ValueError, "direct child"):
            self.scene.ik(**valid)
        self.assertEqual(self.scene.freeze(), before)
        self.ik()
        after = self.scene.freeze()
        for change in (
            lambda: self.ik(), lambda: self.upper.transform(skew_x=1),
            lambda: self.upper.transform(scale=(1, 2)), lambda: self.rig.transform(scale=(0, 1)),
            lambda: self.lower.transform(at=(0, 0)), lambda: self.lower.transform(pivot=(48, 0)),
            lambda: self.lower.transform(scale=(0, 1)), lambda: self.rig.locate(u=0),
            lambda: self.rig.spring(self.bones, frequency=2, damping=0.2, reach=40),
        ):
            with self.assertRaises(ValueError):
                change()
        self.assertEqual(self.scene.freeze(), after)
        self.upper.transform(scale=(-1, -1))
        self.lower.transform(scale=(1, 0), skew_x=10)

    def test_forward_reads_are_rejected_and_outer_chain_precedes_nested_chain(self):
        a = self.lower.group(name="a")
        b = a.group(name="b", at=(3, 0))
        self.lower.ik([a, b], tip=(4, 0), target=self.dot, bend="ccw")
        self.ik()
        root = ET.fromstring(self.scene.freeze().ncf())
        self.assertEqual([ik.get("bones") for ik in root.iter("ik")], ["upper lower", "a b"])
        c = self.scene.group(name="c")
        d = c.group(name="d", at=(4, 0))
        before = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "later chain"):
            self.scene.ik([c, d], tip=(2, 0), target=b, bend="cw")
        self.assertEqual(self.scene.freeze(), before)

    def test_new_readers_cannot_repurpose_a_group_moved_by_a_corrective(self):
        control = self.rig.morph("turn")
        driven = self.rig.morph("swing")
        driven.drive_weight(control, [(0, 0), (1, 1)])
        self.rig.rotation.target(driven, 90)
        saved = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "corrective"):
            self.ik()
        with self.assertRaisesRegex(ValueError, "corrective"):
            self.rig.spring(self.bones, frequency=2, damping=0.2, reach=40)
        self.assertEqual(self.scene.freeze(), saved)

    def test_later_ik_cannot_move_an_earlier_goal_even_through_an_unnamed_group(self):
        arm = self.rig.group(name="arm")
        wrist = arm.group(name="wrist", at=(8, 0))
        joint = wrist.group().group(name="joint")
        self.rig.ik(self.bones, target=joint, tip=(10, 0), bend="cw")
        saved = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "later chain"):
            self.rig.ik([arm, wrist], target=self.lower, tip=(4, 0), bend="ccw")
        self.assertEqual(self.scene.freeze(), saved)

    def test_inline_contents_own_their_ik_springs_and_mixes(self):
        clip = self.scene.sequence(start=0, duration=36).locate(u=0)
        content = clip.content
        a = content.group(name="a")
        b = a.group(name="b", pivot=(8, 0))
        goal = content.group(name="other")
        bob = content.group(name="bob")
        child = content.group()
        action = self.scene.action("swing", duration=4)
        action.play(start=0)
        arm = content.ik([a, b], tip=(16, 0), target=goal, bend="ccw")
        content.spring([bob], frequency=2, damping=0.3, reach=10)
        aim = child.aim(goal)
        before = self.scene.freeze()
        for change in (
            lambda: action.linear(arm.mix, [(0, 0), (4, 1)]),
            lambda: action.hold(aim.mix, [(0, 0), (4, 1)]),
            lambda: self.rig.follow(goal),
            lambda: content.spring([self.dot], frequency=2, damping=0.2, reach=10),
            lambda: self.rig.ik(self.bones, tip=(48, 0), target=goal, bend="cw"),
        ):
            with self.assertRaises(ValueError):
                change()
        self.assertEqual(self.scene.freeze(), before)
        arm.mix.linear([(0, 0), (4, 1)])
        root = ET.fromstring(self.scene.freeze().ncf())
        self.assertEqual(root.find("sequence/ik/animate").get("attributeName"), "mix")
        self.assertEqual(root.find("sequence/spring").get("bones"), "bob")

    def test_helpers_reject_cycles_and_dependencies_in_either_edit_order(self):
        self.lower.aim(self.dot, mix=0)
        drive = self.rig.morph("bend")
        before = self.scene.freeze()
        for change in (
            lambda: self.lower.follow(self.dot), lambda: self.dot.follow(self.lower),
            lambda: self.upper.aim(self.dot), lambda: self.rig.follow(self.lower),
            lambda: self.upper.locate(u=1), lambda: self.dot.locate(v=1),
            lambda: self.dot.aim(self.upper), lambda: self.ik(),
            lambda: drive.drive_angle(self.lower, self.upper, [(0, 0), (90, 1)]),
            lambda: self.upper.spring([self.lower], frequency=2, damping=0.3, reach=10),
        ):
            with self.assertRaises(ValueError):
                change()
        self.assertEqual(self.scene.freeze(), before)
        drive.drive_angle(self.dot, self.upper, [(0, 0), (90, 1)])
        with self.assertRaisesRegex(ValueError, "read"):
            self.rig.aim(self.dot)

    def test_helpers_require_ordinary_groups_and_real_named_targets(self):
        eye = self.rig.group()
        located = self.scene.group().locate(v=0).group(name="pin")
        attached = self.scene.circle(at=(0, 0), r=6).attached().group(name="inside")
        warped = self.scene.warp(width=10, height=10, columns=1, rows=1).group(name="grid")
        foreign = n.Scene(16, 16).group(name="goal")
        before = self.scene.freeze()
        for target in (self.rig, located, attached, warped, foreign, "goal"):
            with self.assertRaises((TypeError, ValueError)):
                eye.aim(target)
        for receiver in (attached, located, warped):
            with self.assertRaises(ValueError):
                receiver.follow(self.dot)
        with self.assertRaisesRegex(ValueError, "axis"):
            eye.follow(self.dot, axis="z")
        self.assertEqual(self.scene.freeze(), before)
        # A warp excludes helpers but permits group maps for IK and springs.
        warped.spring([warped.group(name="link")], frequency=2, damping=0.2, reach=8)


class SpringTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(160, 120, fps=Fraction(30000, 1001))
        self.rig = self.scene.group()
        self.a = self.scene.group(name="a")
        self.b = self.a.group(name="b", at=(0, 20))
        self.settings = dict(frequency=2, damping=0.2, reach=40)

    def test_chain_preserves_per_link_units_and_exact_reset_addresses(self):
        hz = [31, 38]
        resets = [0, seconds(1, 2), 15, seconds(1001, 1000)]
        self.scene.spring([self.a, self.b], frequency=hz, damping=(1, 0.3),
                          reach=40, scale=[-1, 0], resets=resets)
        hz.clear()
        resets.clear()
        spring = ET.fromstring(self.scene.freeze().ncf()).find("spring")
        self.assertEqual(spring.attrib, {
            "bones": "a b", "frequency": "31 38", "damping": "1 0.3",
            "reach": "40", "scale": "-1 0", "resets": "0f 1/2s 15f 1001/1000s",
        })
        with self.assertRaisesRegex(ValueError, "already"):
            self.a.spring([self.b], **self.settings)

    def test_bad_link_and_reset_edits_leave_all_owners_available(self):
        before = self.scene.freeze()
        for change in (
            dict(frequency=0), dict(damping=-1), dict(reach=0), dict(scale=float("inf")),
            dict(frequency=40), dict(damping=(1, 1), frequency=(31, 32)), dict(scale=[]),
            dict(reach=[1, 2, 3]), dict(resets=[]), dict(resets=[15, seconds(1001, 2000)]),
            dict(resets=[15, seconds(1, 2)]), dict(resets=[False]),
        ):
            with self.subTest(change=change), self.assertRaises((TypeError, ValueError)):
                self.scene.spring([self.a, self.b], **(self.settings | change))
        for bones in ([], [self.a, self.a], [self.b, self.a]):
            with self.assertRaises(ValueError):
                self.scene.spring(bones, **self.settings)
        self.assertEqual(self.scene.freeze(), before)
        goal = self.scene.group(name="c")
        self.scene.spring([self.a], **self.settings)
        with self.assertRaisesRegex(ValueError, "already"):
            self.scene.ik([self.a, self.b], tip=(0, 1), target=goal, bend="cw")

    def test_morph_outputs_keep_their_bounds_and_accept_only_keyed_inputs(self):
        turn = self.rig.morph("turn", min=-1, max=1)
        tilt = self.rig.morph("tilt")
        sway = self.rig.morph("sway", min=-2, max=2)
        tip = self.rig.morph("tip")
        child = self.rig.group()
        self.rig.morph("gain").drive_weight(sway, [(0, 0), (1, 1)])
        child.morph_spring(
            [sway, tip], inputs=[turn.input(x=64), tilt.input(y=3, angle=-20)],
            frequency=(1.4, 2.2), damping=0.26, reach=(70, 60), scale=0.08, resets=[12],
        )
        saved = self.scene.freeze()
        spring = ET.fromstring(saved.ncf()).find("group/group/spring")
        self.assertEqual(spring.attrib, {
            "morphs": "sway tip", "frequency": "1.4 2.2", "damping": "0.26",
            "reach": "70 60", "scale": "0.08", "resets": "12f",
        })
        self.assertEqual([source.attrib for source in spring], [
            {"morph": "turn", "x": "64", "y": "0", "angle": "0"},
            {"morph": "tilt", "x": "0", "y": "3", "angle": "-20"},
        ])
        for change in (
            lambda: tilt.drive_weight(sway, [(0, 0), (1, 1)]),
            lambda: sway.set_weight(0), lambda: tip.weight.hold([(0, 0), (12, 1)]),
            lambda: self.rig.morph_spring([sway], inputs=[turn.input()], **self.settings),
            lambda: self.rig.morph_spring([tilt], inputs=[turn.input()], **self.settings),
        ):
            with self.assertRaises(ValueError):
                change()
        self.assertEqual(self.scene.freeze(), saved)

    def test_morph_spring_refusals_preserve_existing_tracks_and_sources(self):
        x = self.rig.morph("x")
        x.weight.linear([(0, 0), (12, 1)])
        y = self.rig.morph("y", weight=0)
        driven = self.rig.morph("driven")
        driven.combine([x, y], by="min")
        z = self.rig.morph("z")
        other = self.scene.sequence(start=0, duration=1).content.group().morph("other")
        saved = self.scene.freeze()
        for outputs, sources in (
            ([], [x.input()]), ([x], [y.input()]), ([y], [x.input()]),
            ([z, z], [x.input()]), ([z], []), ([z], [z.input()]), ([z], [x]),
            ([z], [driven.input()]), ([driven], [x.input()]),
            ([z], [other.input()]), ([other], [x.input()]),
        ):
            with self.assertRaises((TypeError, ValueError)):
                self.rig.morph_spring(outputs, inputs=sources, **self.settings)
        with self.assertRaises(ValueError):
            x.input(angle=float("nan"))
        self.assertEqual(self.scene.freeze(), saved)
        self.rig.morph_spring([z], inputs=[x.input()], **self.settings)
