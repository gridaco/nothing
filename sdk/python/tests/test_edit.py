"""Inspect authored source references, placement clocks and parent tracks."""

from dataclasses import FrozenInstanceError
from fractions import Fraction
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds
from nothing.edit import Composition, Shot


def shot(name, frames=54, *, fps=24, background="white", width=160):
    scene = n.Scene(width, 90, fps=fps, background=background)
    scene.camera("wide")
    scene.camera("close", zoom=2)
    scene.cut(to=scene.camera("return"), at=6)
    scene.group().x.linear([(0, 17), (50, 100)], fill="freeze")
    return Shot(name, scene.freeze(), frames=frames)


def cut(*, available=54, source_start=6, fps=24):
    film = Composition(160, 90, fps=fps)
    day = shot("day", available, fps=fps)
    night = shot("night", fps=fps, background="#102030ff")
    left = film.place(day, start=0, duration=48)
    right = film.place(night, start=48, duration=48, source_start=source_start)
    return film, left, right


def window(node):
    return node.get("begin"), node.get("dur"), node.get("source-start")


class MaskTests(TestCase):
    path = "M-12 8 L-12 0 Q0 -18 12 0 C12 3 14 5 12 8Z"

    def test_an_opening_stays_in_paint_order_and_moves_without_its_contents(self):
        film = Composition(160, 90, fps=24)
        film.place(shot("base"), start=0, duration=48)
        group = film.masked(self.path, at=(40, 45), scale=(2, 1), rotation=10)
        move = group.mask.x.linear([(4, 40), (42, 120)], fill="freeze")
        a = group.place(shot("first"), start=4, duration=36, source_start=6, at=(-4, 0))
        film.place(shot("above"), start=0, duration=48)
        group.place(shot("second"), start=14, duration=34, source_start=12)
        a.x.hold([(4, -4), (10, 20)])
        before = film.files()
        root = ET.fromstring(before["main.nothing"])
        base, layers, above = root
        self.assertEqual([base.get("href"), above.get("href")],
                         ["./base.nothing", "./above.nothing"])
        self.assertEqual(layers.tag, "group")
        self.assertEqual(layers.attrib, {"blend-mode": "normal"})
        mask, first, second = layers
        self.assertEqual(len(root.findall(".//mask")), 1)
        self.assertEqual(mask.get("type"), "geometry")
        shape, = mask
        self.assertEqual(shape.find("path").get("d"), self.path)
        self.assertIsNone(shape.find("fill"))
        self.assertEqual([shape.get(k) for k in ("translate-x", "translate-y",
                                                "scale-x", "scale-y", "rotate")],
                         ["40", "45", "2", "1", "10"])
        self.assertEqual(shape.find("animate").get("attributeName"), "translate-x")
        self.assertEqual(window(first), ("4f", "36f", "1/4s"))
        self.assertEqual(window(second), ("14f", "34f", "1/2s"))
        self.assertEqual(first.find("animate/key").get("frame"), "4")
        move.set_key(frame=42, value=90)
        after = film.files()
        self.assertEqual(after.pop("main.nothing"), before.pop("main.nothing").replace(
            b'frame="42" value="120"', b'frame="42" value="90"'))
        self.assertEqual(before, after)

    def test_the_painted_path_uses_its_own_color_and_opacity(self):
        film = Composition(160, 90, fps=24)
        plate = shot("plate")
        for mode in ("alpha", "luminance"):
            group = film.masked(self.path, mode=mode, fill="#80808080")
            group.mask.opacity.linear([(0, 1), (12, 0)])
            group.place(plate, start=0, duration=24)
        root = ET.fromstring(film.files()["main.nothing"])
        self.assertEqual([m.get("type") for m in root.findall("group/mask")],
                         ["alpha", "luminance"])
        for owner in root:
            shape = owner.find("mask/shape")
            self.assertEqual(shape.find("fill/paint/solid").get("color"), "#80808080")
            self.assertEqual(shape.find("animate").get("attributeName"), "opacity")
            self.assertIsNone(owner.find("sequence/animate"))

    def test_bad_paths_and_unused_paint_controls_leave_no_group_or_track(self):
        film = Composition(160, 90, fps=24)
        opening = film.masked(self.path)
        opening.place(shot("plate"), start=0, duration=24)
        before = film.files()
        for invalid in ({"path": "M0 0 L1 1"}, {"path": "M1 Z"}, {"path": None},
                        {"mode": "inverse"}, {"mode": "alpha"}, {"mode": "luminance"},
                        {"fill": "red"}, {"mode": "alpha", "fill": "#ffffff"},
                        {"at": (False, 0)}, {"scale": 2}, {"rotation": float("nan")}):
            with self.subTest(invalid=invalid), self.assertRaises((TypeError, ValueError)):
                film.masked(**({"path": self.path} | invalid))
        with self.assertRaisesRegex(ValueError, "opacity"):
            opening.mask.opacity.hold([(0, 0), (12, 1)])
        self.assertEqual(film.files(), before)

    def test_two_mattes_share_one_file_with_separate_clocks_and_no_visible_copy(self):
        rate = Fraction(30000, 1001)
        film = Composition(160, 90, fps=rate)
        source = shot("source", fps=rate, width=100, background=None)
        a = film.matte(source, mode="alpha", start=3, duration=20, source_start=5)
        a.place(shot("lower", fps=rate), start=0, duration=48)
        film.place(shot("between", fps=rate), start=6, duration=30)
        b = film.matte(source, mode="luminance", start=6, duration=28, source_start=15,
                       at=(8, 10), scale=(1, 2), rotation=6, opacity=0.8)
        b.mask.y.linear([(6, 10), (28, 30)])
        b.place(shot("upper", fps=rate), start=4, duration=40)
        files = film.files()
        self.assertEqual(files["source.nothing"], source.drawing.ncf())
        self.assertEqual(len(files), 5)
        root = ET.fromstring(files["main.nothing"])
        self.assertEqual([node.tag for node in root], ["group", "sequence", "group"])
        self.assertEqual(root[1].get("href"), "./between.nothing")
        self.assertEqual([m.get("type") for m in root.findall("group/mask")],
                         ["alpha", "luminance"])
        left, right = root.findall("group/mask/shape")
        for shape in left, right:
            self.assertEqual([child.tag for child in shape], ["rect", "sequence"])
            self.assertEqual(shape[1].get("href"), "./source.nothing")
        self.assertEqual(len(root.findall(".//sequence[@href='./source.nothing']")), 2)
        self.assertEqual(window(left[1]), ("3f", "20f", "1001/6000s"))
        self.assertEqual(window(right[1]), ("6f", "28f", "1001/2000s"))
        self.assertEqual(right[1].get("opacity"), "0.8")
        self.assertEqual(right[1].find("animate").get("attributeName"), "translate-y")
        self.assertIsNone(left[1].find("animate"))
        self.assertEqual(film.files(), files)

    def test_all_mask_and_picture_placements_share_one_filename_and_rate_check(self):
        film = Composition(160, 90, fps=24)
        before = film.files()
        for invalid in ({"mode": "geometry"}, {"start": -1}, {"duration": 0},
                        {"source_start": 44}, {"opacity": 2}, {"scale": (0,)},
                        {"shot": shot("test", fps=25)}, {"shot": "test"}):
            options = dict(shot=shot("test"), mode="alpha", start=0, duration=12)
            with self.subTest(invalid=invalid), self.assertRaises((ValueError, TypeError)):
                film.matte(**(options | invalid))
            self.assertEqual(film.files(), before)
        group = film.matte(shot("test"), mode="alpha", start=0, duration=12)
        group.place(shot("plate"), start=0, duration=12)
        before = film.files()
        for owner in film, group:
            with self.assertRaisesRegex(ValueError, "duplicate"):
                owner.place(shot("test"), start=0, duration=12)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            film.matte(shot("plate"), mode="alpha", start=0, duration=12)
        self.assertEqual(film.files(), before)

    def test_a_dissolve_stays_inside_one_stack_and_never_borrows_from_the_matte(self):
        film = Composition(160, 90, fps=24)
        base = film.place(shot("base"), start=0, duration=24)
        group = film.matte(shot("opening"), mode="alpha", start=0, duration=24)
        above = film.place(shot("above"), start=24, duration=24, source_start=6)
        a = group.place(shot("lower"), start=0, duration=24)
        b = group.place(shot("upper"), start=24, duration=24, source_start=6)
        before = film.files()
        for owner, left, right in ((film, base, above), (film, base, b), (film, a, b),
                                   (group, base, b), (group, group.mask, b)):
            with self.assertRaises(ValueError):
                owner.dissolve(left, right, frames=8)
            self.assertEqual(film.files(), before)
        group.dissolve(a, b, frames=8)
        root = ET.fromstring(film.files()["main.nothing"])
        self.assertEqual(window(root.find("group/mask/shape/sequence")), ("0f", "24f", "0s"))
        self.assertEqual([window(s) for s in root.findall("group/sequence")],
                         [("0f", "28f", "0s"), ("20f", "28f", "1/12s")])
        group.dissolve(a, b, frames=0)
        self.assertEqual(film.files(), before)


