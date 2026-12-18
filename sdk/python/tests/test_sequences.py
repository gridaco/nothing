"""Parent placements and their source clocks remain independently editable."""

from fractions import Fraction
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds
from nothing.edit import Composition, Shot


class SequenceTests(TestCase):
    def test_crop_move_slip_and_replace_keep_nested_handles_and_paint_order(self):
        def build(start, duration, head, gain):
            page = n.Scene(64, 32, fps=24)
            outer = page.sequence(start=0, duration=48)
            child = outer.content.sequence(
                "train.nothing", start=start, duration=duration, source_start=seconds(head, 24)
            )
            child.delay("wave", frames=4)
            child.mask().circle(at=(8, 8), r=6)
            child.backdrop_blur(2)
            track = child.gain.linear([(0, gain), (14, 1)])
            again = outer.content.sequence("train.nothing", start=24, duration=8)
            return page, child, track, again

        page, child, track, again = build(0, 24, 12, 0)
        original = page.freeze()

        def check(start, duration, head):
            self.assertEqual(page.freeze(), build(start, duration, head, 0)[0].freeze())
            self.assertEqual(child.source_time(start), seconds(head, 24))
            self.assertEqual(child.source_time(start + duration - 1), seconds(head + duration - 1, 24))
            with self.assertRaises(ValueError):
                child.source_time(start + duration)
            self.assertEqual(again.source_time(24), seconds(0))

        self.assertIsNone(child.crop(start=6))
        check(6, 18, 18)
        self.assertIsNone(child.move(start=9))
        check(9, 18, 18)
        self.assertIsNone(child.slip(source_start=seconds(1)))
        check(9, 18, 24)
        with self.assertRaisesRegex(ValueError, "replace_window"):
            child.crop(start=2, end=28)
        check(9, 18, 24)
        self.assertIsNone(child.replace_window(start=2, duration=26, source_start=seconds(1, 4)))
        check(2, 26, 6)
        child.move(start=3)
        track.set_key(frame=0, value=0.5)
        self.assertEqual(page.freeze(), build(3, 26, 6, 0.5)[0].freeze())
        self.assertEqual(original, build(0, 24, 12, 0)[0].freeze())

    def test_inline_crop_preserves_the_half_frame_and_reuses_the_new_bounds(self):
        page = n.Scene(64, 32, fps=24)
        use = page.sequence(start=seconds(1, 48), duration=24)
        content = use.content
        content.circle(at=(8, 8), r=6)
        use.crop(start=6)
        self.assertEqual(ET.fromstring(page.freeze().ncf())[0].attrib,
                         {"begin": "6f", "dur": "37/48s", "source-start": "11/48s"})
        self.assertEqual(use.source_time(24), seconds(47, 48))
        with self.assertRaises(ValueError):
            use.source_time(seconds(49, 48))
        use.crop(start=seconds(1, 4), end=24)
        self.assertEqual(ET.fromstring(page.freeze().ncf())[0].attrib,
                         {"begin": "6f", "dur": "3/4s", "source-start": "11/48s"})
        use.crop(start=seconds(1, 2), end=21)
        self.assertEqual(ET.fromstring(page.freeze().ncf())[0].attrib,
                         {"begin": "1/2s", "dur": "3/8s", "source-start": "23/48s"})
        content.circle(at=(16, 8), r=6)
        self.assertEqual(len(ET.fromstring(page.freeze().ncf())[0]), 2)

    def test_end_only_and_no_op_crop_keep_authored_units_across_a_rate_change(self):
        page = n.Scene(fps=24)
        frames = page.sequence("a.mp4", start=6, duration=24)
        clock = page.sequence("a.mp4", start=6, duration=seconds(1))
        original = page.freeze()
        for use in (frames, clock):
            use.crop(start=seconds(1, 4), end=seconds(5, 4))
        self.assertEqual(page.freeze(), original)
        frames.crop(end=seconds(1))
        clock.crop(end=24)
        # After a rate edit the same authored widths no longer cover the same frames.
        faster = n.Scene(fps=30)
        short = faster.sequence("a.mp4", start=6, duration=18)
        long = faster.sequence("a.mp4", start=6, duration=seconds(3, 4))
        self.assertEqual(page.freeze().ncf().replace(b'frame-rate="24"', b'frame-rate="30"'),
                         faster.freeze().ncf())
        with self.assertRaises(ValueError):
            short.source_time(24)
        self.assertEqual(long.source_time(24), seconds(3, 5))
        frames.replace_window(start=seconds(1, 4), duration=seconds(3, 4), source_start=seconds(0))
        reauthored = ET.fromstring(page.freeze().ncf())[0]
        self.assertEqual((reauthored.get("begin"), reauthored.get("dur")), ("1/4s", "3/4s"))

    def test_fractional_rate_crop_uses_the_authored_end_even_between_frames(self):
        page = n.Scene(fps=Fraction(24000, 1001))
        use = page.sequence("a.mp4", start=seconds(1, 10), duration=21)
        use.crop(start=6)
        self.assertEqual(ET.fromstring(page.freeze().ncf())[0].attrib,
                         {"href": "a.mp4", "begin": "6f", "dur": "1161/1600s",
                          "source-start": "601/4000s"})
        with self.assertRaises(ValueError):
            use.source_time(seconds(7807, 8000))

    def test_trim_refuses_both_sequence_forms_before_writing(self):
        page = n.Scene(fps=24)
        inline = page.sequence(start=0, duration=24)
        ref = inline.content.sequence("a.mp4", start=0, duration=24)
        original = page.freeze()
        for use in (inline, ref):
            for fields in ({"start": 6}, {"source_start": seconds(1)}, {"duration": 18},
                           {"start": 6, "duration": 18, "source_start": seconds(1)}):
                with self.assertRaises(TypeError) as error:
                    use.trim(**fields)
                for name in ("move", "crop", "slip", "replace_window"):
                    self.assertIn(name, str(error.exception))
                self.assertEqual(page.freeze(), original)

    def test_invalid_edits_keep_the_last_success_and_validate_fields_independently(self):
        page = n.Scene(fps=24)
        use = page.sequence("a.mp4", start=0, duration=24)
        use.move(start=seconds(1, 4))
        before = page.freeze()
        for edit in (
            lambda: use.crop(), lambda: use.crop(12), lambda: use.crop(start=True),
            lambda: use.crop(end=Fraction(1)), lambda: use.crop(start=None, end=20),
            lambda: use.move(start=1.0), lambda: use.slip(seconds(1)),
            lambda: use.slip(source_start=0), lambda: use.slip(source_start=False),
            lambda: use.replace_window(start=8, duration=17),
            lambda: use.replace_window(start=8, duration=False, source_start=seconds(1)),
        ):
            with self.assertRaises(TypeError):
                edit()
            self.assertEqual(page.freeze(), before)
        for edit in (
            lambda: use.crop(start=6, end=6), lambda: use.crop(start=8, end=7),
            lambda: use.crop(start=5), lambda: use.crop(end=31), lambda: use.move(start=-1),
            lambda: use.move(start=2**32), lambda: use.crop(end=2**32),
            lambda: use.replace_window(start=3, duration=2**32, source_start=seconds(1)),
        ):
            with self.assertRaises(ValueError):
                edit()
            self.assertEqual(page.freeze(), before)
        # Sequence fields fit u32 independently. The reader owns standalone duration.
        use.replace_window(start=2**32 - 1, duration=1, source_start=seconds(99))
        self.assertEqual(use.source_time(2**32 - 1), seconds(99))
        self.assertEqual(ET.fromstring(page.freeze().ncf())[0].get("begin"), "4294967295f")

    def test_slipping_one_copy_leaves_parent_keys_mask_and_other_copy_alone(self):
        page = n.Scene(240, 100, fps=Fraction(30000, 1001))
        first = page.sequence("../take.mp4", start=seconds(2), duration=45,
                              source_start=seconds(10))
        second = page.sequence("../take.mp4", start=110, duration=seconds(1, 3),
                               gain=0, at=(7, 2), blend_mode="screen", order=2)
        first.gain.linear([(seconds(2), 0), (seconds(96001, 48000), 1.2)])
        first.x.hold([(60, 0), (90, 7)])
        first.mask(mode="alpha").circle(at=(30, 20), r=12, fill="white").opacity.linear(
            [(seconds(2), 0), (seconds(3), 1)]
        )
        first.backdrop_blur(2)
        second.gain.hold([(110, 1), (112, 0)])
        second.order.linear([(110, 2), (115, -1)])
        original = page.freeze()
        a, b = ET.fromstring(original.ncf())
        self.assertEqual(a.attrib, {"href": "../take.mp4", "begin": "2s", "dur": "45f",
                                    "source-start": "10s"})
        self.assertEqual(a.find("animate[@attributeName='gain']")[1].get("time"),
                         "96001/48000s")
        self.assertEqual(a.find("mask/shape/animate/key").get("time"), "2s")
        self.assertEqual(a.find("backdrop-filter/blur").get("sigma"), "2")
        self.assertEqual(b.attrib, {"href": "../take.mp4", "begin": "110f", "dur": "1/3s",
                                    "source-start": "0s", "gain": "0", "order": "2",
                                    "translate-x": "7", "translate-y": "2",
                                    "blend-mode": "screen"})
        self.assertFalse(hasattr(first, "content"))
        first.slip(source_start=seconds(41, 4))
        self.assertEqual(page.freeze().ncf(), original.ncf().replace(
            b'source-start="10s"', b'source-start="41/4s"'))
        second.replace_window(start=seconds(7), duration=9, source_start=seconds(0))
        changed = ET.fromstring(page.freeze().ncf())[1]
        self.assertEqual((changed.get("begin"), changed.get("dur")), ("7s", "9f"))
        self.assertEqual(changed.find("animate/key").get("frame"), "110")

    def test_inline_content_inherits_rate_and_geometry_but_owns_its_timeline(self):
        page = n.Scene(200, 150, fps=25)
        line = page.group().line((15, 25), (60, 15))
        window = line.attached(vertex=0).sequence(start=10, duration=25, source_start=seconds(1))
        window.vertex.linear([(10, 0), (20, 1)])
        with self.assertRaisesRegex(ValueError, "inline sequence"):
            page.freeze()
        child = window.content.group().sequence("./child.nothing", start=seconds(1), duration=20)
        child.locate(vertex=0.5)
        with self.assertRaisesRegex(ValueError, "25 fps"):
            child.gain.linear([(25, 0), (seconds(1), 1)])
        child.gain.linear([(25, 0), (seconds(3, 2), 1)])
        window.content.sequence("sfx.wav", start=30, duration=seconds(1, 4))
        saved = ET.fromstring(page.freeze().ncf()).find("group/shape/sequence")
        self.assertIsNone(saved.get("href"))
        self.assertEqual(saved.get("vertex"), "0")
        self.assertEqual(saved.find("animate/key").get("frame"), "10")
        self.assertEqual(saved.find("group/sequence").get("vertex"), "0.5")
        self.assertEqual(saved.find("group/sequence/animate/key").get("frame"), "25")
        self.assertEqual(saved.find("sequence").get("href"), "sfx.wav")

    def test_invalid_sources_and_windows_do_not_create_partial_placements_or_keys(self):
        with self.assertRaisesRegex(ValueError, "fps"):
            n.Scene(20, 20).sequence("v.mp4", start=seconds(0), duration=seconds(1))
        page = n.Scene(20, 20, fps=24)
        take = page.sequence("v.mp4", start=0, duration=12)
        track = take.gain.hold([(0, 0), (seconds(1, 4), 1)])
        before = page.freeze()
        for options in (
            {"href": ""}, {"href": "file:///a.mp4"}, {"href": "/temp/a.nothing"},
            {"href": "x\x00a.wav"}, {"href": "./"}, {"href": 1}, {"href": "C:/a.mov"},
            {"start": 1.1}, {"duration": 0}, {"duration": seconds(0)}, {"start": False},
            {"source_start": 4}, {"source_start": Fraction(1, 3)}, {"gain": -1},
            {"gain": float("nan")}, {"blend_mode": "pass-through"}, {"order": True},
        ):
            with self.subTest(options=options), self.assertRaises((TypeError, ValueError)):
                page.sequence(**({"href": "x", "start": 0, "duration": 1} | options))
            self.assertEqual(page.freeze(), before)
        with self.assertRaisesRegex(TypeError, "seconds"):
            take.replace_window(start=8, duration=17, source_start=0)
        with self.assertRaisesRegex(ValueError, "duration"):
            take.replace_window(start=8, duration=seconds(0), source_start=seconds(0))
        with self.assertRaisesRegex(ValueError, "sequence.gain key at time 1/4s"):
            track.set_key(at=seconds(1, 4), value=-1)
        self.assertEqual(page.freeze(), before)


