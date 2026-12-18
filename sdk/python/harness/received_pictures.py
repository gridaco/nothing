"""Check saved revisions on scratch copies with the installed editor and strict player."""

import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from xml.etree import ElementTree as ET

from nothing.editor import ConcurrentEditError, Project
from nothing import Scene
from nothing.delivery import deliver, inspect
from nothing.edit import Composition, Shot, controls
from nothing.timeline import Timeline

from playback import sample as pictures
from test_received import ART, CARD, COPY, INDEX, read_card, rebuild, reviewed, suggest

CLI = os.environ["N4_BIN"]


def button(mode, center=916, width=210, tip=972):
    """Crop the walkthrough. Keep the original coordinates inside the window."""
    scene = Scene(480, 160, fps=24, background="white")
    window = scene.group(at=(-640, -500))
    control = window.group(name="button", at=(center, 576))
    # Square corners isolate position from antialiasing of the host's rounded edge.
    box = control.rect(at=(0, 0), width=width, height=58, fill="#4432C8FF")
    if mode == "bounds":
        origin = box.attached(u=1, v=0.5).group(at=(-49, 11))
    elif mode == "group":
        origin = control.group(at=(56, 11))
    elif mode == "follow":
        receiver = window.group()
        receiver.follow(control)
        origin = receiver.group(at=(56, 11))
    elif mode == "fixed":
        origin = window.group(at=(tip, 587))
    else:
        raise ValueError(mode)
    cursor = origin.group()
    cursor.x.linear([(88, -80), (96, 0), (100, 0), (108, 56)], fill="freeze")
    cursor.y.linear([(88, -40), (96, 0), (100, 0), (108, 24)], fill="freeze")
    cursor.path("M0 0 L3 25 L9 19 L14 28 L19 25 L14 16 L23 15 Z", fill="#171924FF")
    return scene.freeze().ncf()


def revise(project, key, path, attribute, value):
    scene = Project.open(project).scene(key)
    scene.set_attribute(path, attribute, value)
    scene.validate()
    if not scene.write() or scene.write():
        raise AssertionError("Expected one change and an unchanged retry")