class PlacementWindows(TestCase):
    def test_replace_window_checks_the_final_selection_and_keeps_the_live_use(self):
        page = n.Scene(160, 90, fps=24)
        page.action("wave", duration=8).play(start=0)
        source = Shot("hand", page.freeze(), frames=48)
        film = Composition(160, 90, fps=24)
        first = film.place(source, start=0, duration=24, source_start=12)
        first.delay("wave", frames=3)
        first.mask().circle(at=(8, 4), r=4)
        first.blur(1)
        gain = first.gain.linear([(0, 1), (14, 0.5)])
        again = film.place(source, start=32, duration=8)
        before = film.files()
        for options, error, field in (
            ({"duration": 0}, ValueError, "duration"),
            ({"start": -1}, ValueError, "start"),
            ({"start": 2**32 - 1}, ValueError, "placement end"),
            ({"source_start": 23}, ValueError, "source.*48"),
            ({"source_start": seconds(1)}, TypeError, "source_start"),
            ({"start": False}, TypeError, "start"),
            ({"duration": 24.0}, TypeError, "duration"),
        ):
            with self.subTest(options=options), self.assertRaisesRegex(error, f"hand.*{field}"):
                first.replace_window(**(dict(start=20, duration=26, source_start=22) | options))
            self.assertEqual(film.files(), before)
        with self.assertRaisesRegex(TypeError, "source_start"):
            first.replace_window(start=20, duration=26)
        self.assertEqual(film.files(), before)

        # Overlap is legal. The later use still paints on top, and keys stay on the parent.
        self.assertIsNone(first.replace_window(start=20, duration=26, source_start=22))
        self.assertEqual(first.source_time(45), seconds(47, 24))
        with self.assertRaises(ValueError):
            first.source_time(46)
        self.assertEqual(again.source_time(32), seconds(0))
        gain.set_key(frame=14, value=0.25)
        expected = before["main.nothing"].replace(
            b'begin="0f" dur="24f" source-start="1/2s"',
            b'begin="20f" dur="26f" source-start="11/12s"',
        ).replace(b'frame="14" value="0.5"', b'frame="14" value="0.25"')
        self.assertEqual(film.files(), {"main.nothing": expected, "hand.nothing": source.drawing.ncf()})
        self.assertEqual(window(ET.fromstring(before["main.nothing"])[0]), ("0f", "24f", "1/2s"))
        first.replace_window(start=2**32 - 2, duration=1, source_start=47)
        self.assertEqual(first.source_time(2**32 - 2), seconds(47, 24))

    def test_crop_move_and_slip_keep_exact_samples_in_composition_frames(self):
        rate = Fraction(24000, 1001)
        film = Composition(160, 90, fps=rate)
        use = film.place(shot("card", frames=48, fps=rate), start=0, duration=24, source_start=12)
        first, last = use.source_time(6), use.source_time(23)
        self.assertIsNone(use.crop(start=6))
        self.assertEqual((use.source_time(6), use.source_time(23)), (first, last))
        before = film.files()
        for error, attempt in (
            (TypeError, lambda: use.crop()),
            (TypeError, lambda: use.crop(start=None, end=10)),
            (TypeError, lambda: use.crop(start=seconds(1, 2))),
            (TypeError, lambda: use.crop(end=True)),
            (TypeError, lambda: use.move(start=False)),
            (TypeError, lambda: use.slip(source_start=seconds(1))),
            (TypeError, lambda: use.slip(1)),
            (ValueError, lambda: use.crop(start=5)),
            (ValueError, lambda: use.crop(end=25)),
            (ValueError, lambda: use.crop(start=12, end=12)),
            (ValueError, lambda: use.crop(start=13, end=12)),
            (ValueError, lambda: use.move(start=2**32 - 18)),
            (ValueError, lambda: use.slip(source_start=31)),
        ):
            with self.assertRaises(error):
                attempt()
            self.assertEqual(film.files(), before)
        self.assertIsNone(use.move(start=9))
        self.assertEqual((use.source_time(9), use.source_time(26)), (first, last))
        self.assertIsNone(use.slip(source_start=30))
        self.assertEqual(use.source_time(26), seconds(Fraction(47, rate)))
        use.crop(end=25)
        self.assertEqual(use.source_time(9), seconds(Fraction(30, rate)))
        with self.assertRaises(ValueError):
            use.source_time(25)
        use.crop(start=10, end=12)
        self.assertEqual(window(ET.fromstring(film.files()["main.nothing"])[0]),
                         ("10f", "2f", "31031/24000s"))

    def test_only_a_timed_matte_has_a_window_independent_of_its_isolated_stack(self):
        film = Composition(160, 90, fps=24)
        art = shot("mask", frames=36)
        group = film.matte(art, mode="alpha", start=0, duration=24, source_start=4)
        path = film.masked(MaskTests.path)
        for owner in (group, path, path.mask):
            for method in ("crop", "move", "slip", "replace_window"):
                self.assertFalse(hasattr(owner, method))
        left = group.place(art, start=0, duration=12)
        right = group.place(art, start=12, duration=12, source_start=4)
        group.dissolve(left, right, frames=8)
        mask = group.mask
        before = film.files()
        with self.assertRaisesRegex(ValueError, "mask.*36"):
            mask.replace_window(start=1, duration=36, source_start=1)
        self.assertEqual(film.files(), before)
        mask.replace_window(start=1, duration=32, source_start=4)
        mask.crop(start=3, end=15)
        self.assertEqual(mask.source_time(3), seconds(6, 24))
        mask.move(start=8)
        mask.slip(source_start=24)
        self.assertIs(group.mask, mask)
        self.assertEqual(mask.source_time(19), seconds(35, 24))
        self.assertEqual(film.files()["main.nothing"], before["main.nothing"].replace(
            b'begin="0f" dur="24f" source-start="1/6s"',
            b'begin="8f" dur="12f" source-start="1s"',
        ))

    def test_timing_edits_require_removing_both_dissolves_in_the_owning_stack(self):
        film = Composition(160, 90, fps=24)
        group = film.matte(shot("opening"), mode="alpha", start=0, duration=36)
        left = group.place(shot("left"), start=0, duration=12)
        middle = group.place(shot("middle", frames=36), start=12, duration=12, source_start=6)
        right = group.place(shot("right"), start=24, duration=12, source_start=4)
        group.dissolve(left, middle, frames=8)
        group.dissolve(middle, right, frames=8)
        self.assertEqual(middle.source_time(8), seconds(2, 24))
        self.assertEqual(middle.source_time(27), seconds(21, 24))

        for sides in ("left and right", "right", "left"):
            before = film.files()
            for malformed in (
                lambda: middle.crop(),
                lambda: middle.crop(start=None, end=24),
                lambda: middle.move(start=seconds(1)),
                lambda: middle.slip(source_start=False),
                lambda: middle.replace_window(start=12, duration=12),
            ):
                with self.assertRaises(TypeError):
                    malformed()
            for attempt in (
                lambda: middle.replace_window(start=12, duration=12, source_start=20),
                lambda: middle.replace_window(start=12, duration=0, source_start=20),
                lambda: middle.move(start=13),
                lambda: middle.move(start=-1),
                lambda: middle.crop(start=12, end=24),
                lambda: middle.crop(start=8),
                lambda: middle.crop(end=28),
                lambda: middle.slip(source_start=20),
                lambda: middle.slip(source_start=25),
            ):
                with self.assertRaisesRegex(ValueError, rf"middle.*{sides}.*dissolve.*frames=0"):
                    attempt()
                self.assertEqual(film.files(), before)
            if sides == "left and right":
                group.dissolve(left, middle, frames=0)
                with self.assertRaises(ValueError):
                    middle.source_time(8)
                self.assertEqual(middle.source_time(27), seconds(21, 24))
            elif sides == "right":
                group.dissolve(middle, right, frames=0)
                group.dissolve(left, middle, frames=8)
        group.dissolve(left, middle, frames=0)
        middle.move(start=13)
        with self.assertRaisesRegex(ValueError, "meet"):
            group.dissolve(left, middle, frames=8)
        middle.move(start=12)
        for head, a, b, side in ((3, left, middle, "incoming"), (21, middle, right, "outgoing")):
            middle.slip(source_start=head)
            before = film.files()
            with self.assertRaisesRegex(ValueError, f"{side} middle short by 1 frame"):
                group.dissolve(a, b, frames=8)
            self.assertEqual(film.files(), before)
        middle.replace_window(start=12, duration=12, source_start=20)
        group.dissolve(left, middle, frames=8)
        group.dissolve(middle, right, frames=8)
        self.assertEqual(middle.source_time(27), seconds(35, 24))


