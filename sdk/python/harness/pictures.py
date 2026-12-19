"""Strictly compare the animation with a frame-by-frame reference on Metal."""

from collections import UserList
import os
import unittest

from nothing import Scene, render
from nothing.recipes import cue, during, vertex_progress

from last_train import GOLD, WHITE, sign
from playback import sample
from test_handles import light, signal
from test_route import return_trip
from test_windows import compare_half_frame

FRAMES = [*range(31), 16, 11, 12, 18, 16]


def reference(full, interrupted):
    # Evaluate the brief directly in scene frames. No visibility gate,
    # interpolation, cue helper, scheduling plan or exposure sheet.
    scene = Scene(480, 144, fps=24, background="#102038FF")
    line = scene.text("Last", at=(32, 85), font="Avenir Next", size=52, weight=700, fill="white")
    word = line.span(" train", fill="white")
    colors = []
    levels = []
    for f in range(31):
        shown = 4 <= f < 28 and not (interrupted and 12 <= f < 16)
        opacity = min((f - 4) / (full - 4), 1, (30 - f) / 4) if shown else 0
        levels.append((f, opacity))
        colors.append((f, "#FFB741FF" if 8 <= f < 18 else "white"))
    line.opacity.hold(levels, fill="freeze")
    word.fill.hold(colors, fill="freeze")
    return scene.freeze()


