"""Saved source controls are independent per placement, including through dissolves."""

from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import get_type_hints
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds
from nothing.edit import Composition, Shot, controls


def scene_with_controls():
    scene = n.Scene(40, 40, fps=24, background="white")
    group = scene.group()
    turn = group.morph("turn", min=-1, max=1)
    group.rotation.target(turn, 30)
    turn.weight.linear([(0, 0), (24, 1)])
    scene.action("turn", duration=8).play(start=0)
    group.morph("hidden")
    output = group.morph("sway", min=-1, max=1)
    group.morph_spring([output], inputs=[turn.input(x=12)], frequency=2, damping=.25, reach=20)
    return scene


class ControlDiscoveryTests(TestCase):
    def test_saved_and_frozen_controls_agree_and_stay_on_their_own_revision(self):
        scene = scene_with_controls()
        group = scene.group()
        blink = group.morph("blink", min=0, max=1, weight=.25)
        group.morph("driven").drive_weight(blink, [(0, 0), (1, 1)])
        group.morph("combined").combine([blink, blink], by="product")
        first = scene.freeze()
        info = controls(first)
        self.assertEqual(info.fps, 24)
        self.assertEqual(info.actions, ("turn",))
        self.assertEqual(list(info.parameters), ["turn", "blink"])
        self.assertTrue(info.parameters["turn"].keyed)
        eye = info.parameters["blink"]
        self.assertEqual((eye.name, eye.min, eye.max, eye.base, eye.keyed),
                         ("blink", 0, 1, .25, False))
        with self.assertRaises(TypeError):
            info.parameters["other"] = eye
        with self.assertRaises(AttributeError):
            eye.max = 2
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "friend.nothing"
            path.write_bytes(first.ncf())
            saved = controls(path)
            self.assertEqual(saved, info)
            blink.set_weight(.5)
            path.write_bytes(scene.freeze().ncf())
            self.assertEqual(controls(str(path)).parameters["blink"].base, .5)
            self.assertEqual(saved.parameters["blink"].base, .25)
        self.assertEqual(controls(first), info)

    def test_a_rest_weight_is_clamped_before_any_track_is_sampled(self):
        scene = n.Scene(fps=Fraction(30000, 1001))
        mouth = scene.group().morph("open", min=1, max=2)
        mouth.weight.linear([(0, 2), (8, 1)])
        info = controls(scene.freeze())
        self.assertEqual(info.fps, Fraction(30000, 1001))
        self.assertEqual(info.parameters["open"].base, 1)
        self.assertTrue(info.parameters["open"].keyed)
        self.assertIsNone(controls(n.Scene().freeze()).fps)

    def test_a_parent_never_advertises_a_referenced_drawings_controls(self):
        page = n.Scene(80, 40, fps=24)
        page.sequence("friend.nothing", start=0, duration=24)
        right = page.sequence("friend.nothing", start=0, duration=24, at=(40, 0))
        source = scene_with_controls().freeze()
        before = page.freeze()
        info = controls(source)
        with self.assertRaises(KeyError):
            info.parameters["trun"]
        self.assertEqual(page.freeze(), before)
        # Raw file references can be authored before the source exists.
        right.parameter("trun", 1)
        right.parameter("trun", None)
        self.assertEqual(page.freeze(), before)
        turn = info.parameters["turn"]
        right.parameter(turn.name, turn.max)
        right.delay(info.actions[0], frames=3)
        directed = page.freeze()
        self.assertFalse(controls(directed).parameters)
        self.assertFalse(controls(directed).actions)
        left_node, right_node = ET.fromstring(directed.ncf()).findall("sequence")
        self.assertIsNone(left_node.find("performance"))
        self.assertEqual(right_node.find("performance").get("inputs"), "turn=1.0 turn.delay=3f")
        right.parameter(turn.name, None)
        right.delay("turn", frames=0)
        self.assertEqual(page.freeze(), before)

    def test_malformed_declarations_fail_with_the_file_before_returning_partial_results(self):
        with self.assertRaisesRegex(TypeError, "freeze"):
            controls(n.Scene())
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "friend.nothing"
            with self.assertRaises(FileNotFoundError):
                controls(path)
            for markup in (
                '<svg/>', '<scene>', '<scene frame-rate="1/0"/>', '<scene frame-rate="1.5"/>',
                '<!DOCTYPE scene [<!ENTITY a "0">]><scene/>', '<?test value?><scene/>',
                '<scene frame-rate="24"><action id="a"/><action id="a"/></scene>',
                '<scene><group><morph id="b"/><morph id="b"/></group></scene>',
                *(f'<scene><group><morph id="b" {attrs}/></group></scene>' for attrs in (
                    'min="0"', 'max="1"', 'min="1" max="1"', 'min="0" max="nan"',
                    'min="0" max="1_0"', 'min="0" max="1" weight="2"',
                )),
            ):
                path.write_text(markup)
                with self.subTest(markup=markup), self.assertRaisesRegex(ValueError, "friend.nothing"):
                    controls(path)
            path.write_text('<?xml version="1.0"?><scene xmlns:m="urn:metadata"><!--ok-->'
                            '<group><morph id="b" m:min="0" m:max="1"/></group></scene>')
            self.assertFalse(controls(path).parameters)