class EditTests(TestCase):
    def test_only_the_composition_requires_an_integer_canvas(self):
        for size in [(None, None), (160, 90.5), (2**32, 90)]:
            with self.subTest(size=size), self.assertRaises((TypeError, ValueError)):
                Composition(*size, fps=24)
        page = n.Scene(fps=24, background="white")
        shared = Shot("card", page.freeze(), frames=54)
        for width in (160, 200):
            film = Composition(width, 90, fps=24)
            left = film.place(shared, start=0, duration=48)
            right = film.place(shot("b", width=width), start=48, duration=48, source_start=6)
            film.dissolve(left, right, frames=12)
            self.assertEqual(film.files()["card.nothing"], shared.drawing.ncf())

    def test_resizing_and_removing_an_overlap_preserves_both_source_clocks(self):
        film, left, right = cut()
        original = film.files()
        self.assertEqual(set(original), {"main.nothing", "day.nothing", "night.nothing"})
        root = ET.fromstring(original["main.nothing"])
        self.assertEqual(root.attrib, {"width": "160", "height": "90", "frame-rate": "24"})
        self.assertEqual([s.tag for s in root], ["sequence", "sequence"])
        self.assertEqual([s.get("href") for s in root], ["./day.nothing", "./night.nothing"])
        self.assertEqual([window(s) for s in root], [("0f", "48f", "0s"), ("48f", "48f", "1/4s")])
        self.assertIsNone(root.find(".//animate"))
        self.assertIsNone(root.find(".//camera"))
        self.assertIsNotNone(ET.fromstring(original["day.nothing"]).find("camera"))

        film.dissolve(left, right, frames=12)
        long = film.files()
        self.assertEqual(film.files(), long)
        a, b = ET.fromstring(long["main.nothing"])
        self.assertEqual(window(a), ("0f", "54f", "0s"))
        self.assertEqual(window(b), ("42f", "54f", "0s"))
        self.assertEqual((a.get("opacity"), len(a)), ("1", 0))
        ramp, = b
        self.assertEqual(ramp.attrib, {"attributeName": "opacity", "fill": "freeze"})
        self.assertEqual([k.attrib for k in ramp], [
            {"frame": "42", "value": "0", "ease": "linear"},
            {"frame": "54", "value": "1"},
        ])

        film.dissolve(left, right, frames=6)
        short = film.files()
        a, b = ET.fromstring(short["main.nothing"])
        self.assertEqual(window(a), ("0f", "51f", "0s"))
        self.assertEqual(window(b), ("45f", "51f", "1/8s"))
        self.assertEqual([k.get("frame") for k in b[0]], ["45", "51"])
        for files in (original, short, long):
            for name in ("day.nothing", "night.nothing"):
                self.assertEqual(files[name], original[name])
            a, b = ET.fromstring(files["main.nothing"])
            for node, at_cut in ((a, 48), (b, 6)):
                frame = Fraction(node.get("source-start")[:-1]) * 24
                self.assertEqual(frame + 48 - int(node.get("begin")[:-1]), at_cut)
            self.assertEqual(int(b.get("begin")[:-1]) + int(b.get("dur")[:-1]), 96)
        film.dissolve(left, right, frames=0)
        self.assertEqual(film.files(), original)

    def test_each_shortage_names_the_side_shot_and_missing_frames_without_mutation(self):
        for options, message in [
            ({"available": 53}, "outgoing day short by 1 frame"),
            ({"source_start": 4}, "incoming night short by 2 frames"),
        ]:
            film, left, right = cut(**options)
            for previous in (0, 8):
                film.dissolve(left, right, frames=previous)
                before = film.files()
                with self.assertRaisesRegex(ValueError, f"^{message}$"):
                    film.dissolve(left, right, frames=12)
                self.assertEqual(film.files(), before)

    def test_a_shared_drawing_can_slide_and_reappear_at_a_different_in_point(self):
        rate = Fraction(30000, 1001)
        film = Composition(640, 360, fps=rate)
        art = shot("badge-7", fps=rate, background=None)
        first = film.place(art, start=4, duration=50)
        first.x.linear([(4, 640), (12, 0)], fill="freeze")
        position = [10, 20]
        inset = film.place(art, start=20, duration=34, source_start=20,
                           at=position, scale=(0.5, 0.5), rotation=3, opacity=0.8)
        position.clear()
        move = inset.y.linear([(20, 20), (34, 70)])
        inset.scale_x.hold([(20, 0.5), (34, -0.5)], fill="freeze")
        inset.scale_y.linear([(20, 0.5), (34, 1)])
        inset.rotation.linear([(20, 3), (34, 15)])
        inset.opacity.linear([(20, 0), (34, 1)])
        files = film.files()
        self.assertEqual(set(files), {"main.nothing", "badge-7.nothing"})
        self.assertEqual(files["badge-7.nothing"], art.drawing.ncf())
        parent = files["main.nothing"]
        root = ET.fromstring(parent)
        self.assertEqual(root.get("frame-rate"), "30000/1001")
        a, b = root
        self.assertEqual(a.get("href"), b.get("href"))
        self.assertEqual(window(a), ("4f", "50f", "0s"))
        self.assertEqual(window(b), ("20f", "34f", "1001/1500s"))
        names = ("translate-x", "translate-y", "scale-x", "scale-y", "rotate", "opacity")
        self.assertEqual([a.get(k) for k in names], ["0", "0", "1", "1", "0", "1"])
        self.assertEqual([b.get(k) for k in names], ["10", "20", "0.5", "0.5", "3", "0.8"])
        self.assertEqual([t.get("attributeName") for t in a], ["translate-x"])
        self.assertEqual([t.get("attributeName") for t in b], list(names[1:]))
        self.assertEqual([t[0].get("frame") for t in b], ["20"] * 5)
        self.assertEqual(b[1][0].get("ease"), "hold")
        move.set_key(frame=34, value=80)
        self.assertEqual(files["main.nothing"], parent)
        files.clear()
        self.assertEqual(film.files()["main.nothing"], parent.replace(b'value="70"', b'value="80"'))
        self.assertEqual(film.files()["badge-7.nothing"], art.drawing.ncf())

    def test_a_shot_requires_a_frozen_timed_drawing_and_positive_frame_count(self):
        scene = n.Scene(160, 90, fps=24)
        drawing = scene.freeze()
        for invalid in (scene, drawing.ncf(), n.Scene(4, 4).freeze()):
            with self.assertRaises((ValueError, TypeError)):
                Shot("test", invalid, frames=2)
        for frames in (0, -1, True, 2.0, 2**32):
            with self.assertRaises((ValueError, TypeError)):
                Shot("test", drawing, frames=frames)
        still = Shot("test", drawing, frames=2)
        with self.assertRaises(FrozenInstanceError):
            still.frames = 4
        scene.circle(at=(0, 0), r=2, fill="white")
        self.assertEqual(still.drawing.ncf(), drawing.ncf())

    def test_filenames_are_flat_portable_and_unambiguous(self):
        drawing = n.Scene(1, 1, fps=24).freeze()
        for name in ("", "main", "clip.nothing", "./foo", "/foo", "../x", "a\\b",
                     "c:x", "a/b", "A", "à", "a b", "x\n", "aux", "com1", ".",
                     "a" * 248, False):
            with self.subTest(name=name), self.assertRaises((ValueError, TypeError)):
                Shot(name, drawing, frames=2)
        film = Composition(1, 1, fps=24)
        original = Shot("take_1", drawing, frames=2)
        film.place(original, start=0, duration=1)
        before = film.files()
        for other in (Shot("take_1", drawing, frames=2), shot("take_1")):
            with self.assertRaisesRegex(ValueError, "duplicate"):
                film.place(other, start=1, duration=1)
            self.assertEqual(film.files(), before)

    def test_bad_rates_windows_and_transforms_never_add_or_reserve_a_shot(self):
        for rate in (None, False, 24.0, -1, 0, 2**32, Fraction(1, 2**32)):
            with self.assertRaises((TypeError, ValueError)):
                Composition(160, 90, fps=rate)
        film = Composition(160, 90, fps=24)
        before = film.files()
        with self.assertRaisesRegex(ValueError, "fps"):
            film.place(shot("s", fps=25), start=0, duration=2)
        art = shot("s")
        for invalid in ({"start": -1}, {"start": 2**32 - 1}, {"duration": 0},
                        {"duration": True}, {"duration": 55}, {"source_start": -1},
                        {"source_start": 53}, {"source_start": 2.5}, {"opacity": 1.01},
                        {"rotation": float("inf")}, {"at": (1,)}, {"scale": 1}):
            with self.subTest(options=invalid), self.assertRaises((ValueError, TypeError)):
                film.place(art, **({"start": 0, "duration": 2} | invalid))
            self.assertEqual(film.files(), before)
        film.place(shot("s"), start=2**32 - 3, duration=2, source_start=52)

    def test_a_dissolve_requires_one_local_cut_in_paint_order(self):
        film, left, right = cut()
        _, _, foreign = cut()
        before = film.files()
        for pair in ((right, left), (left, left), (left, foreign), ("day", right)):
            with self.assertRaises((TypeError, ValueError)):
                film.dissolve(*pair, frames=4)
        for frames in (True, -2, 2.0, 3, 98, 2**32):
            with self.assertRaises((TypeError, ValueError)):
                film.dissolve(left, right, frames=frames)
        self.assertEqual(film.files(), before)
        for start in (47, 48, 49):
            film = Composition(160, 90, fps=24)
            left = film.place(shot("a"), start=0, duration=48)
            if start == 48:
                film.place(shot("middle"), start=23, duration=1)
            right = film.place(shot("b"), start=start, duration=48, source_start=6)
            before = film.files()
            with self.assertRaises(ValueError):
                film.dissolve(left, right, frames=4)
            self.assertEqual(film.files(), before)

    def test_only_full_opaque_unmodified_placements_can_use_the_shortcut(self):
        for source, options in [(shot("b", background=None), {}),
                                (shot("b", background="#112233FE"), {}),
                                (shot("b", width=159), {}), (shot("b", width=159.5), {}),
                                (shot("b", width=160.5), {}), (shot("b"), {"at": (1, 0)}),
                                (shot("b"), {"opacity": 0.5})]:
            film = Composition(160, 90, fps=24)
            left = film.place(shot("a"), start=0, duration=48)
            right = film.place(source, start=48, duration=48, source_start=6, **options)
            before = film.files()
            with self.assertRaises(ValueError):
                film.dissolve(left, right, frames=12)
            self.assertEqual(film.files(), before)
        film, left, right = cut()
        fade = right.opacity
        film.dissolve(left, right, frames=12)
        before = film.files()
        for prop in (fade, left.x, right.rotation):
            with self.assertRaisesRegex(ValueError, "dissolve"):
                prop.linear([(42, 0), (54, 1)])
            self.assertEqual(film.files(), before)
        film.dissolve(left, right, frames=0)
        fade.linear([(48, 0), (54, 1)])
        before = film.files()
        with self.assertRaisesRegex(ValueError, "unmodified"):
            film.dissolve(left, right, frames=12)
        self.assertEqual(film.files(), before)

    def test_neighboring_dissolves_can_touch_but_never_cross(self):
        film = Composition(160, 90, fps=24)
        art = shot("same")
        a, b, c = [film.place(art, start=i, duration=8, source_start=8) for i in (0, 8, 16)]
        film.dissolve(a, b, frames=8)
        film.dissolve(b, c, frames=8)
        before = film.files()
        middle = ET.fromstring(before["main.nothing"])[1]
        self.assertEqual(window(middle), ("4f", "16f", "1/6s"))
        for pair in ((a, b), (b, c)):
            with self.assertRaisesRegex(ValueError, "crossing"):
                film.dissolve(*pair, frames=10)
            self.assertEqual(film.files(), before)
