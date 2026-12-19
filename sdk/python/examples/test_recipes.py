"""Exercise the example consumers through the installed package without Nothing."""

import tempfile
import unittest
from fractions import Fraction
from math import dist, fsum
from pathlib import Path
from xml.etree import ElementTree as ET

import blink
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
from nothing.animation import seconds
import orbit
import peach
import plates
import pop
import pool
import postcard
import reef
import rise
import sent
import shelf
import sleeper
import stamps
import surprise
import toast
import twins
import twist
import visit
import wave_loop
from _short import save, save_scene


class Retakes(unittest.TestCase):
    def test_the_curl_keeps_its_seconds_address_even_at_24_fps(self):
        scene, reveal = daystar.espresso()
        first = scene.freeze()
        before = first.ncf()
        with self.assertRaises(ValueError) as refused:
            reveal.set_key(frame=48, value=.85)
        self.assertIn("48", str(refused.exception))
        self.assertIn("seconds(2)", str(refused.exception))
        self.assertEqual(scene.freeze().ncf(), before)
        reveal.set_key(at=seconds(2), value=.85)
        after = scene.freeze().ncf()
        self.assertEqual(first.ncf(), before)
        self.assertIn(b'time="2s" value="0.5"', before)
        self.assertEqual(after, before.replace(b'time="2s" value="0.5"', b'time="2s" value="0.85"'))
        self.assertEqual(after, daystar.take(early=True).ncf())

    def test_retry_changes_only_the_second_performance(self):
        film, right = rise.pair()
        before = film.files()
        late = [(48, 0), (80, 1)]
        with self.assertRaises(ValueError) as refused:
            right.parameter("awake", late)
        self.assertIn("awake", str(refused.exception))
        self.assertRegex(str(refused.exception), r"\bwake\b")
        self.assertEqual(film.files(), before)
        right.parameter("wake", late)
        main = ET.fromstring(before["main.nothing"])
        left, right_input = main.findall("sequence/performance")
        self.assertEqual(left.get("inputs"), "wake=0@0f,1@48f")
        self.assertEqual(left.attrib, right_input.attrib)
        right_input.set("inputs", "wake=0@48f,1@80f")
        after = film.files()
        self.assertEqual(after["pip.nothing"], before["pip.nothing"])
        self.assertEqual(ET.tostring(ET.fromstring(after["main.nothing"])), ET.tostring(main))
        self.assertEqual(after, rise.take(late=True).files())

    def test_stars_can_be_revised_with_or_without_a_track(self):
        night, stars = lullaby.sky()
        first = night.freeze()
        before = first.ncf()
        with self.assertRaisesRegex(ValueError, "spacing.*positive"):
            stars.spacing.hold([(0, 0), (95, 0)], fill="freeze")
        self.assertEqual(night.freeze().ncf(), before)
        stars.spacing.hold([(0, 29.5), (95, 29.5)], fill="freeze")
        self.assertEqual(first.ncf(), before)
        track = ET.fromstring(night.freeze().ncf()).find(".//brush/animate")
        self.assertEqual(track.get("attributeName"), "spacing")
        self.assertEqual([k.get("value") for k in track], ["29.5", "29.5"])
        with self.assertRaisesRegex(ValueError, "spacing"):
            lullaby.sky(spacing=0)
        denser, _ = lullaby.sky(spacing=29.5)
        self.assertIn(b'spacing="59"', before)
        self.assertEqual(denser.freeze().ncf(), before.replace(b'spacing="59"', b'spacing="29.5"'))


