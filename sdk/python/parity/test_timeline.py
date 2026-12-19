"""Reopen project edits in Nothing and compare the reader's occurrences and exact clocks."""

import os
from fractions import Fraction
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest
import wave

import nothing as n
from nothing.animation import seconds
from nothing.timeline import Timeline

CLI = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")


@unittest.skipUnless(CLI, "set NOTHING_BIN to inspect saved timelines")
class Handoff(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.card = n.Scene(64, 36, fps=30, background="#203040FF").freeze()

    def inspect(self, files, folder=""):
        for name, content in files.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
        result = subprocess.run([CLI, "inspect", self.root / folder],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def test_nested_in_point_preserves_fractional_scene_frames(self):
        # Recreate timeline/conformance/nested-in-point with the shared card inside the project.
        child = Timeline(64, 36, fps=24)
        card = child.place("card.nothing", track="V1", start=2, duration=10, source_start=6)
        film = Timeline(64, 36, fps=24)
        reprise = film.place("reprise", track="V1", start=10, duration=6, source_start=4)
        files = film.files(drawings={"card.nothing": self.card}, timelines={"reprise": child})
        result = self.inspect(files)
        self.assertEqual(result["duration"], 16)
        outer, = result["placements"]
        inner, = outer["children"]
        self.assertEqual((outer["project"], outer["in"]), ([10, 16], 4))
        self.assertEqual((inner["local"], inner["project"], inner["in"]), ([2, 12], [10, 16], 8))
        self.assertEqual(inner["definition"], "card.nothing")
        self.assertEqual(result["definitions"]["reprise"]["rows"][0]["in"], 6)
        rate = Fraction(*result["fps"])
        for frame, source_frame in [(10, 10), (15, Fraction(65, 4))]:
            elapsed = frame - inner["project"][0]
            expected = seconds((inner["in"] + elapsed) / rate)
            self.assertEqual(expected, seconds(source_frame, 30))
            self.assertEqual(card.source_time(reprise.source_time(frame)), expected)
        with self.assertRaises(ValueError):
            reprise.source_time(16)

    def test_reopening_the_child_recovers_markers_hidden_by_the_parent_trim(self):
        child = Timeline(64, 36, fps=24)
        card = child.place("card.nothing", track="V1", start=2, duration=10, source_start=6)
        card.marker("head", at=7)
        card.marker("flash", at=8)
        card.marker("fade", at=12, end=15)
        child.marker("intro", at=2, end=5)
        child.marker("out", at=10)
        film = Timeline(64, 36, fps=24)
        film.place("reprise", track="V1", start=10, duration=6, source_start=4)
        files = film.files(drawings={"card.nothing": self.card}, timelines={"reprise": child})
        markers = self.inspect(files)["markerOccurrences"]
        self.assertEqual({m["id"]: (m["exactStart"], m["exactEnd"]) for m in markers}, {
            "flash": ("10", None), "fade": ("14", "16"), "intro": ("10", "11"),
        })
        self.assertTrue(all(m["projected"] for m in markers))
        reopened = self.inspect({}, "reprise")
        local = {m["id"]: m for m in reopened["markerOccurrences"]}
        self.assertEqual(local["head"]["exactStart"], "3")
        self.assertEqual(local["out"]["exactStart"], "10")
        self.assertEqual(local["fade"]["exactEnd"], "11")
        self.assertEqual(local["intro"]["exactStart"], "2")

    def test_only_the_recut_occurrence_moves_its_source_cue_at_ntsc_rate(self):
        film = Timeline(64, 36, fps=Fraction(30_000, 1001), name='Take "B" #2')
        title = "take #2.nothing"
        film.place(title, track="V1", start=0, duration=12)
        take = film.place(title, track="V1", start=16, duration=16, source_start=4)
        take.marker("early", at=6)
        take.marker("light", at=seconds(1, 2), label='Light "on" #2')
        film.marker("ruler", at=seconds(1, 2))
        before = self.inspect(film.files(drawings={title: self.card}))
        take.move(start=18)
        take.crop(start=20, end=32)
        take.slip(source_start=7)
        after = self.inspect(film.files(drawings={title: self.card}))
        self.assertEqual(after["name"], 'Take "B" #2')
        self.assertEqual(after["fps"], [30_000, 1001])
        kept, changed = after["placements"]
        self.assertEqual(kept, before["placements"][0])
        self.assertEqual((changed["project"], changed["in"]), ([20, 32], 7))
        markers = {m["id"]: m for m in after["markerOccurrences"]}
        self.assertFalse(markers["early"]["visible"])
        self.assertEqual(markers["early"]["exactStart"], "19")
        self.assertEqual(markers["light"]["label"], 'Light "on" #2')
        self.assertEqual(markers["ruler"]["exactStart"], "15000/1001")
        cue = Fraction(markers["light"]["exactStart"])
        self.assertEqual(cue, 13 + Fraction(15_000, 1001))
        self.assertEqual(take.source_time(seconds(cue * Fraction(1001, 30_000))), seconds(1, 2))

    def silence(self):
        with wave.open(str(self.root / "quiet.wav"), "wb") as sound:
            sound.setnchannels(2)
            sound.setsampwidth(2)
            sound.setframerate(48_000)
            sound.writeframes(bytes(48_000 * 4))

    def test_disabled_picture_and_sound_still_count_toward_duration(self):
        self.silence()
        film = Timeline(64, 36, fps=24)
        film.place("quiet.wav", track="A3", start=8, duration=16, source_start=4)
        film.place("card.nothing", track="V2", start=4, duration=12)
        film.place("card.nothing", track="V1", start=0, duration=8)
        film.track("A3", enabled=False)
        film.track("V2", enabled=False)
        result = self.inspect(film.files(drawings={"card.nothing": self.card}))
        self.assertEqual(result["duration"], 24)
        rows = result["placements"]
        self.assertEqual([(r["track"], r["enabled"]) for r in rows],
                         [("V1", True), ("V2", False), ("A3", False)])
        self.assertEqual((rows[-1]["project"], rows[-1]["in"]), ([8, 24], 4))

    def test_insert_and_excerpt_resume_picture_caption_and_sound_together(self):
        self.silence()
        film = Timeline(64, 36, fps=24)
        shot = film.place("card.nothing", track="V1", start=4, duration=20, source_start=96)
        film.place("caption.nothing", track="V5", start=0, duration=24, source_start=12)
        film.place("quiet.wav", track="A3", start=0, duration=24)
        film.marker("beat", at=10)
        shot.marker("before", at=101)
        shot.marker("resume", at=102)
        pause = film.with_gap(at=10, duration=48)
        close = pause.excerpt(start=56, duration=16)
        files = pause.files(drawings={"card.nothing": self.card, "caption.nothing": self.card},
                            timelines={"close": close})
        master = self.inspect(files)
        excerpt = self.inspect({}, "close")
        self.assertEqual((master["duration"], excerpt["duration"]), (72, 16))
        for edit, start in [(master, 58), (excerpt, 2)]:
            resumed = {row["track"]: row["in"] for row in edit["placements"]
                       if row["project"] == [start, start + 14]}
            self.assertEqual(resumed, {"V1": 102, "V5": 22, "A3": 10})
            marks = {m["id"]: m["exactStart"] for m in edit["markerOccurrences"]}
            self.assertEqual(marks["beat"], str(start))
            self.assertEqual(marks["resume"], str(start))
        self.assertEqual({m["id"] for m in excerpt["markerOccurrences"]}, {"beat", "resume"})
