"""Compare the public writers and check each revision against its intended change."""

import json
import subprocess
import unittest
from fractions import Fraction
from pathlib import Path
from xml.etree import ElementTree as ET

from nothing import Scene
from nothing.animation import seconds
from nothing.edit import Composition, Shot


HERE = Path(__file__).resolve().parent


class AuthoringParity(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Resolve Node's package self-reference through the checkout's public exports.
        result = subprocess.run(
            ["node", "--input-type=module"],
            cwd=HERE.parent / "js",
            input=(HERE / "author.mjs").read_bytes(),
            stdout=subprocess.PIPE,
            check=True,
        )
        cls.js = json.loads(result.stdout)

    def assertDocument(self, actual, expected):
        self.assertEqual(
            ET.canonicalize(actual, strip_text=True),
            ET.canonicalize(expected, strip_text=True),
        )

    def test_birds(self):
        page = Scene(416, 216, fps=24)
        page.sequence("bird-hop.nothing", start=0, duration=48)
        right = page.sequence("bird-hop.nothing", start=0, duration=48, at=(208, 0))
        original = page.freeze().ncf()
        right.delay("hop", frames=6)
        scale = 10**30
        right.parameter("blink", [(12, 0), (seconds(scale // 2 + 1, scale), 1)])
        revised = page.freeze().ncf()
        with self.assertRaises(ValueError):
            right.parameter("blink", [(8, 1), (8, 0)])
        self.assertEqual(page.freeze().ncf(), revised)
        right.parameter("blink", None)
        delayed = page.freeze().ncf()
        right.delay("hop", frames=0)
        self.assertEqual(page.freeze().ncf(), original)

        plain_js, directed_js, delayed_js = self.js["birds"]
        self.assertDocument(original, plain_js)
        self.assertDocument(revised, directed_js)
        self.assertDocument(delayed, delayed_js)
        expected = ET.fromstring(original)
        left, right_link = expected.findall("sequence")
        self.assertEqual(left.get("href"), "bird-hop.nothing")
        self.assertEqual(right_link.get("href"), left.get("href"))
        self.assertEqual(right_link.get("translate-x"), "208")
        self.assertIsNone(expected.find("sequence/performance"))
        cue = ET.SubElement(right_link, "performance", inputs="hop.delay=6f")
        self.assertDocument(delayed, ET.tostring(expected))
        cue.set("inputs", f"blink=0@12f,1@{scale // 2 + 1}/{scale}s hop.delay=6f")
        self.assertDocument(revised, ET.tostring(expected))

    def test_two_hops(self):
        page = Scene(160, 90, fps=Fraction(48000, 2002))
        lamp = page.group(at=(24, 45))
        lamp.circle(at=(0, 0), r=6, fill="#FF8054FF")
        hop = page.action("hop", duration=12)
        keys = [(0, 24), (6, 120), (12, 24)]
        bounce = hop.linear(lamp.x, keys)
        with self.assertRaisesRegex(ValueError, "play"):
            page.freeze()
        self.assertEqual(lamp.fps, Fraction(24000, 1001))
        hop.play(start=24)
        again = hop.play(start=48)
        first = page.freeze()
        before = first.ncf()
        keys[2] = (5, 24)
        with self.assertRaisesRegex(ValueError, r"keys\[2\].*24000/1001 fps"):
            lamp.x.linear(keys)
        self.assertEqual(page.freeze().ncf(), before)
        keys[2] = (12, 24)
        with self.assertRaisesRegex(ValueError, "hop"):
            lamp.x.set_key(frame=6, value=72)
        with self.assertRaises(TypeError):
            hop.linear(bounce, keys)
        with self.assertRaises(AttributeError):
            bounce.hold(keys)
        self.assertEqual(page.freeze().ncf(), before)
        bounce.set_key(frame=6, value=72)
        corrected = page.freeze().ncf()
        again.retime(start=54)
        final = page.freeze().ncf()
        self.assertEqual(first.ncf(), before)
        self.assertIn(b'value="120"', before)
        self.assertIn(b'begin="48f"', before)
        self.assertEqual(corrected, before.replace(b'value="120"', b'value="72"'))
        self.assertEqual(final, corrected.replace(b'begin="48f"', b'begin="54f"'))
        for py, js in zip((before, corrected, final), self.js["hops"], strict=True):
            self.assertDocument(py, js)

    def test_station(self):
        for kind in ("link", "shot"):
            with self.subTest(placement=kind):
                page = Scene(64, 32, fps=24)
                if kind == "shot":
                    film = Composition(64, 32, fps=24)
                    shot = Shot("train", page.freeze(), frames=48)
                    first = film.place(shot, start=0, duration=24, source_start=12)
                    again = film.place(shot, start=32, duration=8)

                    def capture():
                        return film.files()["main.nothing"]
                else:
                    first = page.sequence("train.nothing", start=0, duration=24, source_start=seconds(1, 2))
                    again = page.sequence("train.nothing", start=32, duration=8)

                    def capture():
                        return page.freeze().ncf()

                expected = ET.fromstring(capture())
                train, _ = expected.findall("sequence")
                first.crop(start=6)
                self.assertEqual(first.source_time(6), seconds(18, 24))
                with self.assertRaises(ValueError):
                    first.source_time(24)
                states = [(capture(), "6f", "18f", "3/4s")]
                first.move(start=9)
                states.append((capture(), "9f", "18f", "3/4s"))
                first.slip(source_start=24 if kind == "shot" else seconds(1))
                states.append((capture(), "9f", "18f", "1s"))
                with self.assertRaises(ValueError if kind == "shot" else TypeError):
                    first.replace_window(start=2, duration=26, source_start=24)
                self.assertEqual(capture(), states[-1][0])
                first.replace_window(start=2, duration=26, source_start=6 if kind == "shot" else seconds(1, 4))
                self.assertEqual(again.source_time(32), seconds(0))
                states.append((capture(), "2f", "26f", "1/4s"))
                if kind == "link":
                    first.replace_window(start=seconds(1, 48), duration=24, source_start=seconds(0))
                    first.crop(start=6)
                    with self.assertRaises(ValueError):
                        first.source_time(seconds(49, 48))
                    states.append((capture(), "6f", "37/48s", "11/48s"))

                for (py, begin, dur, head), js in zip(states, self.js[kind], strict=True):
                    train.attrib.update({"begin": begin, "dur": dur, "source-start": head})
                    self.assertDocument(py, ET.tostring(expected))
                    self.assertDocument(py, js)

    def test_parade(self):
        js = self.js["parade"]
        scene = Scene(40, 40, fps=24)
        paw = scene.group()
        paw.circle(at=(20, 20), r=8, fill="#FF8054FF")
        wave = scene.action("wave", duration=12)
        wave.linear(paw.y, [(0, 0), (12, -8)])
        play = wave.play(start=0, rate=Fraction(3, 2), repeat=2, fade_in=6)
        original = scene.freeze().ncf()
        with self.assertRaisesRegex(ValueError, "fades"):
            play.retime(start=8, fade_out=11)
        self.assertEqual(scene.freeze().ncf(), original)
        play.retime(start=8, fade_out=seconds(5, 12))
        shot = Shot("paw", scene.freeze(), frames=48)
        film = Composition(600, 40, fps=24)
        cast = []
        for seat in range(15):
            for start in (0, 48, 96):
                copy = film.place(shot, start=start, duration=48)
                x = seat * 40
                track = copy.x.linear([(0, x), (12, x)], fill="freeze")
                cast.append((copy, track, x))

        before = film.files()
        self.assertEqual(set(before), {"main.nothing", "paw.nothing"})
        self.assertDocument(before["paw.nothing"], js["shot"])
        self.assertDocument(before["main.nothing"], js["main"])
        expected = ET.fromstring(original)
        expected.find("action/play").attrib.update({"begin": "8f", "fade-out": "5/12s"})
        self.assertDocument(before["paw.nothing"], ET.tostring(expected))
        with self.assertRaisesRegex(ValueError, "frame=12"):
            cast[0][1].set_key(at=seconds(1, 2), value=5)
        self.assertEqual(film.files(), before)
        self.assertEqual(len(js["edits"]), 45)
        self.assertEqual(len(ET.fromstring(js["main"]).findall("sequence")), 45)
        for index, (copy, track, x) in enumerate(cast):
            with self.subTest(placement=index):
                copy.delay("wave", frames=3)
                track.set_key(frame=12, value=x + 5)
                changed = film.files()
                self.assertEqual(set(changed), set(before))
                self.assertEqual(changed["paw.nothing"], before["paw.nothing"])
                self.assertDocument(changed["main.nothing"], js["edits"][index])
                expected = ET.fromstring(before["main.nothing"])
                owner = expected.findall("sequence")[index]
                ET.SubElement(owner, "performance", inputs="wave.delay=3f")
                owner.find("animate/key[@frame='12']").set("value", str(x + 5))
                self.assertDocument(changed["main.nothing"], ET.tostring(expected))
                copy.delay("wave", frames=0)
                track.set_key(frame=12, value=x)
                self.assertEqual(film.files(), before)


if __name__ == "__main__":
    unittest.main()