class Rigging(unittest.TestCase):
    def test_one_eye_keeps_the_first_blink_but_lets_go_of_the_second(self):
        both = ET.fromstring(peach.sticker().ncf())
        wink = ET.fromstring(peach.sticker(wink=True).ncf())
        eyes = both.findall(".//ellipse[morph-target]")
        self.assertEqual(len(eyes), 2)
        eyes[0].remove(eyes[0].find("morph-target[@morph='squeeze']"))
        ET.indent(both)
        self.assertEqual(len(wink.findall(".//ellipse/morph-target[@morph='blink']")), 2)
        self.assertEqual(ET.tostring(both), ET.tostring(wink))

    def test_a_lighter_landing_only_changes_three_keys_on_the_goal(self):
        heavy, light = [ET.fromstring(visit.visit(gentle=g).ncf()) for g in (False, True)]
        for frame, a, b in [(66, "624", "511"), (76, "602", "489"), (96, "624", "511")]:
            query = (".//group[@id='flower']/animate[@attributeName='translate-y']"
                     f"/key[@frame='{frame}']")
            self.assertEqual(heavy.find(query).attrib.pop("value"), a)
            self.assertEqual(light.find(query).attrib.pop("value"), b)
        self.assertEqual(ET.tostring(heavy), ET.tostring(light))
        self.assertEqual(len(heavy.findall(".//path/skin")), 3)
        self.assertEqual(heavy.find(".//ik").get("target"), "flower")
        self.assertEqual(heavy.find(".//morph[@id='bend']/drive").get("to"), "stem")


class Motion(unittest.TestCase):
    def test_one_completion_cue_moves_the_copy_and_both_anchored_edges(self):
        for late, cue in [(False, "2s"), (True, "3s")]:
            page = ET.fromstring(sent.sent(late=late).ncf())
            pill = page.findall("shape")[1]
            self.assertEqual(pill.find("shape").get("u"), "0")
            self.assertEqual(pill.find("group").get("u"), "1")
            self.assertEqual(pill.find("shape/text").text, "Sending")
            self.assertEqual(pill.find("shape/text/animate/key[last()]").get("value"), "Sent")
            self.assertEqual([k.get("time") for k in pill.iter("key") if "time" in k.attrib],
                             [cue] * 5)

    def test_only_the_window_source_offset_changes_in_the_earlier_take(self):
        with tempfile.TemporaryDirectory() as temp:
            first, early = Path(temp) / "first", Path(temp) / "early"
            lift.save(first)
            lift.save(early, early=True)
            files = {p.name: p.read_bytes() for p in first.iterdir()}
            ride = files["ride.nothing"]
            self.assertIsNotNone(ET.fromstring(ride).find(".//sequence/mask/shape/rect"))
            self.assertEqual(ride.count(b'source-start="0s"'), 1)
            files["ride.nothing"] = ride.replace(b'source-start="0s"', b'source-start="1s"')
            self.assertEqual(files, {p.name: p.read_bytes() for p in early.iterdir()})