class RoutePictures(unittest.TestCase):
    def test_pause_and_return_stay_on_the_dock_after_two_reroutes(self):
        times = (0, 8, 14, 22, 30, 42)
        original = [(20, 30), (50, 30), (50, 30), (50, 70), (50, 30), (100, 30)]
        moved = [(20, 30), (80, 30), (80, 30), (80, 90), (80, 30), (100, 30)]
        extended = [*moved[:-1], (120, 30)]

        def draw(points):
            page = Scene(264, 120, fps=24)
            route = page.group(scale=(2, 1)).polyline(points)
            stripe = route.stroke("red", width=3, join="round", end=0)
            return page, route, stripe

        page, route, stripe = draw(original)
        tip = route.attach()
        tip.circle(at=(0, 0), r=4, fill="white")
        keys = list(zip(times, vertex_progress(original), strict=True))
        trim = stripe.end.linear(keys, fill="freeze")
        travel = tip.along.linear(keys, fill="freeze")

        def reroute(points):
            revised = list(zip(times, vertex_progress(points), strict=True))
            route.set_points(points)
            for frame, value in revised:
                trim.set_key(frame=frame, value=value)
                travel.set_key(frame=frame, value=value)

        saved = page.freeze()
        with self.assertRaisesRegex(ValueError, "zero length"):
            reroute([moved[1]] * len(moved))
        self.assertEqual(page.freeze(), saved)
        frames = [8, 11, 14, 16, 22, 30, 42, 0, 30, 8]
        for points, total in ((moved, 200), (extended, 220)):
            reroute(points)
            # Independent marker keyed by visit number. The stripe still needs
            # local distances, even under the horizontally stretched parent.
            clean, path, ink = draw(points)
            visits = path.at_vertex(0)
            visits.circle(at=(0, 0), r=4, fill="white")
            visits.vertex.linear(list(zip(times, range(len(times)), strict=True)), fill="freeze")
            stops = [distance / total for distance in (0, 60, 60, 120, 180, total)]
            ink.end.linear(list(zip(times, stops, strict=True)), fill="freeze")
            actual, expected = (
                render(d.freeze(), frames=frames, executable=os.environ["N4_BIN"])
                for d in (page, clean)
            )
            self.assertTrue(actual == expected, points)
            self.assertTrue(actual[0] == actual[1] == actual[2])
            self.assertFalse(actual[0] == actual[5], "the stripe must show the return trip")

    def test_detour_keeps_the_traveler_on_the_line(self):
        frames = UserList([*range(13), 12, 6, 0, 7, 6])
        for drawing, bend in zip(return_trip(), (30, 18, 24), strict=True):
            page = Scene(160, 90, fps=24, background="#10233CFF")
            route = page.polyline([(140, 60), (80, bend), (20, 60)])
            route.stroke("#7BD8D1FF", width=3, join="round", cap="round")
            dot = page.circle(at=(0, 0), r=5, fill="#FF8747FF")
            # Independently set each position, including the arrival and backward seeks.
            dot.x.hold([(f, 140 - 10 * f) for f in range(13)], fill="freeze")
            dot.y.hold(
                [(f, bend + abs(f - 6) * (60 - bend) // 6) for f in range(13)], fill="freeze"
            )
            actual = render(drawing, frames=frames, executable=os.environ["N4_BIN"])
            expected = render(page.freeze(), frames=tuple(frames), executable=os.environ["N4_BIN"])
            self.assertEqual(len(set(expected)), 13)
            for frame, left, right in zip(frames, actual, expected, strict=True):
                self.assertTrue(left == right, (bend, frame))


class PlacementPictures(unittest.TestCase):
    def test_half_frame_crop(self):
        compare_half_frame(self, sample)


class LightPictures(unittest.TestCase):
    def test_the_same_hold_can_play_once_or_on_every_hop(self):
        cli = os.environ["N4_BIN"]
        stills = {
            x: render(light(x)[0].freeze(), frames=[0], executable=cli)[0]
            for x in (24, 60, 72, 104, 120)
        }
        self.assertEqual(len(set(stills.values())), 5)
        frames = [30, 6, 54, 7, 8, 29, 31, 30]
        for local, positions in (
            (False, [120, 60, 120, 60, 24, 104, 104, 120]),
            (True, [60, 24, 60, 24, 24, 60, 60, 60]),
        ):
            page, _, bounce, again = signal(local=local)
            first = page.freeze()
            bounce.set_key(frame=6, value=72)
            again.retime(start=54)
            actual = render(first, frames=frames, executable=cli)
            for frame, picture, x in zip(frames, actual, positions, strict=True):
                self.assertTrue(picture == stills[x], (local, frame, x))
            retake = render(page.freeze(), frames=[60, 54, 30, 6, 60], executable=cli)
            expected = [60, 60, 60, 24, 60] if local else [72, 24, 72, 60, 72]
            self.assertTrue(retake == tuple(stills[x] for x in expected), local)


class SignPictures(unittest.TestCase):
    def test_edit_the_original_after_another_author_adds_a_flash(self):
        mint = "#70F7CFFF"
        frames = [*range(31), 16, 13, 8, 19, 22, 8]

        def pictures(drawing):
            return render(drawing, frames=frames, executable=os.environ["N4_BIN"])

        def build(*, explicit, start):
            scene = Scene(272, 80, fps=24, background="#102038FF")
            if explicit:
                gate = scene.group(opacity=0)
                opening = gate.opacity.hold([(4, 1), (28, 0)], fill="freeze")
            else:
                gate = during(scene, start=4, end=28)
                opening = gate.opacity
            line = gate.text(
                "Last", at=(12, 53), font="Avenir Next", size=44, weight=700, fill=WHITE
            )
            fade = line.opacity.linear([(4, 0), (8, 1), (26, 1), (30, 0)], fill="freeze")
            if explicit:
                word = line.span(" train", fill=WHITE)
                ink = word.fill.hold([(8, GOLD), (18, WHITE)], fill="freeze")
            else:
                word = cue(line, " train", start=8, end=18, active=GOLD, idle=WHITE)
                ink = word.fill
            flash = word.fill.hold([(start, "red"), (16, "red")], overlap=True)
            dim = gate.opacity.hold([(19, 0), (22, 0)], overlap=True)
            original = scene.freeze()
            if explicit:
                ink.set_key(frame=8, value=mint)
                mint_sign = scene.freeze()
                opening.set_key(frame=4, value=0.75)
                self.assertNotEqual(scene.freeze(), mint_sign)
                opening.set_key(frame=4, value=1)
                self.assertEqual(scene.freeze(), mint_sign)
            else:
                # Saving a property before lending the child saves no selector.
                with self.assertRaisesRegex(ValueError, "multiple"):
                    ink.set_key(frame=8, value=mint)
                with self.assertRaisesRegex(ValueError, "multiple"):
                    opening.set_key(frame=4, value=0.75)
                self.assertEqual(scene.freeze(), original)
                word.fill.hold([(8, mint), (18, WHITE)], overlap=True)
            flash.set_key(frame=start, value="#FF66B9FF")
            dim.set_key(frame=19, value=0.5)
            fade.set_key(frame=8, value=0.75)
            return original, scene.freeze()

        for start in (13, 8):
            before, revised = build(explicit=True, start=start)
            same, covered = build(explicit=False, start=start)
            self.assertEqual(before, same)
            self.assertNotIn(GOLD.encode(), revised.ncf())
            self.assertIn(GOLD.encode(), covered.ncf())
            # Covering gold with a third hold hides a simultaneous flash.
            # A later flash still wins. Check both sides of each release.
            shown, patched = pictures(revised), pictures(covered)
            self.assertEqual(len(shown), len(frames))
            self.assertNotEqual(shown[15], shown[16])
            self.assertNotEqual(shown[19], shown[22])
            for f, a, b in zip(frames, shown, patched, strict=True):
                self.assertEqual(a != b, start == 8 and 8 <= f < 16, (start, f))

    def test_openings_and_fade(self):
        cli = os.environ["N4_BIN"]
        for interrupted, full in ((False, 8), (True, 8), (True, 20)):
            with self.subTest(interrupted=interrupted, full=full):
                openings = [(4, 12), (16, 28)] if interrupted else [(4, 28)]
                drawing = sign(openings=openings, full=full)
                actual = render(drawing, frames=FRAMES, executable=cli)
                # A temporary interruption should release to the original
                # visibility interval without restarting the child's fade.
                scene = Scene(480, 144, fps=24, background="#102038FF")
                gate = during(scene, start=4, end=28)
                if interrupted:
                    gate.opacity.hold([(12, 0), (16, 0)], overlap=True)
                line = gate.text("Last", at=(32, 85), font="Avenir Next",
                                 size=52, weight=700, fill=WHITE)
                line.opacity.linear([(4, 0), (full, 1), (26, 1), (30, 0)], fill="freeze")
                cue(line, " train", start=8, end=18, idle=WHITE, active=GOLD)
                resumed = render(scene.freeze(), frames=FRAMES, executable=cli)
                expected = render(reference(full, interrupted), frames=FRAMES, executable=cli)
                self.assertEqual(len(actual), len(FRAMES))
                self.assertFalse(actual[16] == actual[0], "caption never resumed")
                self.assertFalse(actual[17] == actual[18], "highlight did not end")
                for frame, left, right, released in zip(FRAMES, actual, expected, resumed, strict=True):
                    self.assertTrue(left == right, f"different picture at frame {frame}")
                    self.assertTrue(released == right, f"different interruption at frame {frame}")
