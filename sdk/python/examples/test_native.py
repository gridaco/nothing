"""Run with a local Nothing executable, Metal and the example fonts on macOS."""

import os
from shutil import which
from contextlib import chdir
import json
import re
import runpy
import subprocess
import sys
import tempfile
import unittest
from fractions import Fraction
from pathlib import Path
from xml.etree import ElementTree as ET

import blink
import bloom
import booth
import by_air
import call
import camp
import coast
import dawn
import daystar
import delivery
import express
import gauge
import hello
import hop
import keyhole
import lift
import lucky
import lullaby
import morning
import nothing as n
from nothing.edit import Composition, Shot, controls
from nothing.recipes import cue, during, vertex_progress
from nothing.typography import measure
import orbit
import peach
import pool
import pop
import postcard
import reef
from retime import retime_second
import rise
import sent
import shelf
import sleeper
import stamps
import surprise
import toast
import twins
import twist
import vinyl
import visit
import wave_loop
from _short import save, save_scene

CLI = (os.getenv("NOTHING_BIN") or which("nothing") or "nothing")


def film_pictures(project, frames, *, fps=None):
    """Independently reopen the delivered film through the CLI."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "pictures"
        subprocess.run(
            [
                CLI,
                "render",
                project,
                "--strict",
                *(["--fps", str(fps)] if fps is not None else []),
                "--frames",
                ",".join(map(str, frames)),
                "--out",
                out,
            ],
            check=True,
            stdout=subprocess.PIPE,
        )
        receipt = json.loads((out / "receipt.json").read_bytes())
        return tuple((out / row["file"]).read_bytes() for row in receipt["frames"])


class Retakes(unittest.TestCase):
    def test_more_steam_at_two_seconds_same_start_and_arrival(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, early = Path(tmp) / "first", Path(tmp) / "early"
            save_scene(first, daystar.take())
            save_scene(early, daystar.take(early=True))
            frames = [48, 0, 12, 84, 95, 48]
            a, b = film_pictures(first, frames), film_pictures(early, frames)
            self.assertTrue(a[0] == a[-1] != b[0] == b[-1])
            self.assertTrue(a[1:-1] == b[1:-1])

    def test_the_second_robot_catches_up_at_frame_80(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, late = Path(tmp) / "first", Path(tmp) / "late"
            save(first, rise.take())
            save(late, rise.take(late=True))
            frames = [48, 0, 64, 80, 95, 48]
            a, b = film_pictures(first, frames), film_pictures(late, frames)
            self.assertTrue(a[0] == a[-1] != b[0] == b[-1])
            self.assertTrue(a[1] == b[1] and a[2] != b[2])
            self.assertTrue(a[0] == a[3] == b[3] == a[4] == b[4])

    def test_a_held_spacing_and_a_new_brush_agree_through_the_last_frame(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, dense, held = (Path(tmp) / name for name in ("first", "dense", "held"))
            lullaby.save(first)
            lullaby.save(dense, dense=True)
            sky, stars = lullaby.sky()
            stars.spacing.hold([(0, 29.5), (95, 29.5)], fill="freeze")
            save_scene(held, sky.freeze())
            (held / "spark.svg").write_bytes((first / "spark.svg").read_bytes())
            frames = [48, 0, 95, 48]
            a, b = film_pictures(first, frames), film_pictures(dense, frames)
            self.assertTrue(a[0] == a[-1] != b[0] == b[-1])
            self.assertTrue(a[1] == b[1] and a[2] != b[2])
            self.assertTrue(b == film_pictures(held, frames))


class Rigging(unittest.TestCase):
    def test_only_the_second_expression_changes_in_the_wink(self):
        with tempfile.TemporaryDirectory() as tmp:
            both, wink = Path(tmp) / "both", Path(tmp) / "wink"
            save_scene(both, peach.sticker())
            save_scene(wink, peach.sticker(wink=True))
            frames = [55, 0, 14, 44, 48, 62, 66, 94, 55]
            a, b = film_pictures(both, frames), film_pictures(wink, frames)
            for frame, x, y in zip(frames, a, b, strict=True):
                self.assertEqual(x != y, 44 < frame < 66, frame)
            self.assertTrue(b[0] == b[-1])

    def test_both_landings_match_their_cover_after_seeking_across_the_spring(self):
        with tempfile.TemporaryDirectory() as tmp:
            heavy, light = Path(tmp) / "heavy", Path(tmp) / "light"
            visit.save(heavy)
            visit.save(light, gentle=True)
            frames = [74, 0, 48, 54, 66, 96, 116, 74]
            a, b = film_pictures(heavy, frames), film_pictures(light, frames)
            self.assertTrue(a[1:4] == b[1:4])
            self.assertTrue(a[0] != b[0] and a[4] != b[4] and a[5] != b[5])
            for project, take in [(heavy, a), (light, b)]:
                cover = film_pictures(project / "thumbnail.nothing", [0])
                self.assertTrue(take[0] == take[-1] == cover[0])


class Motion(unittest.TestCase):
    def test_confirmation_moves_but_both_takes_settle_on_the_same_image(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, late = Path(tmp) / "first", Path(tmp) / "late"
            save_scene(first, sent.sent())
            save_scene(late, sent.sent(late=True))
            frames = [60, 0, 48, 92, 60]
            a, b = film_pictures(first, frames), film_pictures(late, frames)
            self.assertTrue(a[0] == a[-1] != b[0] == b[-1])
            self.assertTrue(a[1] == b[1] and a[2] != b[2] and a[3] == b[3])
            self.assertTrue(a[0] == a[3])

    def test_passenger_uses_local_time_even_on_a_nested_one_frame_cover(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, early = Path(tmp) / "first", Path(tmp) / "early"
            lift.save(first)
            lift.save(early, early=True)
            frames = [72, 30, 132, 72]
            a, b = film_pictures(first, frames), film_pictures(early, frames)
            self.assertTrue(a[0] == a[-1] and b[0] == b[-1])
            self.assertTrue(a[1] != b[1] and a[2] == b[2])
            for folder, take in [(first, a), (early, b)]:
                self.assertTrue(take[0] == film_pictures(folder / "thumbnail.nothing", [0])[0])


class Graphics(unittest.TestCase):
    def test_only_the_raised_skyline_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            high, low = Path(tmp) / "high", Path(tmp) / "low"
            save_scene(high, dawn.dawn())
            save_scene(low, dawn.dawn(peak=180))
            frames = [48, 0, 20, 95, 48]
            a, b = film_pictures(high, frames), film_pictures(low, frames)
            self.assertTrue(a[0] == a[-1] != b[0] == b[-1])
            self.assertTrue(a[1:4] == b[1:4])

    def test_only_the_visible_brush_changes_in_the_sparkle_retake(self):
        with tempfile.TemporaryDirectory() as tmp:
            original, dense = Path(tmp) / "pop", Path(tmp) / "dense"
            pop.save(original, pop.spot())
            pop.save(dense, pop.spot(spacing=48))
            frames = [48, 0, 82, 48]
            a, b = film_pictures(original, frames), film_pictures(dense, frames)
            self.assertTrue(a[0] == a[-1] != b[0] == b[-1])
            self.assertTrue(a[1:3] == b[1:3])
            self.assertTrue(a[0] == film_pictures(original / "thumbnail.nothing", [0])[0])


class Compositing(unittest.TestCase):
    def test_replace_the_sky_in_an_existing_project_and_seek_back_to_the_jump(self):
        with tempfile.TemporaryDirectory() as tmp:
            moon, dawn = Path(tmp) / "moon", Path(tmp) / "dawn"
            keyhole.save(moon, keyhole.tide())
            keyhole.save(dawn, keyhole.tide(dawn=True))
            frames = [66, 0, 34, 102, 143, 66]
            first = film_pictures(moon, frames)
            self.assertTrue(first[0] == first[-1] == film_pictures(moon / "thumbnail.nothing", [0])[0])
            (moon / "sky.nothing").write_bytes((dawn / "sky.nothing").read_bytes())
            second = film_pictures(moon, frames)
            self.assertTrue(second == film_pictures(dawn, frames))
            self.assertTrue(all(a != b for a, b in zip(first, second, strict=True)))

    def test_black_dots_change_the_edges_only_while_the_punch_is_present(self):
        with tempfile.TemporaryDirectory() as tmp:
            holes, tabs = Path(tmp) / "holes", Path(tmp) / "tabs"
            stamps.save(holes, stamps.pair())
            stamps.save(tabs, stamps.pair(mode="alpha"))
            frames = [66, 0, 13, 132, 143, 66]
            a, b = film_pictures(holes, frames), film_pictures(tabs, frames)
            for f, left, right in zip(frames, a, b, strict=True):
                self.assertEqual(left != right, f in (13, 66), f)
            self.assertTrue(a[0] == a[-1] == film_pictures(holes / "thumbnail.nothing", [0])[0])

    def test_half_coverage_is_applied_after_the_two_pictures_overlap(self):
        path = "M0 0 L32 0 L32 32 L0 32Z"

        def render(folder, colors, *, separate=False):
            film = Composition(32, 32, fps=24)
            for i, color in enumerate(colors):
                if i == 0 or separate:
                    group = film.masked(path, mode="alpha", fill="#FFFFFF80")
                page = n.Scene(32, 32, fps=24, background=color)
                group.place(Shot(f"color-{i}", page.freeze(), frames=1), start=0, duration=1)
            folder.mkdir()
            for name, data in film.files().items():
                (folder / name).write_bytes(data)
            return film_pictures(folder / "main.nothing", [0])[0]

        with tempfile.TemporaryDirectory() as tmp:
            colors = ["red", "#0000FFFF"]
            top = render(Path(tmp) / "blue", colors[1:])
            self.assertEqual(top, render(Path(tmp) / "together", colors))
            self.assertNotEqual(top, render(Path(tmp) / "twice", colors, separate=True))


class TraditionalAnimation(unittest.TestCase):
    def test_each_exposed_frame_matches_the_numbered_drawing_on_ones(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "ones"
            hop.save(folder, hop.TIMING["ones"])
            cels = film_pictures(folder, range(24))
            self.assertEqual(len(set(cels)), 24)
            for timing in ("twos", "directed"):
                folder = Path(tmp) / timing
                holds = hop.TIMING[timing]
                hop.save(folder, holds)
                expected = tuple(cel for cel, n in zip(cels, holds, strict=True)
                                 for _ in range(n))
                for frame, (a, b) in enumerate(zip(film_pictures(folder, range(48)),
                                                   expected, strict=True)):
                    self.assertTrue(a == b, (timing, frame))
                self.assertTrue(film_pictures(folder / "thumbnail.nothing", [0]) == cels[12:13])

    def test_only_the_middle_of_the_close_up_changes_on_a_longer_yawn(self):
        with tempfile.TemporaryDirectory() as tmp:
            short, long = Path(tmp) / "short", Path(tmp) / "long"
            sleeper.world.save(short, sleeper.ride())
            sleeper.world.save(long, sleeper.ride(yawn=20))
            frames = [76, 16, 66, 67, 71, 72, 83, 92, 93, 103, 142, 76]
            first = film_pictures(short, frames)
            second = film_pictures(long, frames)
            for f, a, b in zip(frames, first, second, strict=True):
                self.assertEqual(a != b, 72 <= f < 93, f)
            self.assertEqual(first[0], first[-1])
            self.assertEqual(second[0], second[-1])
            self.assertEqual(first[10], film_pictures(long / "thumbnail.nothing", [0])[0])
            cut, between, again = film_pictures(short / "main.nothing", [134, 135, 134], fps=48)
            self.assertEqual(cut, again)
            self.assertNotEqual(cut, between)


class CharacterPerformance(unittest.TestCase):
    def test_a_received_character_can_be_directed_and_a_bad_name_repaired_in_place(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "robot.nothing"
            master = source.with_name("main.nothing")
            drawing = rise.robot().drawing
            source.write_bytes(drawing.ncf())
            info = controls(source)
            self.assertEqual(info, controls(drawing))
            self.assertEqual(list(info.parameters), ["wake"])
            wake = info.parameters["wake"]

            page = n.Scene(1280, 720, fps=24)
            page.sequence(source.name, start=0, duration=96)
            right = page.sequence(source.name, start=0, duration=96, at=(640, 0))
            master.write_bytes(page.freeze().ncf())
            before = film_pictures(master, [0])
            right.parameter("awake", 1)
            refused = subprocess.run([CLI, "check", master, "--detail", master.name],
                                     input=page.freeze().ncf(), capture_output=True)
            self.assertNotEqual(refused.returncode, 0)
            self.assertIn(b"awake", refused.stdout + refused.stderr)
            right.parameter("awake", None)
            self.assertEqual(master.read_bytes(), page.freeze().ncf())
            right.parameter(wake.name, wake.max)
            master.write_bytes(page.freeze().ncf())
            self.assertNotEqual(before, film_pictures(master, [0]))
            self.assertEqual(source.read_bytes(), drawing.ncf())

    def test_the_cats_keep_the_solo_and_finale_when_the_wave_goes_in_unison(self):
        with tempfile.TemporaryDirectory() as tmp:
            wave, sync = Path(tmp) / "wave", Path(tmp) / "sync"
            lucky.stage.save(wave, lucky.parade())
            lucky.stage.save(sync, lucky.parade(together=True))
            frames = [110, 12, 39, 40, 54, 80, 92, 96, 167, 54]
            first = film_pictures(wave, frames)
            second = film_pictures(sync, frames)
            for f, a, b in zip(frames, first, second, strict=True):
                self.assertEqual(a != b, f in (54, 80), f)
            self.assertEqual(first[4], first[-1])
            self.assertEqual(first[0], film_pictures(wave / "thumbnail.nothing", [0])[0])

    def test_moving_one_saved_play_matches_authoring_the_new_take(self):
        from nothing.editor import Project

        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "booth"
            booth.art.save(folder, booth.take())
            path = folder / "miso.nothing"
            frames = [20, 65, 66, 68, 70, 71, 110, 70]
            before = film_pictures(folder, frames)
            scene = Project.open(path, executable=CLI).scene(path.name)
            retime_second(scene, "blink", expected=(18, 66), start=72)
            scene.write()
            self.assertEqual(path.read_bytes(), booth.take(delay=6).ncf())
            after = film_pictures(folder, frames)
            self.assertEqual(after[4], after[-1])
            for frame, a, b in zip(frames, before, after, strict=True):
                self.assertEqual(a != b, frame in (68, 70, 110), frame)

    def test_another_action_with_the_same_starts_is_left_alone(self):
        from nothing.editor import Project

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "miso.nothing"
            idle = (b'<action id="idle" dur="12f"><play begin="18f" />'
                    b'<play begin="66f" /></action>')
            def with_idle(take):
                return take.ncf().replace(b'<action ', idle + b'<action ')

            path.write_bytes(with_idle(booth.take()))
            scene = Project.open(path, executable=CLI).scene(path.name)
            original = scene.source
            for name, expected in [("missing", (18, 66)), ("blink", (18, 68))]:
                with self.assertRaises(ValueError):
                    retime_second(scene, name, expected=expected, start=72)
                self.assertEqual(scene.source, original)
            retime_second(scene, "blink", expected=(18, 66), start=72)
            scene.write()
            self.assertEqual(path.read_bytes(), with_idle(booth.take(delay=6)))

    def test_the_placement_delay_reaches_both_blinks(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            frames = [17, 20, 26, 30, 50, 66, 70, 76, 84, 20]
            def pictures(delay):
                for name, data in twins.rehearsal(delay=delay).files().items():
                    (folder / name).write_bytes(data)
                return film_pictures(folder / "main.nothing", frames)

            for f, a, b in zip(frames, pictures(0), pictures(6), strict=True):
                self.assertEqual(a != b, f in (20, 26, 70, 76), f)


class KineticTypography(unittest.TestCase):
    def test_read_a_line_once_then_move_the_second_occurrence(self):
        line = measure("Cafe\u0301  Cafe\u0301", font="Helvetica Neue", size=48, executable=CLI)
        scene = n.Scene(640, 200, fps=24)
        parts = line.draw(scene, at=(320, 80), anchor="middle", fill="white")
        self.assertEqual([p.text for p in parts].count("e\u0301"), 2)
        words = line.draw(scene, at=(320, 160), anchor="middle", by="word", fill="white")
        self.assertEqual([p.text for p in words], ["Cafe\u0301", "Cafe\u0301"])
        words[1].group.rotation.linear([(0, 0), (6, -20), (12, 0)], fill="freeze")
        first, moved, last = n.render(scene.freeze(), frames=[0, 6, 12], executable=CLI)
        self.assertNotEqual(first, moved)
        self.assertEqual(first, last)
        # Ordinary NCF still accepts multilingual copy. The optional query is narrower.
        with self.assertRaises(RuntimeError):
            measure("서울", font="Helvetica Neue", size=48, executable=CLI)

    def test_a_longer_label_returns_to_the_same_arc_after_one_lap(self):
        for name in ("SPIN", "SWIRL"):
            drawing = vinyl.drawing(name, executable=CLI)
            root = ET.fromstring(drawing.ncf())
            followers = root.findall(".//group[@along]")
            self.assertEqual("".join(p.find("shape/text").text for p in followers), name)
            starts = [float(p.get("along")) for p in followers]
            self.assertEqual(starts, sorted(starts))
            self.assertTrue(-.125 < starts[0] < 0 < starts[-1] < .125)
            first, side, last, back = n.render(drawing, frames=[0, 12, 48, 12], executable=CLI)
            self.assertNotEqual(first, side)
            self.assertEqual(first, last)
            self.assertEqual(side, back)

    def test_the_market_rename_keeps_the_wave_and_both_yellow_cuts(self):
        frames = [80, 131, 132, 196, 269, 270, 420, 479, 80]
        with tempfile.TemporaryDirectory() as tmp:
            cuts = []
            for name in ("BLOOM", "BLOSSOM"):
                folder = Path(tmp) / name
                bloom.build(folder, name, executable=CLI)
                opening = ET.parse(folder / "opening.nothing")
                self.assertEqual("".join(t.text for t in opening.iter("text")), name)
                pictures = film_pictures(folder, frames)
                self.assertEqual(pictures[0], pictures[-1])
                self.assertEqual(pictures[1], pictures[2])
                self.assertEqual(pictures[4], pictures[5])
                self.assertNotEqual(pictures[2], pictures[3])
                cuts.append(pictures)
            for file in ("wave.nothing", "composition.timeline"):
                self.assertEqual((Path(tmp) / "BLOOM" / file).read_bytes(),
                                 (Path(tmp) / "BLOSSOM" / file).read_bytes())
            for frame, original, revised in zip(frames, *cuts, strict=True):
                self.assertEqual(original != revised, frame in (80, 420, 479), frame)


class TextChoreography(unittest.TestCase):
    def test_one_copy_key_reflows_the_line_on_the_exact_frame(self):
        scene = n.Scene(640, 128, fps=24)
        style = dict(at=(320, 80), font="Arial", anchor="middle", size=48, fill="white")
        line = scene.text("Gate ", **style)
        number = line.span("8", fill="white")
        number.value.hold([(0, "8"), (12, "105")], fill="freeze")
        number.size.linear([(12, 48), (16, 72), (20, 48)])
        line.span(" open", fill="white")

        def still(copy):
            reference = n.Scene(640, 128)
            reference.text(copy, **style)
            return n.render(reference.freeze(), frames=[0], executable=CLI)[0]

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "seats.nothing"
            path.write_bytes(scene.freeze().ncf())
            # Scene frames 11.5, 12, 16, 20, then a seek back to 11.5.
            before, changed, peak, settled, again = film_pictures(
                path, [23, 24, 32, 40, 23], fps=48)
        self.assertEqual(before, again)
        self.assertEqual(before, still("Gate 8 open"))
        self.assertEqual(changed, still("Gate 105 open"))
        self.assertEqual(changed, settled)
        self.assertNotEqual(peak, settled)

    def test_replace_a_stop_in_the_saved_film_without_regenerating_its_artwork(self):
        from nothing.editor import Project

        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "night"
            save_scene(folder, express.drawing())
            path = folder / "main.nothing"
            frames = [64, 32, 31, 63, 95, 32]
            original = film_pictures(folder, frames)
            shot = Project.open(folder, executable=CLI).scene("main.nothing")
            root = ET.parse(path).getroot()
            # The label is the last shape. Patch just the second held copy key.
            shot.set_attribute([len(root)-1, 0, 0, 1], "value", "대구  Daegu")
            shot.validate()
            shot.write()
            self.assertEqual(path.read_bytes(), express.drawing(via="daegu").ncf())
            revised = film_pictures(folder, frames)
            self.assertEqual(revised[1], revised[-1])
            for frame, a, b in zip(frames, original, revised, strict=True):
                self.assertEqual(a != b, 32 <= frame < 64, frame)

    def test_move_only_the_entrance_and_regroup_only_the_waits(self):
        for example, options, frames, changed in [
            (morning, {"at": 32}, [16, 17, 23, 32, 47, 48, 82, 88], {17, 23, 32, 47}),
            (blink, {"together": True}, [0, 16, 21, 22, 36, 37, 44, 67], {0, 16, 21, 22, 36}),
        ]:
            with self.subTest(example=example.__name__), tempfile.TemporaryDirectory() as tmp:
                a, b = Path(tmp) / "first", Path(tmp) / "second"
                save_scene(a, example.drawing())
                save_scene(b, example.drawing(**options))
                for f, left, right in zip(frames, film_pictures(a, frames),
                                          film_pictures(b, frames), strict=True):
                    self.assertEqual(left != right, f in changed, f)


class ShotComposition(unittest.TestCase):
    def test_dissolve_uses_both_source_clocks_and_keeps_full_coverage(self):
        def shot(name, paper, ink, x, y, speed):
            scene = n.Scene(160, 90, fps=24, background=paper)
            mark = scene.group(at=(x, y))
            mark.x.linear([(0, x), (54, x + speed*54)], fill="freeze")
            mark.rect(at=(0, 0), width=16, height=12, fill=ink)
            return Shot(name, scene.freeze(), frames=54)

        a = shot("a", "#F03018FF", "#18F0F0FF", 20, 18, 2)
        b = shot("b", "#1860F0FF", "#F0F018FF", 140, 70, -2)
        film = Composition(160, 90, fps=24)
        left = film.place(a, start=0, duration=48)
        right = film.place(b, start=48, duration=48, source_start=6)
        film.dissolve(left, right, frames=12)
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for name, data in film.files().items():
                (folder / name).write_bytes(data)
            pictures = film_pictures(folder / "main.nothing", [96, 95, 96], fps=48)

        # Direct opaque colors at 50% and 11/24 incoming opacity. At the
        # midpoint A is at source frame 48 and B is at source frame 6.
        def reference(paper, x, top, bottom):
            page = n.Scene(160, 90, background=paper)
            page.rect(at=(x, 18), width=16, height=12, fill=top)
            page.rect(at=(244-x, 70), width=16, height=12, fill=bottom)
            return n.render(page.freeze(), frames=[0], executable=CLI)[0]

        mid = reference("#844884FF", 116, "#18A8F0FF", "#F09018FF")
        before = reference("#8D467BFF", 115, "#18AEF0FF", "#F08818FF")
        self.assertEqual(pictures, (mid, before, mid))

    def test_pictures_only_change_during_the_intended_edit(self):
        for example, options, changed in [
            (camp, {"fade": 0}, (43, 54)),
            (call, {"swap": 60}, (48, 60)),
            (pool, {"slide": True}, (37, 60)),
        ]:
            with self.subTest(example=example.__name__), tempfile.TemporaryDirectory() as tmp:
                original, revision = Path(tmp) / "a", Path(tmp) / "b"
                save(original, example.edit())
                save(revision, example.edit(**options))
                a, b = changed
                frames = [95, a, b, b-1, a-1, 0, 48, a]
                take = film_pictures(original, frames)
                other = film_pictures(revision, frames)
                self.assertEqual(take[1], take[-1])
                for f, first, second in zip(frames, take, other, strict=True):
                    self.assertEqual(first != second, a <= f < b, f)

    def test_one_saved_source_edit_changes_both_sizes_in_the_call(self):
        from nothing.editor import Project

        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "call"
            save(folder, call.edit())
            frames = [15, 76]  # Fox fills the screen first and the inset later.
            before = film_pictures(folder, frames)
            parent = (folder / "main.nothing").read_bytes()
            fox = Project.open(folder / "fox.nothing", executable=CLI).scene("fox.nothing")
            fox.set_attribute([0, 1, 0, 0], "color", "#8069BFFF")
            fox.validate()
            fox.write()
            after = film_pictures(folder, frames)
            self.assertTrue(all(a != b for a, b in zip(before, after, strict=True)))
            self.assertEqual((folder / "main.nothing").read_bytes(), parent)


class Framing(unittest.TestCase):
    def test_exact_camera_cut_with_a_moving_subject_at_half_frames(self):
        # A linear jump from frame 11 to 12 would move the subject too early.
        scene = n.Scene(160, 90, fps=24)
        wide = scene.camera("wide")
        wide.center_x.linear([(0, 80), (32, 144)])
        close = scene.camera("close", center=(32, 45), zoom=2)
        close.center_x.linear([(0, 32), (32, 160)])
        scene.cut(to=close, at=12)
        scene.cut(to=wide, at=24)
        actor = scene.group(at=(32, 45))
        actor.x.linear([(0, 32), (32, 160)])
        actor.rect(at=(0, 0), width=10, height=10, fill="red")

        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "views.nothing"
            source.write_bytes(scene.freeze().ncf())
            # Output frames 23 and 47 sample scene frames 11.5 and 23.5.
            frames = [48, 23, 24, 47, 49, 23]
            observed = film_pictures(source, frames, fps=48)
        for frame, picture in zip(frames, observed, strict=True):
            x, size = (80, 20) if 24 <= frame < 48 else (32 + frame, 10)
            expected = n.Scene(160, 90)
            expected.rect(at=(x, 45), width=size, height=size, fill="red")
            self.assertEqual(picture, n.render(expected.freeze(), frames=[0], executable=CLI)[0])

    def test_roll_brings_an_offscreen_subject_above_center(self):
        scene = n.Scene(160, 90)
        scene.circle(at=(204, 45), r=5, fill="red")
        scene.camera("turn", center=(190, 45), zoom=2, roll=90)
        expected = n.Scene(160, 90)
        expected.circle(at=(80, 17), r=10, fill="red")
        self.assertEqual(n.render(scene.freeze(), frames=[0], executable=CLI),
                         n.render(expected.freeze(), frames=[0], executable=CLI))

    def test_recut_the_reopened_drive_under_the_same_caption(self):
        from nothing.editor import Project

        with tempfile.TemporaryDirectory() as tmp:
            first, late = Path(tmp) / "first", Path(tmp) / "late"
            coast.write_film(first)
            coast.write_film(late, cut=48)
            frames = [78, 36, 35, 47, 48, 77, 42, 42]
            a = film_pictures(first, frames)
            b = film_pictures(late, frames)
            self.assertEqual([f for f, x, y in zip(frames, a, b, strict=True) if x != y],
                             [36, 47, 42, 42])
            # Only change the second key of the scene camera selector.
            shot = Project.open(first, executable=CLI).scene("drive.nothing")
            shot.set_attribute([2, 1], "frame", 48)
            shot.validate()
            shot.write()
            for name in ("drive.nothing", "caption.nothing", "composition.timeline"):
                self.assertEqual((first / name).read_bytes(), (late / name).read_bytes())
            self.assertEqual(film_pictures(first, frames), b)
            self.assertEqual(b[-1], b[-2])

    def test_two_framings_share_an_opening_and_the_swim_settles_level(self):
        with tempfile.TemporaryDirectory() as tmp:
            for example, edit, changed in [
                (shelf, {"mouse": True}, {40, 68, 95}),
                (reef, {"level": True}, {40}),
            ]:
                folder = Path(tmp) / example.__name__
                example.write_film(folder)
                frames = [95, 8, 40, 0, 68, 40]
                original = film_pictures(folder, frames)
                revised = n.render(example.drawing(**edit), frames=frames, executable=CLI)
                self.assertEqual({f for f, a, b in zip(frames, original, revised, strict=True)
                                  if a != b}, changed)
                self.assertEqual(original[2], original[-1])


class Variation(unittest.TestCase):
    def test_added_heart_and_late_cover_survive_a_backward_seek(self):
        with tempfile.TemporaryDirectory() as tmp:
            def write(name, tickets):
                folder = Path(tmp) / name
                folder.mkdir()
                for path, data in surprise.film(surprise.flights(tickets)).items():
                    (folder / path).write_bytes(data)
                return folder

            first = write("original", surprise.PAPER)
            more = write("heart", (surprise.HEART, *surprise.PAPER))
            moments = [48, 95, 0, 23, 63, 48]
            a, b = film_pictures(first, moments), film_pictures(more, moments)
            self.assertEqual(a[0], a[-1])
            self.assertEqual(b[0], b[-1])
            self.assertEqual(a[1:4], b[1:4])
            self.assertNotEqual(a[0], b[0])
            self.assertNotEqual(a[4], b[4])
            # Compare the same nesting. An extra composition can change antialiasing.
            full = n.Scene(960, 540, fps=24)
            full.sequence("puppy.nothing", start=0, duration=96)
            reference = more / "review.nothing"
            reference.write_bytes(full.freeze().ncf())
            preview = film_pictures(more / "thumbnail.nothing", [0])[0]
            self.assertEqual(preview, film_pictures(reference, [48])[0])


class Contours(unittest.TestCase):
    def test_the_seal_can_land_later_without_delaying_the_heart(self):
        with tempfile.TemporaryDirectory() as tmp:
            def render(late):
                folder = Path(tmp) / ("late" if late else "first")
                folder.mkdir()
                for name, data in by_air.by_air(late=late).items():
                    (folder / name).write_bytes(data)
                return film_pictures(folder, [83, 36, 55, 63, 88, 107, 83])

            a, b = render(False), render(True)
            self.assertTrue(a[0] == a[-1] != b[0] == b[-1])
            self.assertTrue(a[1:4] == b[1:4] and a[4] != b[4] and a[5] == b[5])

    def test_a_longer_last_leg_preserves_the_painted_corner_during_the_pause(self):
        start, bend = (16, 16), (48, 16)
        still = n.Scene(80, 128, fps=24)
        still.line(start, bend).stroke("white", width=6)
        still.circle(at=bend, r=5, fill="red")
        corner, = n.render(still.freeze(), frames=[0], executable=CLI)
        for end in ((48, 48), (48, 112)):
            scene = n.Scene(80, 128, fps=24)
            points = [start, bend, bend, end]
            keys = list(zip((0, 10, 16, 40), vertex_progress(points), strict=True))
            path = scene.polyline(points)
            stroke = path.stroke("white", width=6, end=0)
            traveller = path.attach()
            traveller.circle(at=(0, 0), r=5, fill="red")
            stroke.end.linear(keys, fill="freeze")
            traveller.along.linear(keys, fill="freeze")
            frames = [16, 9, 10, 17, 13, 16]
            actual = n.render(scene.freeze(), frames=frames, executable=CLI)
            self.assertEqual([frame == corner for frame in actual], [10 <= f <= 16 for f in frames])

    def test_color_and_width_interpolate_on_the_selected_layer_only(self):
        def swatch(color, width):
            scene = n.Scene(80, 40, fps=24)
            path = scene.polyline([(8, 20), (72, 20)])
            path.stroke("white", width=20)
            return scene, path.stroke(color, width=width)

        scene, line = swatch("#0E1E2EFF", 4)
        line.width.linear([(0, 4), (12, 16)], fill="freeze")
        line.color.linear([(0, "#0E1E2EFF"), (12, "#B4BEC8FF")], fill="freeze")
        target, _ = swatch("#616E7BFF", 10)
        self.assertEqual(n.render(scene.freeze(), frames=[6], executable=CLI),
                         n.render(target.freeze(), frames=[0], executable=CLI))

    def test_stroke_and_facing_match_independent_endpoints(self):
        def page():
            return n.Scene(112, 100, fps=24, background="#142A46FF")

        def reference(x, y, *, down=True):
            # Draw the visible portion directly. The flag starts at the cut
            # and extends forward, leaving the entire butt cap visible.
            scene = page()
            points = [(16, 16), (76, 16), (x, y)] if y > 16 else [(16, 16), (x, y)]
            scene.polyline(points).stroke("white", width=8)
            if down:
                scene.rect(at=(x, y + 4), width=12, height=8, fill="red")
            else:
                scene.rect(at=(x + 4, y), width=8, height=12, fill="red")
            return n.render(scene.freeze(), frames=[0], executable=CLI)[0]

        scene = page()
        route = scene.polyline([(16, 16), (76, 16), (76, 56)])
        ink = route.stroke("white", width=8, end=0)
        tip = route.attach(orient="auto")
        tip.rect(at=(4, 0), width=8, height=12, fill="red")
        for prop in (ink.end, tip.along):
            prop.linear([(0, 0), (24, 1)], fill="freeze")
        first = scene.freeze()
        route.set_points([(16, 16), (76, 16), (76, 76)])
        original, right = n.render(first, frames=[18, 12], executable=CLI)
        moved, same_distance, corner = n.render(
            scene.freeze(), frames=[18, 15, 12], executable=CLI
        )
        self.assertEqual(right, reference(66, 16, down=False))
        self.assertEqual(original, reference(76, 31))
        self.assertEqual(moved, reference(76, 46))
        self.assertEqual(corner, reference(76, 16))
        self.assertEqual(same_distance, original)

    def test_reopened_route_changes_bridges_with_one_geometry_edit(self):
        from nothing.editor import Project

        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "delivery"
            delivery.write_film(folder)
            index = (folder / "composition.timeline").read_bytes()
            original = film_pictures(folder, [38])[0]
            scene = Project.open(folder, executable=CLI).scene("delivery.nothing")
            scene.set_attribute([1, 0], "points", "160,280 360,280 360,520 920,520 920,280 1120,280")
            scene.validate()
            scene.write()
            revised = delivery.drawing(detour=True)
            self.assertEqual((folder / "delivery.nothing").read_bytes(), revised.ncf())
            self.assertEqual((folder / "composition.timeline").read_bytes(), index)
            frames = [68, 38, 8, 80, 38]
            actual = film_pictures(folder, frames)
            self.assertNotEqual(original, actual[1])
            self.assertEqual(actual, n.render(revised, frames=frames, executable=CLI))
            self.assertEqual(actual[1], actual[-1])

    def test_retime_the_pencil_and_cross_the_orbit_seam(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, fast, loop = (Path(tmp) / name for name in ("first", "fast", "loop"))
            hello.write_film(first)
            hello.write_film(fast, finish=62)
            orbit.write_film(loop)
            a, b, c = film_pictures(first, [0, 48, 95])
            end, middle, start, seek = film_pictures(fast, [95, 48, 0, 48])
            self.assertEqual((start, end), (a, c))
            self.assertNotEqual(b, middle)
            self.assertEqual(middle, seek)
            frames = [0, 71, 18, 1, 36, 54, 0]
            movie = film_pictures(loop, frames)
            standalone = n.render(orbit.drawing(), frames=[72, *frames], executable=CLI)
            self.assertEqual(movie, standalone[1:])
            self.assertEqual(standalone[0], movie[0])
            self.assertEqual(len(set(movie)), 6)


class Handoff(unittest.TestCase):
    def test_toast_reopens_on_the_same_fade_and_cut_after_a_retime(self):
        with tempfile.TemporaryDirectory() as tmp:
            original, revision = Path(tmp) / "first", Path(tmp) / "next"
            toast.write_film(original)
            toast.write_film(revision, pop=24, rattle=18, pause=4)
            frames = [0, 24, 32, 46, 54, 59, 60, 67, 68, 71, 72, 95]
            first = dict(zip(frames, film_pictures(original, frames), strict=True))
            self.assertEqual(first[59], first[60])
            self.assertNotEqual(first[67], first[68])
            self.assertEqual(first[68], first[71])
            self.assertNotEqual(first[71], first[72])
            seeks = [72, 24, 68, 67, 71, 60, 32, 59, 0, 72]
            self.assertEqual(film_pictures(original, seeks), tuple(first[i] for i in seeks))
            changed = film_pictures(revision, [95, 72, 71, 32, 46, 54, 32])
            self.assertEqual(changed[:3], (first[95], first[72], first[71]))
            self.assertNotEqual(changed[3], first[32])
            self.assertEqual(changed[3], changed[-1])

    def test_twist_closes_and_postcard_changes_its_last_arrival(self):
        with tempfile.TemporaryDirectory() as tmp:
            loop, a, b = (Path(tmp) / name for name in ("loop", "a", "b"))
            twist.write_film(loop)
            last, first, middle = film_pictures(loop, [71, 0, 24])
            self.assertEqual(last, first)
            self.assertNotEqual(middle, first)
            postcard.write_film(a)
            postcard.write_film(b, delay=20)
            start, bloom, end = film_pictures(a, [0, 40, 95])
            delayed, same_start, again, same_end = film_pictures(b, [40, 0, 40, 95])
            self.assertEqual(start, same_start)
            self.assertEqual(end, same_end)
            self.assertEqual(delayed, again)
            self.assertNotEqual(bloom, delayed)

    def test_guide_edits_and_reopens_only_the_first_shot(self):
        guide = Path(__file__).resolve().parents[1] / "README.md"
        # The guide reserves py fences for examples requiring the native CLI.
        edit, = re.findall(r"^```py\n(.*?)^```", guide.read_text(encoding="utf-8"), re.M | re.S)
        starter = subprocess.check_output([sys.executable, "-B", "-m", "nothing"])
        with tempfile.TemporaryDirectory() as tmp, chdir(tmp):
            Path("short.py").write_bytes(starter)
            runpy.run_path("short.py", run_name="__main__")
            film = Path("on-my-way")
            before = {p.name: p.read_bytes() for p in film.iterdir()}
            Path("edit.py").write_text(edit, encoding="utf-8")
            runpy.run_path("edit.py", run_name="__main__")
            first = before["way.nothing"]
            self.assertEqual(first.count(b"#182139FF"), 1)
            before["way.nothing"] = first.replace(b"#182139FF", b"#173642FF")
            for name, expected in before.items():
                self.assertEqual((film / name).read_bytes(), expected)

    def test_caption_window_keeps_child_fade_and_word_on_scene_time(self):
        scene = n.Scene(240, 100, fps=24, background="#182139FF")
        layer = during(scene, start=4, end=16)
        fade = layer.group()
        fade.opacity.linear([(8, 0), (12, 1)], fill="freeze")
        line = fade.text("", at=(24, 62), font="Arial", size=32, fill="white")
        cue(line, "Stay", start=4, end=7, active="red", idle="white")
        pictures = n.render(
            scene.freeze(), frames=[16, 4, 3, 6, 7, 8, 10, 12, 15, 4], executable=CLI
        )
        blank, red, before, last_red, idle, hidden, half, full, last, repeat = pictures
        self.assertEqual(blank, before)
        self.assertEqual(blank, hidden)
        self.assertEqual(red, last_red)
        self.assertEqual(red, repeat)
        self.assertEqual(idle, full)
        self.assertEqual(idle, last)
        self.assertEqual(len({blank, red, idle, half}), 4)

    def test_edit_one_key_undo_redo_and_reopen(self):
        with tempfile.TemporaryDirectory() as tmp:
            film = Path(tmp) / "gauge"
            gauge.write_film(film)
            original, revised = gauge.versions()
            frames = [14, 8, 20, 14]
            before = n.render(original, frames=frames, executable=CLI)
            after = n.render(revised, frames=frames, executable=CLI)
            self.assertEqual(before[0], before[-1])
            self.assertEqual(before[1], after[1])
            self.assertNotEqual(before[0], after[0])
            self.assertEqual(film_pictures(film, frames), before)
            timeline = (film / "composition.timeline").read_bytes()
            source = film / "original.nothing"
            with subprocess.Popen(
                [CLI, "editor", film],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                text=True,
            ) as editor:

                def request(serial, op, **args):
                    line = json.dumps(dict(id=serial, op=op, **args))
                    print(line, file=editor.stdin, flush=True)
                    reply = json.loads(editor.stdout.readline())
                    self.assertEqual(reply["id"], serial)
                    self.assertNotIn("error", reply)
                    return reply["result"]

                state = request(1, "getState")
                edit = {
                    "layer": {"occurrence": "V1:original.nothing@0", "layers": [0]},
                    "frame": 20,
                    "property": "width",
                    "value": 180,
                }
                for serial, op in enumerate(("setProperty", "undo", "redo"), 2):
                    args = edit if op == "setProperty" else {}
                    state = request(serial, op, revision=state["revision"], **args)[
                        "state"
                    ]
                    self.assertFalse(state["conflict"])
                    self.assertFalse(state["dirty"])
                    if op == "undo":
                        self.assertEqual(source.read_bytes(), original.ncf())
            self.assertEqual(editor.returncode, 0)
            self.assertEqual((film / "composition.timeline").read_bytes(), timeline)
            self.assertEqual((film / "revised.nothing").read_bytes(), revised.ncf())
            self.assertEqual(film_pictures(film, frames), after)

    def test_cold_cover_and_loop_reopen_on_the_same_clock(self):
        with tempfile.TemporaryDirectory() as tmp:
            film = Path(tmp) / "wave"
            times = []

            def sample(t):
                times.append(t)
                return wave_loop.wave(t)

            source = n.Source(duration=2, fps=24, sample=sample)
            (cover,) = source.request(frames=[36])
            self.assertEqual(times, [Fraction(3, 2)])
            (png,) = n.render(cover, frames=[0], executable=CLI)
            wave_loop.write_film(film)
            self.assertEqual((film / "cover.nothing").read_bytes(), cover.ncf())
            pictures = film_pictures(film, [36, 0, 12, 36, 47, 0])
            self.assertEqual(pictures[0], png)
            self.assertEqual(pictures[3], png)
            self.assertEqual(pictures[1], pictures[-1])
            self.assertEqual(len(set(pictures)), 4)