class Button(unittest.TestCase):
    def test_press_scales_the_group_but_only_moves_a_pivot_follower(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "press.nothing"

            def pressed(mode):
                path.write_bytes(button(mode, center=836, tip=892))
                (key,) = Project.open(path).scenes
                revise(path, key, [0, 0], "scale-x", "0.953")
                return pictures(path, [96])[0]

            reference = pressed("fixed")
            self.assertTrue(pressed("follow") == reference)
            self.assertFalse(pressed("group") == reference)

    def test_translation_then_resize_around_the_same_center(self):
        frames = [96, 88, 95, 97, 100, 104, 96]
        with TemporaryDirectory() as tmp:
            saved = Path(tmp) / "button.nothing"
            reference = Path(tmp) / "reference.nothing"
            for mode in ("fixed", "group", "follow", "bounds"):
                saved.write_bytes(button(mode))
                before = saved.read_bytes()
                (key,) = Project.open(saved).scenes
                for width, path, attribute, value, x in (
                    (210, [0, 0], "translate-x", "836", 892),
                    (290, [0, 0, 0, 0], "width", "290", 932 if mode == "bounds" else 892),
                ):
                    with self.subTest(mode=mode, width=width):
                        revise(saved, key, path, attribute, value)
                        before = before.replace(b'translate-x="916"', b'translate-x="836"')
                        if width == 290:
                            before = before.replace(b'width="210"', b'width="290"')
                        self.assertEqual(saved.read_bytes(), before)
                        reference.write_bytes(
                            button("fixed", 836, width, 972 if mode == "fixed" else x)
                        )
                        actual = pictures(saved, frames)
                        expected = pictures(reference, frames)
                        self.assertFalse(actual[0] == actual[1], "cursor stopped moving")
                        self.assertTrue(actual == expected, "the saved cursor lost its target")
                        if mode == "fixed" and width == 210:
                            reference.write_bytes(button("fixed", 836, width, 892))
                            self.assertFalse(actual[0] == pictures(reference, [96])[0])


class Route(unittest.TestCase):
    def test_one_row_in_a_reused_child_still_has_two_readers(self):
        card = read_card()
        pink = card[ART].replace(b"#F9DE6680", b"#F5B8FF80")

        def play(shared):
            # Both parents show the same edit. Only the second return should change.
            film = Timeline(800, 450, fps=24)
            film.place("loop", start=0, duration=96)
            film.place("loop" if shared else "alternate", start=96, duration=96)
            cuts = (
                {"loop": rebuild(COPY)}
                if shared
                else {"loop": rebuild(), "alternate": rebuild(COPY)}
            )
            files = card | film.files(timelines=cuts) | {COPY: pink}
            with TemporaryDirectory() as tmp:
                project = Path(tmp) / "outer"
                deliver(project, files, executable=CLI)
                uses = inspect(project, executable=CLI).uses(COPY)
                self.assertEqual([u.start for u in uses], [52, 148] if shared else [148])
                return pictures(project, [30, 60, 126, 156])

        shared = play(True)
        gold, pink_frame = shared[:2]
        self.assertFalse(gold == pink_frame)
        self.assertTrue(shared == (gold, pink_frame, gold, pink_frame))
        self.assertTrue(play(False) == (gold, gold, gold, pink_frame))

    def test_reopen_after_each_edit(self):
        frames = [30, 60, 52, 43, 44, 91, 92, 30]
        card = read_card()
        (use,) = (
            p for p in inspect(CARD, executable=CLI).placements if p.path == "V2:route.nothing@52"
        )
        self.assertEqual((use.source, use.start, use.end, use.source_start), (ART, 52, 92, 14))
        with TemporaryDirectory() as tmp:
            project = Path(tmp) / "film"
            copy = reviewed(card, suggest(card), read_card())
            deliver(project, copy, also=("thumbnail.nothing",), executable=CLI)
            original = pictures(CARD, frames)
            self.assertTrue(original[0] == original[1] == original[-1])
            self.assertTrue(pictures(project, frames) == original)
            thumbnail = project / "thumbnail.nothing"
            cover = pictures(thumbnail, [22])

            def paint(layer, color):
                before = (project / COPY).read_bytes()
                revise(project, COPY, [0, 4, 1, layer, 0], "color", color)
                old = (b"#F39347FF", b"#F9DE6680")[layer]
                self.assertEqual((project / COPY).read_bytes(), before.replace(old, color.encode()))
                return pictures(project, frames)

            pink = paint(1, "#F5B8FF80")
            self.assertTrue(pictures(thumbnail, [22]) == cover)
            points = ET.fromstring(card[ART]).find("shape/polyline").get("points")
            revise(project, ART, [0, 0], "points", points.replace("308,211", "308,164"))
            bent = pictures(project, frames)
            new_cover = pictures(thumbnail, [22])
            self.assertFalse(new_cover == cover)
            blue = paint(0, "#50A4FFFF")
            self.assertEqual(
                (project / ART).read_bytes(), card[ART].replace(b"308,211", b"308,164")
            )
            self.assertEqual((project / INDEX).read_bytes(), rebuild(COPY).index())
            for name in ("thumbnail.nothing", "map.nothing"):
                self.assertEqual((project / name).read_bytes(), card[name])
            # Compare each entry to its own baseline. The cover nests both layers in sequences.
            self.assertTrue(pictures(thumbnail, [22]) == new_cover)
            for f, a, b, c, d in zip(frames, original, pink, bent, blue, strict=True):
                self.assertEqual(a != b, 52 <= f < 92, f"first paint at {f}")
                self.assertEqual(b != c, 8 <= f < 44, f"waypoint at {f}")
                self.assertEqual(c != d, 52 <= f < 92, f"second paint at {f}")


def portraits(mode):
    """An overlapping blink. Delay only the middle reply on the right."""

    def eyes(name, starts, split=False):
        scene = Scene(64, 64, fps=24, background="white")
        eye = scene.group(at=(32, 32))
        eye.circle(at=(0, 0), r=20, fill="#171924FF")
        for action, cues in (
            [("blink", (20, 54)), ("reply", (28,))] if split else [("blink", starts)]
        ):
            blink = scene.action(action, duration=12)
            blink.linear(
                eye.scale_y, [(0, 1), (3, 0.1), (7, 0.2), (12, 1)], overlap=action == "reply"
            )
            for cue in cues:
                blink.play(start=cue)
        return Shot(name, scene.freeze(), frames=72)

    shot = eyes("eyes", (20, 28, 54), mode == "split")
    film = Composition(128, 64, fps=24)
    film.place(shot, start=0, duration=72)
    other = eyes("later", (20, 34, 54)) if mode == "reference" else shot
    right = film.place(other, start=0, duration=72, at=(64, 0))
    if mode != "reference":
        right.delay("reply" if mode == "split" else "blink", frames=6)
    return film.files()


class Direction(unittest.TestCase):
    def test_declaring_a_camera_and_cutting_to_it_are_independent(self):
        scene = Scene(160, 90, fps=24)
        sign = scene.group()
        sign.circle(at=(55, 33), r=5, fill="red")
        action = scene.action("detail", duration=8)
        action.linear(sign.x, [(0, 0), (8, 20)])
        action.play(start=0)
        scene.camera("wide")
        first = scene.freeze()
        close = scene.camera("detail", zoom=2)
        unused = scene.freeze()
        scene.cut(to=close, at=4)
        cut = scene.freeze()
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "sign.nothing"
            samples = []
            for drawing in (first, unused, cut):
                path.write_bytes(drawing.ncf())
                cameras = [view.attrib["id"] for view in ET.parse(path).findall("camera")]
                self.assertEqual(cameras, ["wide"] if drawing is first else ["wide", "detail"])
                self.assertEqual(controls(path), controls(first))
                self.assertEqual(controls(path).actions, ("detail",))
                samples.append(pictures(path, [4, 3, 7, 4]))
        before, declared, selected = samples
        self.assertTrue(before == declared)
        changed = [a != b for a, b in zip(declared, selected, strict=True)]
        self.assertEqual(changed, [True, False, True, True])

    def test_one_action_is_not_one_play(self):
        def play(mode):
            with TemporaryDirectory() as tmp:
                for name, data in portraits(mode).items():
                    (Path(tmp) / name).write_bytes(data)
                return pictures(Path(tmp) / "main.nothing", [*range(72), 34, 28])

        expected = play("reference")
        self.assertTrue(expected == play("split"))
        delayed = play("whole")
        for frame in (23, 57):
            self.assertFalse(expected[frame] == delayed[frame], f"missed shared blink at {frame}")


class Repair(unittest.TestCase):
    def test_stale_preview_and_repeat(self):
        # Checkout comparison code, through the installed wheel's single-scene writer.
        from revision import Revision
        from test_repair import missing_shadow, restore_shadow

        expected, damaged, record = missing_shadow()
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "map.nothing"
            path.write_bytes(damaged)

            def preview():
                before = Revision.read(path)
                return before.propose(restore_shadow(before.data, record))

            for changed in (True, False):
                stale = preview()
                stale.check()
                path.write_bytes(path.read_bytes() + b"\n")
                latest = path.read_bytes()
                with self.assertRaises(ConcurrentEditError):
                    stale.save()
                self.assertEqual(path.read_bytes(), latest)
                inode = path.stat().st_ino
                self.assertIs(preview().save(), changed)
                if not changed:
                    self.assertEqual(path.stat().st_ino, inode)
                self.assertEqual(path.read_bytes(), expected + (b"\n" if changed else b"\n\n"))