class CheckedPlacementTests(TestCase):
    def test_shot_and_composition_keep_frame_windows_with_independent_gain_and_mask(self):
        fps = Fraction(24000, 1001)
        page = n.Scene(12, 12, fps=fps, background="white")
        shot = Shot("shot", page.freeze(), frames=60)
        film = Composition(12, 12, fps=fps)
        first = film.place(shot, start=0, duration=24, source_start=12, gain=0.7)
        second = film.place(shot, start=24, duration=24)
        with self.assertRaisesRegex(ValueError, "fps"):
            first.gain.linear([(12, 0), (seconds(1001, 2000), 1)])
        first.gain.linear([(0, 0), (12, 1)])
        first.locate(u=0.25)
        first.mask().circle(at=(1, 1), r=5)
        a, b = ET.fromstring(film.files()["main.nothing"])
        self.assertEqual(a.get("source-start"), "1001/2000s")
        self.assertEqual(a.get("gain"), "0.7")
        self.assertIsNotNone(a.find("mask/shape/circle"))
        self.assertIsNone(b.get("gain"))
        self.assertIsNone(b.find("mask"))
        with self.assertRaisesRegex(ValueError, "unmodified"):
            film.dissolve(first, second, frames=4)

    def test_dissolves_guard_preexisting_handles_and_all_background_keys(self):
        page = n.Scene(20, 20, fps=24, background="white")
        clean = Shot("clean", page.freeze(), frames=40)
        page.background.hold([(0, "white"), (24, "#11111100")])
        transparent = Shot("transparent", page.freeze(), frames=40)
        film = Composition(20, 20, fps=24)
        a = film.place(clean, start=0, duration=12)
        b = film.place(clean, start=12, duration=12, source_start=4)
        c = film.place(transparent, start=24, duration=12, source_start=4)
        gain, order = b.gain, b.order
        film.dissolve(a, b, frames=4)
        before = film.files()
        with self.assertRaisesRegex(ValueError, "opaque"):
            film.dissolve(b, c, frames=4)
        for prop in (gain, order):
            with self.assertRaisesRegex(ValueError, "dissolve"):
                prop.linear([(0, 0), (24, 1)])
        with self.assertRaisesRegex(ValueError, "dissolve"):
            b.locate(u=0)
        with self.assertRaisesRegex(ValueError, "dissolve"):
            b.mask().circle(at=(0, 0), r=1)
        self.assertEqual(film.files(), before)
        film.dissolve(a, b, frames=0)
        gain.linear([(0, 0), (24, 1)])
