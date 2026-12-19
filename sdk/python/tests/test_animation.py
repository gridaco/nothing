"""Use public calls to exercise NCF addresses, segment rules and overlapping clocks."""

from collections import UserList
from fractions import Fraction
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import Spline, seconds


class AnimationTests(TestCase):
    def test_seconds_keep_their_unit_and_only_nonfinal_keys_own_the_outgoing_ease(self):
        scene = n.Scene(160, 90, fps=24)
        cue = seconds(Fraction(1, 2))
        keys = [(0, "red"), (cue, "white"), (16, "#00000000"), (seconds(1), "red")]
        ease = [Spline(.2, 0, .8, 1), "hold", "linear"]
        track = scene.background.animate(keys, ease=ease, repeat=2)
        keys.clear()
        ease.clear()
        first = scene.freeze().ncf()
        root = ET.fromstring(first)
        self.assertNotIn("background", root.attrib)
        animation, = root
        self.assertEqual(animation.attrib, {
            "attributeName": "background", "repeatCount": "2", "fill": "remove",
        })
        self.assertEqual([key.attrib for key in animation], [
            {"frame": "0", "value": "#FF0000FF", "ease": "spline", "keySplines": "0.2 0 0.8 1"},
            {"time": "1/2s", "value": "#FFFFFFFF", "ease": "hold"},
            {"frame": "16", "value": "#00000000", "ease": "linear"},
            {"time": "1s", "value": "#FF0000FF"},
        ])
        # Even when equal on this clock, changing a frame must never patch a time key.
        with self.assertRaisesRegex(
            ValueError, r"no background key at frame 12.*at=seconds\(1, 2\)"
        ) as error:
            track.set_key(frame=12, value="red")
        self.assertIn("from nothing.animation import seconds", str(error.exception))
        self.assertIn("from nothing.animation import seconds", track.set_key.__doc__)
        with self.assertRaises(TypeError):
            track.set_key(frame=12, at=cue, value="red")
        self.assertEqual(first, scene.freeze().ncf())
        track.set_key(at=seconds(2, 4), value="red")
        self.assertEqual(scene.freeze().ncf(), first.replace(b"#FFFFFFFF", b"#FF0000FF"))

    def test_wrong_unit_points_only_to_an_exact_key_on_the_selected_track(self):
        scene = n.Scene(160, 90, fps=24)
        stroke = scene.line((0, 0), (120, 0)).stroke("red", width=4)
        track = stroke.end.linear([(0, 0), (seconds(2), .5), (76, 1)])
        other = stroke.end.hold([(32, 1), (seconds(3), 0)], overlap=True)
        before = scene.freeze().ncf()
        with self.assertRaisesRegex(ValueError, r"no end key at frame 48.*at=seconds\(2\)") as wrong:
            track.set_key(frame=48, value=.85)
        self.assertIn("from nothing.animation import seconds", str(wrong.exception))
        for owner, frame in ((other, 48), (track, 47), (track, 72)):
            with self.assertRaises(ValueError) as error:
                owner.set_key(frame=frame, value=.85)
            self.assertNotIn("at=seconds", str(error.exception))
            self.assertNotIn("import seconds", str(error.exception))
        self.assertEqual(scene.freeze().ncf(), before)
        track.set_key(at=seconds(2), value=.85)
        self.assertEqual(scene.freeze().ncf(), before.replace(b'value="0.5"', b'value="0.85"'))

    def test_reverse_hint_is_exact_and_bounded_on_a_long_track(self):
        scene = n.Scene(160, 90, fps=Fraction(30000, 1001))
        track = scene.group().x.hold([(frame, frame) for frame in range(1000)])
        before = scene.freeze()
        with self.assertRaisesRegex(ValueError, "frame=900") as wrong_unit:
            track.set_key(at=seconds(3003, 100), value=10)
        self.assertLess(len(str(wrong_unit.exception)), 160)
        self.assertNotIn("import seconds", str(wrong_unit.exception))
        with self.assertRaises(ValueError) as missing:
            track.set_key(at=seconds(Fraction(3003, 100) + Fraction(1, 10**30)), value=10)
        self.assertNotIn("frame=", str(missing.exception))
        self.assertEqual(scene.freeze(), before)
        track.set_key(frame=900, value=10)
        self.assertIn(b'frame="900" value="10"', scene.freeze().ncf())

    def test_nested_properties_compare_exact_instants_even_when_floats_would_collide(self):
        fps = Fraction(30000, 1001)
        scene = n.Scene(160, 90, fps=fps)
        line = scene.group().line((2, 3), (40, 50))
        target = line.stroke("white", width=1).paints[0].color
        first = Fraction(1001, 30000)
        before = scene.freeze()
        for a, b in [(1, seconds(first)), (seconds(first), 1), (2, seconds(first))]:
            with self.subTest(addresses=(a, b)), self.assertRaisesRegex(
                ValueError, r"keys\[0\].*keys\[1\].*30000/1001"
            ):
                target.linear([(a, "white"), (b, "red")])
        self.assertEqual(scene.freeze(), before)
        later = first + Fraction(1, 10**30)
        self.assertEqual(float(first), float(later))
        target.linear([(1, "white"), (seconds(later), "red")])
        self.assertIn(f'time="{later}s"'.encode(), scene.freeze().ncf())

    def test_unsupported_key_container_and_short_track_need_different_repairs(self):
        scene = n.Scene(160, 90, fps=24)
        x = scene.group().x
        before = scene.freeze().ncf()
        keys = UserList([(0, 0), (6, 30)])
        pending = iter(keys)
        for proposal in (keys, pending):
            with self.assertRaisesRegex(TypeError, "translate-x.*list or tuple"):
                x.linear(proposal)
        self.assertEqual(list(pending), list(keys))
        with self.assertRaisesRegex(ValueError, "at least two translate-x keys"):
            x.linear(((0, 0),))
        self.assertEqual(scene.freeze().ncf(), before)
        x.linear(list(keys))
        self.assertIn(b'frame="6" value="30"', scene.freeze().ncf())

    def test_reject_bad_units_easing_and_counts_before_adding_any_track(self):
        for bad in (True, -1, .5, "1/2"):
            with self.assertRaises((TypeError, ValueError)):
                seconds(bad)
        for denominator in (False, 0, -1, .5):
            with self.assertRaises((TypeError, ValueError)):
                seconds(1, denominator)
        for control in (True, -.01, 1.01, float("nan"), float("inf"), "1"):
            with self.assertRaises((TypeError, ValueError)):
                Spline(0, 0, control, 1)
        keys = [(seconds(0), 0), (seconds(1), 1)]
        with self.assertRaisesRegex(ValueError, "fps"):
            n.Scene(120, 32).group().x.linear(keys)
        scene = n.Scene(120, 32, fps=24)
        group = scene.group()
        before = scene.freeze()
        for ease in ([], ["hold", "linear"], "spline", "bezier", [False], (0, 1, 1, 0)):
            with self.subTest(ease=ease), self.assertRaises((TypeError, ValueError)):
                group.x.animate(keys, ease=ease)
        for count in (0, -1, 1.0, True, 2**32):
            with self.assertRaises((TypeError, ValueError)):
                group.x.hold(keys, repeat=count)
        with self.assertRaises(TypeError):
            group.x.linear(keys, overlap=1)
        with self.assertRaises(TypeError):
            group.x.linear([(0, 1), (Fraction(1, 2), 2)])
        self.assertEqual(scene.freeze(), before)

    def test_mixed_continuous_and_held_intervals_check_both_neighbors_on_edit(self):
        scene = n.Scene(160, 90, fps=24)
        path = scene.path("M0 0H1")
        ease = Spline(.5, 0, 1, 1)
        track = path.d.animate(
            [(0, "M0 0H1"), (1, "M0 0V2"), (2, "M0 0V3"), (3, "M0 0H4")],
            ease=["hold", ease, "hold"],
        )
        before = scene.freeze()
        for frame in (1, 2):
            with self.assertRaisesRegex(ValueError, "spline"):
                track.set_key(frame=frame, value="M0 0H9")
        self.assertEqual(scene.freeze(), before)
        track.set_key(frame=3, value="M0 0L3 4")
        self.assertIn(b'M0 0L3 4', scene.freeze().ncf())
        line = scene.polyline([(0, 0), (1, 1)])
        with self.assertRaisesRegex(ValueError, "equal"):
            line.points.animate([(0, [(0, 1)]), (5, [])], ease=ease)

    def test_returned_handles_edit_one_contribution_in_call_order_at_equal_starts(self):
        scene = n.Scene(60, 40, fps=24)
        prop = scene.group().x
        first = prop.hold([(0, 1), (6, 2)], repeat=1)
        second = prop.linear([(0, 1), (6, 2)], overlap=True)
        before = scene.freeze()
        with self.assertRaisesRegex(ValueError, "multiple"):
            prop.set_key(frame=6, value=5)
        with self.assertRaisesRegex(ValueError, "already"):
            prop.hold([(12, 1), (18, 2)])
        self.assertEqual(scene.freeze(), before)
        first.set_key(frame=6, value=3)
        second.set_key(at=6, value=4)
        a, b = ET.fromstring(scene.freeze().ncf()).findall("group/animate")
        self.assertEqual([a.get("repeatCount"), b.get("repeatCount")], ["1", None])
        self.assertEqual([a[-1].get("value"), b[-1].get("value")], ["3", "4"])

    def test_shared_fill_and_opacity_need_the_tracks_saved_at_creation(self):
        scene = n.Scene(160, 90, fps=24)
        group = scene.group(opacity=0)
        line = group.text("", at=(8, 45), font="Arial", size=24)
        word = line.span("Go", fill="white")
        fill, opacity = word.fill, group.opacity
        ink = fill.hold([(8, "#FFB741FF"), (18, "white")], fill="freeze")
        opening = opacity.hold([(4, 1), (28, 0)], fill="freeze")
        flash = word.fill.hold([(8, "red"), (16, "red")], overlap=True)
        dim = group.opacity.hold([(19, 0), (22, 0)], overlap=True)
        before = scene.freeze()
        saved = before.ncf()

        # A saved property cannot select a track, even at a key unique to one of them.
        for prop, name, frame, value in (
            (fill, "color.*fill", 8, "#70F7CFFF"),
            (opacity, "opacity", 4, 0.75),
        ):
            with self.subTest(property=name):
                with self.assertRaisesRegex(
                    ValueError, rf"multiple {name}.*returned track.*hold.*track\.set_key.*rebuild"
                ):
                    prop.set_key(frame=frame, value=value)
                self.assertEqual(scene.freeze().ncf(), saved)

        ink.set_key(frame=8, value="#70F7CFFF")
        opening.set_key(frame=4, value=0.75)
        flash.set_key(frame=8, value="#FF66B9FF")
        dim.set_key(frame=19, value=0.5)
        expected = saved.replace(b"#FFB741FF", b"#70F7CFFF").replace(b"#FF0000FF", b"#FF66B9FF", 1)
        expected = expected.replace(b'frame="4" value="1"', b'frame="4" value="0.75"')
        expected = expected.replace(b'frame="19" value="0"', b'frame="19" value="0.5"')
        self.assertEqual(scene.freeze().ncf(), expected)
        self.assertEqual(before.ncf(), saved)

    def test_camera_cuts_and_view_motion_share_the_exact_scene_clock(self):
        scene = n.Scene(100, 40, fps=24)
        wide = scene.camera("wide")
        close = scene.camera("close")
        close.zoom.animate([(0, 1), (seconds(1, 2), 3)], ease=Spline(.2, 0, .6, 1))
        scene.cut(to=close, at=seconds(1, 2))
        before = scene.freeze()
        for at in (12, seconds(0), seconds(1, 3)):
            with self.assertRaisesRegex(ValueError, "increasing|zero"):
                scene.cut(to=wide, at=at)
        self.assertEqual(scene.freeze(), before)
        scene.cut(to=wide, at=24)
        track, = ET.fromstring(scene.freeze().ncf()).findall("animate")
        self.assertEqual(track[1].attrib, {"time": "1/2s", "value": "close", "ease": "hold"})
        self.assertEqual(track[2].attrib, {"frame": "24", "value": "wide"})

    def test_local_repeats_must_fit_a_single_pass_including_a_late_first_key(self):
        scene = n.Scene(120, 40, fps=24)
        box = scene.rect(at=(2, 3), width=5, height=6)
        box.x.linear([(0, 8), (60, 50)])
        action = scene.action("pulse", duration=seconds(1))
        action.play(start=0)
        before = scene.freeze()
        with self.assertRaisesRegex(ValueError, "duration"):
            action.linear(box.x, [(4, 9), (15, 11)], repeat=2, overlap=True)
        with self.assertRaisesRegex(TypeError, "hold"):
            action.linear(box.blend_mode, [(0, "normal"), (5, "multiply")])
        self.assertEqual(scene.freeze(), before)
        track = action.animate(box.x, [(4, 9), (seconds(1, 2), 10), (14, 11)],
                               ease=["hold", Spline(0, 0, 1, 1)], repeat=2, overlap=True)
        action.hold(box.blend_mode, [(0, "normal"), (1, "screen")])
        track.set_key(at=seconds(1, 2), value=8)
        root = ET.fromstring(scene.freeze().ncf())
        ordinary, local, mode = root.findall("shape/animate")
        self.assertIsNone(ordinary.get("action"))
        self.assertEqual(ordinary[-1].get("value"), "50")
        self.assertEqual(local.get("action"), "pulse")
        self.assertEqual(local.get("repeatCount"), "2")
        self.assertEqual(local[1].get("value"), "8")
        self.assertEqual(mode[0].get("ease"), "hold")
        self.assertEqual(root.find("action").get("dur"), "1s")

    def test_fades_span_all_play_repeats_and_retiming_keeps_the_other_occurrence(self):
        scene = n.Scene(120, 40, fps=24)
        action = scene.action("slide", duration=12)
        action.linear(scene.group().x, [(0, 5), (12, 45)])
        action.play(start=0)
        play = action.play(start=seconds(1, 2), rate=Fraction(3, 2), repeat=2,
                           fade_in=10, fade_out=seconds(1, 4))
        before = scene.freeze()
        original = ET.fromstring(before.ncf()).findall("action/play")
        self.assertEqual(original[0].attrib, {"begin": "0f", "rate": "1", "fill": "remove"})
        self.assertEqual(original[1].attrib, {
            "begin": "1/2s", "rate": "3/2", "repeatCount": "2", "fill": "remove",
            "fade-in": "10f", "fade-out": "1/4s",
        })
        for edit in ({"start": seconds(1), "rate": 2}, {"repeat": 1}, {"fill": "freeze"},
                     {"repeat": 0}, {"fade_in": -2}, {"fade_out": seconds(1, 3)}):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                play.retime(**edit)
        for options in ({"repeat": False}, {"fade_out": True}, {"fade_in": 13},
                        {"fill": "freeze", "fade_out": 1}):
            with self.assertRaises((ValueError, TypeError)):
                action.play(start=0, **options)
        self.assertEqual(scene.freeze(), before)
        self.assertEqual(play.start, seconds(1, 2))
        play.retime(start=seconds(1), rate=2, repeat=1, fade_in=6, fade_out=0, fill="freeze")
        a, b = ET.fromstring(scene.freeze().ncf()).findall("action/play")
        self.assertEqual(a.attrib, original[0].attrib)
        self.assertEqual(b.attrib, {
            "begin": "1s", "rate": "2", "repeatCount": "1", "fill": "freeze",
            "fade-in": "6f", "fade-out": "0f",
        })

    def test_camera_selection_can_repeat_and_only_names_this_scenes_views(self):
        scene = n.Scene(64, 64, fps=24)
        wide = scene.camera("wide")
        close = scene.camera("close", center=(16, 32))
        cue = seconds(1, 4)
        track = scene.view.hold([(0, wide), (cue, close), (12, close)], repeat=2)
        before = scene.freeze()
        foreign = n.Scene(64, 64).camera("close")
        self.assertFalse(hasattr(scene.view, "linear"))
        with self.assertRaisesRegex(ValueError, "scene"):
            track.set_key(at=cue, value=foreign)
        with self.assertRaisesRegex(TypeError, "camera handle"):
            track.set_key(at=cue, value="wide")
        with self.assertRaisesRegex(ValueError, "already"):
            scene.cut(to=close, at=24)
        self.assertEqual(scene.freeze(), before)
        selected = ET.fromstring(before.ncf()).find("animate")
        self.assertEqual(selected.attrib, {
            "attributeName": "camera", "repeatCount": "2", "fill": "remove",
        })
        self.assertEqual(selected[1].attrib, {"time": "1/4s", "value": "close", "ease": "hold"})
        track.set_key(at=cue, value=wide)
        self.assertEqual(scene.freeze().ncf(), before.ncf().replace(
            b'value="close" ease="hold"', b'value="wide" ease="hold"',
        ))

    def test_action_keeps_the_placement_mask_on_the_scene_clock_but_excludes_inline_art(self):
        scene = n.Scene(160, 90, fps=24)
        placement = scene.sequence(start=4, duration=18)
        source = placement.content.group()
        mask = placement.mask().circle(at=(32, 32), r=24)
        mesh = scene.mesh("edge.png", points=[(0, 0), (20, 0), (20, 20)], triangles=[(0, 1, 2)])
        slide = scene.action("slide", duration=8)
        slide.play(start=4)
        keys = [(0, 12), (8, 28)]
        slide.linear(mask.x, keys)
        slide.linear(mesh.x, keys)
        before = scene.freeze()
        with self.assertRaisesRegex(ValueError, "timeline"):
            slide.linear(source.x, keys)
        with self.assertRaisesRegex(TypeError, "group"):
            slide.linear(placement.x, keys)
        self.assertEqual(scene.freeze(), before)
        root = ET.fromstring(before.ncf())
        self.assertEqual(root.find("sequence/mask/shape/animate").get("action"), "slide")
        self.assertEqual(root.find("mesh/animate").get("action"), "slide")