class PerformanceTests(TestCase):
    def test_a_parameter_and_action_can_share_a_name_and_be_revised_separately(self):
        scene = scene_with_controls()
        shot = Shot("card", scene.freeze(), frames=48)
        film = Composition(80, 40, fps=24)
        left = film.place(shot, start=0, duration=24)
        right = film.place(shot, start=3, duration=24, source_start=6, at=(40, 0))
        get_type_hints(left.parameter)
        get_type_hints(left.delay)
        left.parameter("turn", -2)
        before = film.files()
        keys = [(0, 0), (seconds(1, 4), 1), (24, 0)]
        right.parameter("turn", keys)
        right.delay("turn", seconds=seconds(1, 3))
        keys.clear()
        directed = film.files()
        a, b = ET.fromstring(directed["main.nothing"])
        self.assertEqual(a.find("performance").get("inputs"), "turn=-2")
        self.assertEqual(b.get("source-start"), "1/4s")
        self.assertEqual(directed["card.nothing"], before["card.nothing"])
        saved, = b.findall("performance")
        self.assertEqual(set(saved.get("inputs").split()),
                         {"turn=0@0f,1@1/4s,0@24f", "turn.delay=1/3s"})
        right.parameter("turn", [(12, 0.5)])
        right.delay("turn", frames=2)
        changed = ET.fromstring(film.files()["main.nothing"])[1]
        self.assertEqual(set(changed.find("performance").get("inputs").split()),
                         {"turn=0.5@12f", "turn.delay=2f"})
        right.parameter("turn", None)
        right.delay("turn", seconds=seconds(0))
        self.assertEqual(film.files(), before)

    def test_a_failed_edit_cannot_overwrite_a_saved_input_or_reach_a_nonparameter(self):
        scene = scene_with_controls()
        shot = Shot("card", scene.freeze(), frames=48)
        scene.group().morph("later", min=0, max=1)
        film = Composition(40, 40, fps=24)
        copy = film.place(shot, start=0, duration=24)
        copy.parameter("turn", 0.25)
        copy.delay("turn", frames=2)
        before = film.files()
        for name in ("later", "hidden", "sway", "Turn", 1):
            with self.subTest(name=name), self.assertRaises((TypeError, ValueError)):
                copy.parameter(name, 1)
        for value in [True, "0", float("nan"), [], [(0, 0, 1)], [(-1, 0)], [(1, None)],
                      [(0, False)], [(12, 0), (seconds(1, 2), 1)], [(seconds(1), 0), (23, 1)]]:
            with self.subTest(value=value), self.assertRaises((TypeError, ValueError)):
                copy.parameter("turn", value)
        for options in [{}, {"frames": False}, {"frames": 0.0}, {"seconds": 0.5},
                        {"frames": 1, "seconds": seconds(1)}]:
            with self.subTest(options=options), self.assertRaises(TypeError):
                copy.delay("turn", **options)
        self.assertEqual(film.files(), before)

    def test_wrong_names_show_only_eligible_inputs_on_the_frozen_shot(self):
        scene = scene_with_controls()
        scene.action("hop", duration=8).play(start=0)
        group = scene.group()
        blink = group.morph("blink", min=0, max=1)
        group.morph("driven").drive_weight(blink, [(0, 0), (1, 1)])
        group.morph("combined").combine([blink, blink], by="product")
        shot = Shot("buddy", scene.freeze(), frames=48)
        group.morph("later", min=0, max=1)
        film = Composition(40, 40, fps=24)
        copy = film.place(shot, start=0, duration=24)
        before = film.files()
        with self.assertRaisesRegex(ValueError, "no parameter 'awake'.*'blink', 'turn'") as param:
            copy.parameter("awake", 1)
        with self.assertRaisesRegex(ValueError, "no action 'jump'.*'hop', 'turn'") as action:
            copy.delay("jump", frames=3)
        for hidden in ("hop", "hidden", "sway", "driven", "combined", "later"):
            self.assertNotIn(hidden, str(param.exception))
        self.assertNotIn("blink", str(action.exception))
        self.assertEqual(film.files(), before)
        copy.parameter("blink", 1)
        copy.delay("hop", frames=3)
        after = film.files()
        self.assertIn(b'inputs="blink=1 hop.delay=3f"', after["main.nothing"])
        self.assertEqual(after["buddy.nothing"], before["buddy.nothing"])

    def test_large_or_empty_input_lists_keep_diagnostics_short(self):
        scene = n.Scene(40, 40, fps=24)
        group = scene.group()
        for index in range(40):
            group.morph(f"p{index:02}", min=0, max=1)
        group.morph("x" * 500, min=0, max=1)
        film = Composition(40, 40, fps=24)
        copy = film.place(Shot("card", scene.freeze(), frames=24), start=0, duration=24)
        with self.assertRaisesRegex(ValueError, "'p00'.*more") as error:
            copy.parameter("wrong", 0)
        self.assertLess(len(str(error.exception)), 200)
        with self.assertRaisesRegex(ValueError, "no actions"):
            copy.delay("wrong", frames=2)

    def test_external_references_validate_syntax_without_assuming_the_parent_rate(self):
        scene = n.Scene(40, 40, fps=24)
        clip = scene.sequence("other.NOTHING", start=4, duration=24)
        # This can be valid at 48 fps even though it would be reversed at 24.
        clip.parameter("lean", [(20, 1), (seconds(1, 2), 2)])
        clip.delay("hop", frames=3)
        before = scene.freeze()
        for bad in ("", "hop.delay", "two words", "x=1"):
            with self.assertRaises(ValueError):
                clip.parameter(bad, 1)
            with self.assertRaises(ValueError):
                clip.delay(bad, frames=2)
        for keys in [
            [(2, 0), (2, 1)], [(1, 0), (seconds(0), 1)],
            [(3, 0), (seconds(1), 1), (2, 0)], [(seconds(2), 1), (seconds(1), 0)],
        ]:
            with self.assertRaisesRegex(ValueError, "increase"):
                clip.parameter("lean", keys)
        self.assertEqual(scene.freeze(), before)
        clip.parameter("lean", None)
        self.assertIn(b'inputs="hop.delay=3f"', scene.freeze().ncf())
        self.assertIn(b"lean=1@20f,2@1/2s", before.ncf())
        clip.delay("hop", frames=0)
        self.assertNotIn(b"performance", scene.freeze().ncf())

    def test_inline_and_footage_placements_cannot_take_saved_inputs(self):
        scene = n.Scene(40, 40, fps=24)
        inline = scene.sequence(start=0, duration=24)
        inline.content.group()
        movie = scene.sequence("film.mov", start=0, duration=24)
        sound = scene.sequence("sound.wav", start=0, duration=24)
        before = scene.freeze()
        for copy in (inline, movie, sound):
            with self.assertRaisesRegex(ValueError, "referenced .nothing"):
                copy.parameter("turn", 0.5)
            with self.assertRaisesRegex(ValueError, "referenced .nothing"):
                copy.delay("turn", frames=2)
        self.assertEqual(scene.freeze(), before)

    def test_saved_inputs_do_not_change_placement_coverage_for_a_dissolve(self):
        shot = Shot("card", scene_with_controls().freeze(), frames=48)
        film = Composition(40, 40, fps=24)
        first = film.place(shot, start=0, duration=18)
        second = film.place(shot, start=18, duration=18, source_start=6)
        first.delay("turn", frames=1)
        film.dissolve(first, second, frames=4)
        second.parameter("turn", 0.5)
        a, b = ET.fromstring(film.files()["main.nothing"])
        self.assertEqual(a.find("performance").get("inputs"), "turn.delay=1f")
        self.assertEqual(b.find("performance").get("inputs"), "turn=0.5")
        self.assertEqual(b.find("animate").get("attributeName"), "opacity")
