"""Check local keys, play edits and saved delays on shared drawings."""

from fractions import Fraction
from typing import get_origin, get_type_hints
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds
from nothing.edit import Composition, Shot


class ActionTests(TestCase):
    def test_a_sole_action_track_still_requires_an_explicit_selector(self):
        scene = n.Scene(160, 90, fps=24)
        lamp = scene.group()
        hop = scene.action("hop", duration=12)
        bounce = hop.linear(lamp.x, [(0, 24), (6, 120), (12, 24)])
        hop.play(start=24)
        hop.play(start=48)
        original = scene.freeze()
        before = original.ncf()
        with self.assertRaisesRegex(ValueError, "translate-x.*action 'hop'.*returned track.*set_key"):
            lamp.x.set_key(frame=6, value=72)
        with self.assertRaises(AttributeError):
            bounce.hold([(0, 60), (8, 50)], overlap=True)
        self.assertEqual(scene.freeze(), original)

        bounce.set_key(frame=6, value=72)
        self.assertEqual(scene.freeze().ncf(), before.replace(b'value="120"', b'value="72"'))
        scene_track = lamp.x.hold([(0, 60), (8, 50)], overlap=True)
        local = hop.hold(lamp.x, [(0, 60), (8, 50)], overlap=True)
        layered = scene.freeze()
        # Only one contribution has a key at frame 6. That cannot select its clock.
        with self.assertRaisesRegex(ValueError, "multiple"):
            lamp.x.set_key(frame=6, value=90)
        self.assertEqual(scene.freeze(), layered)
        bounce.set_key(frame=6, value=90)
        scene_track.set_key(frame=8, value=51)
        local.set_key(frame=8, value=52)
        tracks = ET.fromstring(scene.freeze().ncf()).findall("group/animate")
        self.assertEqual([(t.get("action"), t[1].get("value")) for t in tracks],
                         [("hop", "90"), (None, "51"), ("hop", "52")])
        self.assertEqual(original.ncf(), before)

    def test_track_handles_can_only_replace_keys_and_cannot_bind_another_action(self):
        scene = n.Scene(160, 90, fps=24)
        prop = scene.group().x
        hop = scene.action("hop", duration=12)
        hop.play(start=24)
        skip = scene.action("skip", duration=12)
        skip.play(start=48)
        keys = [(0, 0), (8, 1)]
        for creator in (prop, hop):
            for method in ("hold", "linear", "animate"):
                create = getattr(creator, method)
                args = (prop, keys) if creator is hop else (keys,)
                options = {"ease": "linear"} if method == "animate" else {}
                track = create(*args, overlap=True, **options)
                before = scene.freeze()
                with self.subTest(creator=type(creator), method=method):
                    self.assertIs(get_origin(get_type_hints(create)["return"]), type(track))
                    for name in ("hold", "linear", "animate", "target"):
                        self.assertFalse(hasattr(track, name), name)
                    with self.assertRaises(TypeError):
                        skip.hold(track, keys, overlap=True)
                    with self.assertRaises(TypeError):
                        skip.linear(track, keys, overlap=True)
                    self.assertEqual(scene.freeze(), before)
                    track.set_key(frame=8, value=2)
                    self.assertNotEqual(scene.freeze(), before)
                    track.set_key(frame=8, value=1)
                    self.assertEqual(scene.freeze(), before)
        skip.hold(prop, keys, overlap=True)
        self.assertIn(b'action="skip"', scene.freeze().ncf())

    def test_retime_one_play_then_change_both_poses_without_restarting_the_walk(self):
        scene = n.Scene(320, 180, fps=Fraction(30000, 1001))
        walk = scene.group()
        walk.x.linear([(0, 10), (270, 300)], fill="freeze")
        arm, eyes = walk.group(), walk.group()
        wave = scene.action("Wave_1-a", duration=72)
        pose = wave.linear(arm.rotation, [(0, 0), (24, -65), (72, 0)])
        wave.hold(eyes.opacity, [(12, 0), (18, 1)], fill="freeze")
        quick = wave.play(start=80, rate=2)
        again = wave.play(start=184)
        original = scene.freeze()
        source = original.ncf()
        root = ET.fromstring(source)
        action, = root.findall("action")
        self.assertEqual(action.attrib, {"id": "Wave_1-a", "dur": "72f"})
        self.assertEqual([play.attrib for play in action.findall("play")], [
            {"begin": "80f", "rate": "2", "fill": "remove"},
            {"begin": "184f", "rate": "1", "fill": "remove"},
        ])
        self.assertIsNone(root.find("group/animate").get("action"))
        turn, blink = root.findall("group/group/animate")
        self.assertEqual(turn.attrib, {
            "attributeName": "rotate", "action": "Wave_1-a", "fill": "remove",
        })
        self.assertEqual([k.get("frame") for k in turn], ["0", "24", "72"])
        self.assertEqual(turn[0].get("ease"), "linear")
        self.assertEqual(blink.attrib, {
            "attributeName": "opacity", "action": "Wave_1-a", "fill": "freeze",
        })
        self.assertEqual(blink[0].get("ease"), "hold")

        again.start += 6
        later = scene.freeze()
        self.assertEqual((quick.start, again.start), (80, 190))
        moved = source.replace(b'begin="184f"', b'begin="190f"')
        self.assertEqual(later.ncf(), moved)
        pose.set_key(frame=24, value=-75)
        self.assertEqual(scene.freeze().ncf(), moved.replace(b'value="-65"', b'value="-75"'))
        self.assertEqual(original.ncf(), source)
        self.assertEqual(later.ncf(), moved)

    def test_track_and_play_each_choose_whether_to_release_at_their_own_end(self):
        scene = n.Scene(80, 40, fps=24)
        ball = scene.group()
        hop = scene.action("hop", duration=12)
        hop.linear(ball.y, [(0, 20), (12, 8)])
        hop.linear(ball.x, [(0, 10), (12, 30)], fill="freeze")
        hop.play(start=4, rate=Fraction(3, 2))
        hop.play(start=20, fill="freeze")
        root = ET.fromstring(scene.freeze().ncf())
        # At frame 12 the first play releases both. At 32 only x holds.
        self.assertEqual([p.get("fill") for p in root.findall("action/play")],
                         ["remove", "freeze"])
        self.assertEqual(root.find("action/play").get("rate"), "3/2")
        self.assertEqual([(t.get("attributeName"), t.get("fill"))
                          for t in root.findall("group/animate")],
                         [("translate-y", "remove"), ("translate-x", "freeze")])

    def test_declarations_need_fps_unique_action_names_and_a_play_before_freezing(self):
        with self.assertRaisesRegex(ValueError, "fps"):
            n.Scene(80, 40).action("wave", duration=8)
        scene = n.Scene(80, 40, fps=24)
        before = scene.freeze()
        for name in ("", "wave.now", "é", "a\n", "a b", False):
            with self.assertRaises((TypeError, ValueError)):
                scene.action(name, duration=8)
        for duration in (0, -1, True, 1.0, 2**32):
            with self.assertRaises((TypeError, ValueError)):
                scene.action("wave", duration=duration)
        self.assertEqual(scene.freeze(), before)
        wave = scene.action("wave", duration=8)
        scene.camera("wave")
        scene.camera("Wave")
        scene.action("Wave", duration=1).play(start=1)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            scene.action("wave", duration=8)
        for freeze in (scene.freeze, lambda: n.Drawing(scene)):
            with self.assertRaisesRegex(ValueError, "wave.*play"):
                freeze()
        wave.play(start=0)
        self.assertEqual(len(ET.fromstring(scene.freeze().ncf()).findall("action")), 2)

    def test_rejected_plays_and_retimes_keep_the_original_schedule(self):
        scene = n.Scene(80, 40, fps=24)
        wave = scene.action("wave", duration=8)
        play = wave.play(start=6)
        before = scene.freeze()
        for rate in (0, -2, False, 1.5, "3/2", Fraction(-1, 2)):
            with self.assertRaises((TypeError, ValueError)):
                wave.play(start=10, rate=rate)
        with self.assertRaisesRegex(ValueError, "fill"):
            wave.play(start=10, fill="keep")
        for frame in (True, -1, 1.0, Fraction(1), 2**32):
            with self.assertRaises((TypeError, ValueError)):
                wave.play(start=frame)
            with self.assertRaises((TypeError, ValueError)):
                play.start = frame
        self.assertEqual(play.start, 6)
        self.assertEqual(scene.freeze(), before)

    def test_a_play_reads_the_unit_of_its_last_successful_edit(self):
        scene = n.Scene(80, 40, fps=24)
        hop = scene.action("hop", duration=12)
        play = hop.play(start=24, fade_out=3)
        cue = seconds(1001, 24000)
        # An alias may change the unit. The getter must admit both results.
        self.assertEqual(get_type_hints(type(play).start.fget)["return"], int | type(cue))
        original = scene.freeze()
        play.retime(start=cue)
        self.assertEqual(play.start, cue)
        moved = scene.freeze()
        self.assertEqual(moved.ncf(), original.ncf().replace(b'begin="24f"', b'begin="1001/24000s"'))
        with self.assertRaisesRegex(ValueError, "fade"):
            play.retime(start=0, fill="freeze")
        self.assertEqual(play.start, cue)
        self.assertEqual(scene.freeze(), moved)
        play.start = 24
        self.assertEqual(play.start, 24)
        self.assertEqual(scene.freeze(), original)

    def test_only_unused_group_properties_in_this_scene_can_take_local_keys(self):
        scene = n.Scene(80, 40, fps=24)
        other = n.Scene(80, 40, fps=24)
        foreign = other.group()
        camera = scene.camera("wide")
        rect = scene.rect(at=(0, 0), width=10, height=10, fill="white")
        arm = scene.group()
        keys = [(0, 0), (8, 1)]
        arm.x.linear(keys)
        wave = scene.action("wave", duration=8)
        wave.play(start=0)
        film = Composition(80, 40, fps=24)
        shot = Shot("arm", scene.freeze(), frames=12)
        copy = film.place(shot, start=0, duration=12)
        before = scene.freeze(), other.freeze(), film.files()
        for prop in (camera.zoom, rect.width, copy.opacity, arm, None):
            with self.assertRaisesRegex(TypeError, "group property"):
                wave.hold(prop, keys)
        with self.assertRaisesRegex(ValueError, "scene"):
            wave.linear(foreign.x, keys)
        with self.assertRaisesRegex(ValueError, "already"):
            wave.linear(arm.x, keys)
        for bad in ([(0, 0)], [(0, 0), (9, 1)], [(2, 0), (2, 1)], [(0, 0), (8, 2)]):
            with self.assertRaises(ValueError):
                wave.hold(arm.opacity, bad)
        self.assertEqual((scene.freeze(), other.freeze(), film.files()), before)
        track = wave.hold(arm.opacity, keys)
        bound = scene.freeze()
        with self.assertRaisesRegex(ValueError, "already"):
            arm.opacity.linear(keys)
        with self.assertRaisesRegex(ValueError, "already"):
            wave.linear(arm.opacity, keys)
        with self.assertRaisesRegex(ValueError, "no opacity key"):
            track.set_key(frame=1, value=0.5)
        with self.assertRaisesRegex(ValueError, "opacity"):
            track.set_key(frame=8, value=2)
        self.assertEqual(scene.freeze(), bound)

    def test_delay_changes_only_the_selected_copy_and_can_be_replaced_or_cleared(self):
        scene = n.Scene(80, 40, fps=24)
        actor = scene.group()
        for name, prop in (("wave", actor.rotation), ("nod", actor.y)):
            action = scene.action(name, duration=8)
            action.linear(prop, [(0, 0), (8, 30)])
            action.play(start=0)
            action.play(start=16)
        shot = Shot("actor", scene.freeze(), frames=48)
        scene.action("later", duration=4).play(start=0)
        film = Composition(160, 40, fps=24)
        film.place(shot, start=0, duration=40)
        right = film.place(shot, start=2, duration=40, source_start=6, at=(80, 0))
        right.opacity.linear([(2, 0), (6, 1)], fill="freeze")
        original = film.files()
        right.delay("wave", frames=6)
        delayed = film.files()
        self.assertEqual(set(delayed), {"main.nothing", "actor.nothing"})
        self.assertEqual(delayed["actor.nothing"], original["actor.nothing"])
        left, copy = ET.fromstring(delayed["main.nothing"])
        self.assertEqual(left.get("href"), copy.get("href"))
        self.assertIsNone(left.find("performance"))
        self.assertEqual(copy.find("performance").attrib, {"inputs": "wave.delay=6f"})
        self.assertEqual([copy.get(k) for k in ("begin", "dur", "source-start")],
                         ["2f", "40f", "1/4s"])
        for name, delay in (("later", 6), ("Wave", 0), (action, 1), ("wave", True),
                            ("wave", 1.0), ("wave", -1), ("wave", 2**32)):
            with self.assertRaises((TypeError, ValueError)):
                right.delay(name, frames=delay)
        self.assertEqual(film.files(), delayed)
        right.delay("nod", frames=3)
        right.delay("wave", frames=1)
        performance, = ET.fromstring(film.files()["main.nothing"]).findall(".//performance")
        self.assertEqual(set(performance.get("inputs").split()), {"wave.delay=1f", "nod.delay=3f"})
        right.delay("wave", frames=0)
        right.delay("nod", frames=0)
        self.assertEqual(film.files(), original)