class Graphics(unittest.TestCase):
    def test_skyline_retake_keeps_the_baseline_and_gradient(self):
        high, low = (ET.fromstring(dawn.dawn(peak=peak).ncf()) for peak in (320, 180))
        for root, peak in [(high, 320), (low, 180)]:
            bars = root.findall("shape/rect")
            self.assertEqual(len(bars), 11)
            self.assertTrue(all(float(bar.get("anchor-v")) == 1 for bar in bars))
            height = bars[7].find("animate[@attributeName='height']")
            self.assertEqual(float(height.find("key[@frame='33']").get("value")), peak)
            bars[7].remove(height)
        self.assertEqual(ET.tostring(high), ET.tostring(low))

    def test_sparkle_density_is_one_edit_on_one_stroke(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "pop"
            pop.save(folder, pop.spot())
            original = (folder / "spot.nothing").read_bytes()
            tip, = ET.fromstring(original).iter("brush")
            self.assertEqual(tip.get("type"), "scatter")
            self.assertEqual((folder / tip.get("href")).read_text(encoding="utf-8"), pop.STAR)
            with self.assertRaisesRegex(ValueError, "spacing"):
                pop.spot(spacing=0)
            dense = pop.spot(spacing=48).ncf()
            self.assertNotEqual(original, dense)
            self.assertEqual(original.replace(b'spacing="95"', b'spacing="48"'), dense)
            self.assertEqual((folder / "spot.nothing").read_bytes(), original)


class Compositing(unittest.TestCase):
    def test_changing_the_sky_and_moving_the_opening_are_separate_edits(self):
        moon = keyhole.tide().files()
        dawn = keyhole.tide(dawn=True).files()
        still = keyhole.tide(still=True).files()
        self.assertEqual([k for k in moon if moon[k] != dawn[k]], ["sky.nothing"])
        self.assertEqual([k for k in moon if moon[k] != still[k]], ["main.nothing"])
        root = ET.fromstring(moon["main.nothing"])
        cover, stack, glints = root
        self.assertEqual([cover.get("href"), glints.get("href")],
                         ["./cover.nothing", "./glints.nothing"])
        self.assertEqual(len(root.findall(".//mask")), 1)
        self.assertEqual(stack.find("mask/shape/animate").get("attributeName"), "translate-x")
        self.assertEqual([(p.get("href"), p.get("source-start")) for p in stack.findall("sequence")],
                         [("./sky.nothing", "1/2s"), ("./ocean.nothing", "0s")])

    def test_stamp_spacing_is_one_shared_edit_and_coverage_is_a_parent_decision(self):
        ordinary = stamps.pair().files()
        fine = stamps.pair(fine=True).files()
        tabs = stamps.pair(mode="alpha").files()
        self.assertEqual([k for k in ordinary if ordinary[k] != fine[k]], ["punch.nothing"])
        self.assertEqual([k for k in ordinary if ordinary[k] != tabs[k]], ["main.nothing"])
        root = ET.fromstring(ordinary["main.nothing"])
        uses = root.findall("group/mask/shape/sequence")
        self.assertEqual([(p.get("href"), p.get("source-start")) for p in uses],
                         [("./punch.nothing", "2/3s"), ("./punch.nothing", "0s")])
        self.assertEqual(ordinary["main.nothing"].replace(b'type="luminance"', b'type="alpha"'),
                         tabs["main.nothing"])


class TraditionalAnimation(unittest.TestCase):
    def test_one_stack_of_rabbit_drawings_supports_three_timings(self):
        drawings = None
        for timing, holds in hop.TIMING.items():
            film, sheet = hop.hop(holds)
            self.assertEqual(sheet.duration, 24 if timing == "ones" else 48)
            files = film.files()
            meadow, *cels = ET.fromstring(files.pop("main.nothing"))
            self.assertEqual(meadow.get("dur"), f"{sheet.duration}f")
            self.assertEqual([p.get("dur") for p in cels], [f"{h}f" for h in holds])
            self.assertEqual([p.get("href") for p in cels],
                             [f"./cel-{i:02}.nothing" for i in range(1, 25)])
            if drawings is None:
                drawings = files
                self.assertEqual(len(set(files.values())), 25)
                for name, data in files.items():
                    self.assertIsNone(ET.fromstring(data).find(".//animate"), name)
            self.assertEqual(files, drawings)

    def test_retime_a_yawn_between_the_blink_and_the_pillow(self):
        for length in (1, 8, 20, 24):
            sheet = sleeper.acting(yawn=length)
            self.assertEqual(sheet.duration, 192)
            self.assertEqual(sheet.spans(start=16, end=22),
                             ((16, 2, "lower"), (18, 3, "blink"), (21, 1, "lower")))
            self.assertEqual(sheet.spans(start=64, end=101)[0], (64, length, "yawn"))
            self.assertEqual(sheet.at(103), "land")
        for length in (True, 1.5, 0, 25):
            with self.assertRaises(ValueError):
                sleeper.acting(yawn=length)

    def test_the_camera_cut_preserves_each_layers_clock(self):
        original = sleeper.ride().files()
        retake = sleeper.ride(yawn=20).files()
        for files, remaining in ((original, 5), (retake, 17)):
            scene = ET.fromstring(files.pop("main.nothing"))
            view = scene.findall('sequence[@href="./window.nothing"]')
            self.assertEqual([Fraction(p.get("source-start")[:-1])*24 for p in view],
                             [0, 67, 101])
            yawn = scene.findall('sequence[@href="./yawn.nothing"]')
            self.assertEqual([(p.get("begin"), p.get("dur")) for p in yawn],
                             [("64f", "3f"), ("67f", f"{remaining}f")])
            steam = scene.findall('sequence[@href="./steam-15.nothing"]')
            self.assertEqual([p.get("begin") for p in steam if p.get("dur") == "1f"],
                             ["66f", "67f"])
        self.assertEqual(original, retake)
        for name, data in original.items():
            if name != "window.nothing":
                self.assertIsNone(ET.fromstring(data).find(".//animate"), name)


class CharacterPerformance(unittest.TestCase):
    def test_the_wave_changes_only_the_middle_cue_on_shared_cats(self):
        ripple = lucky.parade().files()
        sync = lucky.parade(together=True).files()
        first = ET.fromstring(ripple.pop("main.nothing"))
        second = ET.fromstring(sync.pop("main.nothing"))
        self.assertEqual(ripple, sync)
        cats = list(first)[1:-1]  # shop behind, rail in front
        self.assertEqual(len(cats), 15 * 3)
        self.assertEqual(len({cat.get("href") for cat in cats}), 6)
        for i in range(15):
            intro, wave, final = cats[3*i:3*i+3]
            self.assertEqual(intro.get("href"), wave.get("href"))
            self.assertEqual(final.get("href"), wave.get("href"))
            for cat in (intro, wave, final):
                self.assertEqual(Fraction(cat.get("source-start")[:-1])*24,
                                 int(cat.get("begin")[:-1]))
            row, col = divmod(i, 5)
            delay = 2*(3*col + row)
            if delay:
                performance = wave.find("performance")
                inputs = performance.get("inputs").split()
                inputs.remove(f"wave.delay={delay}f")
                performance.set("inputs", " ".join(inputs))
        self.assertEqual(ET.tostring(first), ET.tostring(second))

    def test_the_print_reads_the_same_shutter_frame_after_a_retake(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, second = Path(tmp) / "first", Path(tmp) / "second"
            booth.art.save(first, booth.take())
            booth.art.save(second, booth.take(delay=6))
            for path in first.iterdir():
                self.assertEqual(path.read_bytes().replace(b'begin="66f"', b'begin="72f"'),
                                 (second / path.name).read_bytes())
            self.assertNotEqual((first / "miso.nothing").read_bytes(),
                                (second / "miso.nothing").read_bytes())
            root = ET.parse(first / "main.nothing")
            live, *prints = root.findall('sequence[@href="./miso.nothing"]')
            self.assertEqual(live.get("dur"), "71f")
            self.assertEqual([(p.get("begin"), p.get("dur"), p.get("source-start"))
                              for p in prints],
                             [(f"{f}f", "1f", "35/12s") for f in range(71, 132)])

    def test_the_twins_share_the_whole_performance(self):
        files = twins.rehearsal().files()
        self.assertEqual(files["miso.nothing"], booth.take().ncf())
        left, right = ET.fromstring(files["main.nothing"])
        self.assertEqual(left.get("href"), right.get("href"))
        self.assertIsNone(left.find("performance"))
        self.assertEqual(right.find("performance").get("inputs"), "blink.delay=6f")


class TextChoreography(unittest.TestCase):
    def test_retime_just_the_second_word_before_the_shared_exit(self):
        original = ET.fromstring(morning.drawing().ncf())
        revised = ET.fromstring(morning.drawing(word="sunshine", at=32).ncf())
        for root, copy, onset in [(original, " morning!", 16), (revised, " sunshine!", 32)]:
            line = root.find(".//text")
            first, last = line.findall("span")
            self.assertEqual((first.text, last.text), ("Good", copy))
            self.assertEqual([int(k.get("frame")) for k in last.findall(".//solid/animate/key")],
                             [onset, onset+8])
            self.assertEqual([int(k.get("frame")) for k in last.findall("animate/key")],
                             [onset, onset+7, onset+12, onset+16])
            line.remove(last)
        self.assertEqual(ET.tostring(original), ET.tostring(revised))
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp) / "latest"
            with self.assertRaisesRegex(ValueError, "short by 1 frame"):
                save_scene(dest, morning.drawing(at=61))
            self.assertFalse(dest.exists())
            save_scene(dest, morning.drawing(at=60))

    def test_only_one_station_key_changes_in_the_night_train(self):
        first = express.drawing().ncf()
        next_stop = 'frame="32" value="대전  Daejeon"'.encode()
        self.assertEqual(first.count(next_stop), 1)
        self.assertEqual(first.replace(next_stop, 'frame="32" value="대구  Daegu"'.encode()),
                         express.drawing(via="daegu").ncf())

    def test_join_the_two_waits_without_losing_a_pause_or_moving_a_highlight(self):
        for together, lengths in [(False, [1, 1, 2]), (True, [2, 2])]:
            root = ET.fromstring(blink.drawing(together=together).ncf())
            lines = root.findall(".//text")
            self.assertEqual([len(line.findall("span")) for line in lines], lengths)
            actual = []
            for line in lines:
                for span in line.findall("span"):
                    keys = span.findall(".//solid/animate/key")
                    actual.append((span.text.lstrip(), *(int(k.get("frame")) for k in keys)))
            self.assertEqual(actual, [("Wait…", 0, 16), ("Wait…", 22, 37),
                                      ("Don't", 44, 57), ("blink!", 60, 82)])


class ShotComposition(unittest.TestCase):
    def test_recutting_changes_only_the_parent_drawing(self):
        for example, options in [
            (camp, {"fade": 0}), (call, {"swap": 60}), (pool, {"slide": True})
        ]:
            with self.subTest(example=example.__name__):
                first = example.edit().files()
                second = example.edit(**options).files()
                self.assertNotEqual(first.pop("main.nothing"), second.pop("main.nothing"))
                self.assertEqual(first, second)
                self.assertEqual(len(first), 2)

    def test_short_day_refuses_before_writing_and_a_shorter_fade_fits(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "camp"
            with self.assertRaisesRegex(ValueError, "outgoing day short by 1 frame"):
                save(folder, camp.edit(daylight=53))
            self.assertFalse(folder.exists())
            save(folder, camp.edit(daylight=53, fade=10))
            saved = {p.name: p.read_bytes() for p in folder.iterdir()}
            with self.assertRaises(FileExistsError):
                save(folder, camp.edit(fade=0))
            self.assertEqual(saved, {p.name: p.read_bytes() for p in folder.iterdir()})
            a, b = ET.fromstring(saved["main.nothing"])
            self.assertEqual((a.get("dur"), b.get("begin")), ("53f", "43f"))
            self.assertEqual(b.get("source-start"), "1/24s")

    def test_swapping_speakers_preserves_both_source_clocks(self):
        for swap in [48, 55, 60]:
            root = ET.fromstring(call.edit(swap=swap).files()["main.nothing"])
            self.assertEqual([clip.get("href") for clip in root], [
                "./fox.nothing", "./bunny.nothing", "./bunny.nothing", "./fox.nothing"
            ])
            for clip in root:
                source = Fraction(clip.get("source-start")[:-1]) * 24
                self.assertEqual(source, int(clip.get("begin")[:-1]))
            self.assertEqual([int(clip.get("dur")[:-1]) for clip in root],
                             [swap, swap, 96-swap, 96-swap])


class Framing(unittest.TestCase):
    def test_only_the_selector_changes_when_the_close_up_moves(self):
        with tempfile.TemporaryDirectory() as tmp:
            early, late = Path(tmp) / "early", Path(tmp) / "late"
            coast.write_film(early)
            coast.write_film(late, cut=48)
            for name in ("caption.nothing", "composition.timeline"):
                self.assertEqual((early / name).read_bytes(), (late / name).read_bytes())
            self.assertIn("[20,72) V2 caption.nothing", (early / "composition.timeline").read_text())
            self.assertIsNone(ET.parse(early / "caption.nothing").find("camera"))
            saved = (early / "drive.nothing").read_bytes()
            self.assertIn(b'frame="36" value="window"', saved)
            self.assertEqual(saved.replace(b'frame="36" value="window"',
                                           b'frame="48" value="window"'),
                             (late / "drive.nothing").read_bytes())
            self.assertEqual([k.get("frame") for k in ET.fromstring(saved).find("animate")],
                             ["0", "36", "78"])

    def test_keep_the_return_to_wide_and_refuse_an_impossible_cut_before_writing(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "film"
            for cut in (0, 78, 90):
                with self.assertRaises(ValueError):
                    coast.write_film(folder, cut=cut)
                self.assertFalse(folder.exists())

    def test_both_visitors_are_in_one_drawing_and_only_the_framing_changes(self):
        cat = ET.fromstring(shelf.drawing().ncf())
        mouse = ET.fromstring(shelf.drawing(mouse=True).ncf())
        for root, expected in [(cat, (890, 458, 2.55)), (mouse, (447, 485, 3.45))]:
            camera = root.find("camera")
            for prop, value in zip(("center-x", "center-y", "zoom"), expected):
                last = camera.find(f"animate[@attributeName='{prop}']")[-1]
                self.assertEqual((last.get("frame"), float(last.get("value"))), ("60", value))
            root.remove(camera)
        self.assertEqual(ET.tostring(cat), ET.tostring(mouse))

    def test_level_swim_removes_only_the_roll(self):
        original = ET.fromstring(reef.drawing().ncf())
        level = ET.fromstring(reef.drawing(level=True).ncf())
        camera = original.find("camera")
        track = camera.find("animate[@attributeName='roll']")
        self.assertEqual([int(k.get("value")) for k in track], [0, -3, -7, 3, 0])
        camera.remove(track)
        ET.indent(original)
        self.assertEqual(ET.tostring(original), ET.tostring(level))


class Variation(unittest.TestCase):
    def test_insert_reorder_and_remove_by_paper_number(self):
        ids = surprise.PAPER
        more = (surprise.HEART, *ids)
        old = surprise.flights()
        revised = surprise.flights(more)
        self.assertEqual(old, {key: revised[key] for key in ids})
        self.assertNotEqual(old, surprise.flights(seed=56))
        self.assertEqual(surprise.flights(more[::-1]), revised)
        film = surprise.film(revised)
        self.assertEqual(film, surprise.film(surprise.flights(more[::-1])))
        root = ET.fromstring(film["puppy.nothing"])
        heart = root.find("group[@id='paper-0']")
        if heart is None:
            self.fail("The new piece is missing from the saved shot")
        root.remove(heart)
        original = ET.fromstring(surprise.film(old)["puppy.nothing"])
        self.assertEqual(ET.tostring(root), ET.tostring(original))
        self.assertEqual(surprise.flights(ids[1:]), {key: old[key] for key in ids[1:]})

    def test_keep_an_approved_sequential_take(self):
        old = surprise.flights(shared=True)
        extended = surprise.flights((surprise.HEART, *surprise.PAPER), shared=True)
        self.assertTrue(all(extended[key] != plan for key, plan in old.items()))
        # Switching a finished film to new seeds would also change the first throw.
        self.assertNotEqual(surprise.flights(), old)
        kept = old | surprise.flights((surprise.HEART,))
        self.assertEqual(old, {key: kept[key] for key in old})
        saved = ET.fromstring(surprise.film(kept)["puppy.nothing"])
        first = ET.fromstring(surprise.film(old)["puppy.nothing"])
        groups = {g.get("id"): ET.tostring(g) for g in saved.findall("group[@id]")}
        for g in first.findall("group[@id]"):
            self.assertEqual(groups[g.get("id")], ET.tostring(g))
        self.assertNotIn(surprise.HEART, old)

    def test_invalid_ticket_cannot_silently_replace_a_piece(self):
        for ids in [(7, 3, 7), (True,), (-1,), ("1",)]:
            with self.subTest(ids=ids), self.assertRaisesRegex(ValueError, "unique nonnegative"):
                surprise.flights(ids)
        self.assertEqual(surprise.flights(()), {})


class Contours(unittest.TestCase):
    def test_two_visits_to_the_same_star_keep_their_times_after_a_detour(self):
        for detour in (False, True):
            for late, landing in [(False, 78), (True, 88)]:
                files = by_air.by_air(detour=detour, late=late)
                root = ET.fromstring(files["letter.nothing"])
                route = root.find(".//shape[polyline]")
                points = [tuple(map(float, p.split(",")))
                          for p in route.find("polyline").get("points").split()]
                visits = [i for i, p in enumerate(points) if p == (449, 260)]
                self.assertEqual(len(visits), 2)
                lengths = [dist(a, b) for a, b in zip(points, points[1:])]
                ink = route.find("stroke/trim/animate[@attributeName='end']")
                plane = route.find(".//animate[@attributeName='along']")
                self.assertEqual([k.attrib for k in ink], [k.attrib for k in plane])
                self.assertEqual([int(k.get("frame")) for k in ink], [7, 36, 63, landing])
                for key, visit in zip(ink[1:3], visits, strict=True):
                    self.assertAlmostEqual(float(key.get("value")), fsum(lengths[:visit]) / fsum(lengths))
                index = files["composition.timeline"].decode()
                self.assertIn("marker glint at 55f", index)
                self.assertIn(f"marker delivery at {landing}f", index)

    def test_delivery_keeps_either_duration_or_pace(self):
        first = delivery.drawing().ncf()
        rerouted = delivery.drawing(detour=True).ncf()
        self.assertIn(b"360,160 920,160", first)
        self.assertEqual(first.replace(b"360,160 920,160", b"360,520 920,520"), rerouted)
        for saved, arrival in [(first, 68), (rerouted, 68),
                               (delivery.drawing(detour=True, keep_speed=True).ncf(), 80)]:
            root = ET.fromstring(saved)
            route = root.find("shape[polyline]")
            self.assertEqual(len(route.findall("stroke")), 2)
            self.assertEqual([g.get("vertex") for g in route.findall("group[@vertex]")],
                             ["0", "2", "3", "5"])
            stripe = route.find("stroke/trim/animate")
            arrow = route.find("group[@along]/animate")
            self.assertEqual(arrow.get("attributeName"), "along")
            self.assertEqual(stripe.get("attributeName"), "end")
            for track in (stripe, arrow):
                self.assertEqual(track.get("fill"), "freeze")
                self.assertEqual([(int(k.get("frame")), float(k.get("value"))) for k in track],
                                 [(8, 0), (arrival, 1)])

    def test_pen_and_underline_follow_the_revised_writing_time(self):
        for finish in (62, 72, 77):
            root = ET.fromstring(hello.drawing(finish).ncf())
            self.assertEqual([node.get("d") for node in root.iter("path")].count(hello.HELLO), 1)
            word = root.find(".//shape/group[@along]/..")
            pen = word.find("group[@along]")
            self.assertEqual(pen.get("orient"), "none")
            ink = word.find("stroke/trim/animate")
            motion = pen.find("animate[@attributeName='along']")
            self.assertEqual([key.attrib for key in ink], [key.attrib for key in motion])
            self.assertEqual(int(ink[-1].get("frame")), finish)
            underline = root.findall(".//stroke/trim/animate")[-1]
            self.assertEqual([int(k.get("frame")) for k in underline], [finish + 4, finish + 18])
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "late"
            with self.assertRaisesRegex(ValueError, "short by 1 frame"):
                hello.write_film(folder, finish=78)
            self.assertFalse(folder.exists())

    def test_comet_tail_begins_across_the_seam_and_keeps_its_length(self):
        scene = ET.fromstring(orbit.drawing().ncf())
        path = scene.find(".//shape/group[@along]/..")
        self.assertTrue(path.find("path").get("d").endswith("Z"))
        head = path.find("group[@along]/animate")
        tails = path.findall("stroke/trim")[1:]
        self.assertEqual(len(tails), 6)
        for i, tail in enumerate(tails):
            start, end = tail.findall("animate")
            self.assertEqual([k.attrib for k in head], [k.attrib for k in end])
            for a, b in zip(start, end, strict=True):
                self.assertEqual(a.get("frame"), b.get("frame"))
                self.assertEqual(float(b.get("value")) - float(a.get("value")), (6 - i) / 32)


class Recipes(unittest.TestCase):
    def test_toast_against_ordinary_frame_arithmetic(self):
        for pop, rattle, pause, start, full in [
            (12, 6, 0, 24, 32),
            (24, 6, 0, 36, 44),
            (24, 18, 0, 42, 50),
            (24, 18, 4, 46, 54),
            (26, 18, 4, 48, 56),
        ]:
            with self.subTest(pop=pop, rattle=rattle, pause=pause):
                show = pop + max(12, rattle) + pause
                control = {"rise": (pop, pop + 12), "rattle": (pop, pop + rattle),
                           "title": (show, show + 8)}
                times = toast.timing(pop, rattle, pause)
                self.assertEqual(times["title"], (start, full))
                self.assertEqual(times, control)
                self.assertEqual(toast.opening(times).ncf(), toast.opening(control).ncf())

    def test_toast_keeps_the_cut_and_refuses_before_touching_either_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, last, late = (Path(tmp) / name for name in ("first", "last", "late"))
            toast.write_film(first)
            toast.write_film(last, pop=26, rattle=18, pause=4)
            before = {p.name: p.read_bytes() for p in last.iterdir()}
            for key in ("composition.timeline", "burnt.nothing"):
                self.assertEqual(before[key], (first / key).read_bytes())
            self.assertNotEqual(before["pop.nothing"], (first / "pop.nothing").read_bytes())
            for folder in (last, late):
                with self.assertRaisesRegex(ValueError, "ends at 61, deadline 60, short by 1 frame"):
                    toast.write_film(folder, pop=27, rattle=18, pause=4)
            self.assertFalse(late.exists())
            self.assertEqual(before, {p.name: p.read_bytes() for p in last.iterdir()})

    def test_postcard_waits_for_the_last_seed(self):
        for delay in (0, 6, 12, 20):
            times = postcard.timing(delay)
            bloom = max(24, delay + 24, 12 + 24)
            self.assertEqual(times["middle"], (delay, delay + 24))
            self.assertEqual(times["bloom"], (bloom, bloom + 20))
            self.assertEqual(times["wink"], (bloom + 26, bloom + 32))
        with self.assertRaisesRegex(ValueError, "short by 1 frame"):
            postcard.timing(40)

    def test_twist_is_a_standalone_drawing(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "twist"
            twist.write_film(folder)
            self.assertEqual((folder / "twist.nothing").read_bytes(), twist.twist().ncf())
            with self.assertRaises(FileExistsError):
                twist.write_film(folder)

    def test_handoffs_keep_each_revision_and_use_the_requested_cover(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            gauge.write_film(root / "gauge")
            original, revised = gauge.versions()
            self.assertNotEqual(original, revised)
            for name, drawing in [("original", original), ("revised", revised)]:
                path = root / "gauge" / f"{name}.nothing"
                self.assertEqual(path.read_bytes(), drawing.ncf())

            folder = root / "wave"
            wave_loop.write_film(folder)
            loop = n.Source(duration=2, fps=24, sample=wave_loop.wave)
            timeline = (folder / "composition.timeline").read_text().splitlines()
            self.assertEqual(len(timeline[2:]), 48)
            for frame, drawing in enumerate(loop.request(frames=range(48))):
                name = "cover.nothing" if frame == 36 else f"wave-{frame:02}.nothing"
                self.assertEqual(
                    timeline[frame + 2], f"[{frame},{frame + 1}) V1 {name}"
                )
                self.assertEqual((folder / name).read_bytes(), drawing.ncf())

    def test_two_trims_keep_the_previous_take_when_a_new_one_is_incomplete(self):
        # Bytes stand in for the entire PNG. Only numbering and timing matter here.
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for i in range(1001, 1011):
                (folder / f"{i}.png").write_bytes(str(i).encode())
            film = plates.two_cuts(plates.open_take(folder))
            order = [
                1001,
                1002,
                1003,
                1004,
                1006,
                1007,
                1003,
                1004,
                1006,
                1007,
                1008,
                1009,
            ]
            self.assertEqual(list(map(int, film.request(frames=range(12)))), order)
            (folder / "1003.png").write_bytes(b"replacement")
            (folder / "1006.png").unlink()
            with self.assertRaisesRegex(FileNotFoundError, "1006"):
                plates.open_take(folder)
            seeks = [11, 2, 6, 0, 5, 9, 2]
            self.assertEqual(
                list(map(int, film.request(frames=seeks))), [order[f] for f in seeks]
            )
