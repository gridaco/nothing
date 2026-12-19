"""Distinguish portable NCF gain and source clocks from Nothing audio admission."""

import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest
import wave
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds

CLI = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")


@unittest.skipUnless(CLI, "set NOTHING_BIN to check NCF audio")
class Handoff(unittest.TestCase):
    def setUp(self):
        self.folder = Path(self.enterContext(TemporaryDirectory()))
        self.page = n.Scene(320, 180, fps=24)

    def silence(self, *, rate=48_000, channels=2):
        with wave.open(str(self.folder / "quiet.wav"), "wb") as audio:
            audio.setnchannels(channels)
            audio.setsampwidth(2)
            audio.setframerate(rate)
            audio.writeframes(bytes(rate * channels * 2))

    def check(self, refusal=None):
        path = self.folder / "scene.nothing"
        path.write_bytes(self.page.freeze().ncf())
        result = subprocess.run([CLI, "check", path],
                                capture_output=True, text=True)
        if refusal is None:
            self.assertEqual(result.returncode, 0, result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(refusal, result.stderr)

    def test_audio_window_accepts_gain_keys_and_a_revision_at_one_sample(self):
        self.silence()
        take = self.page.sequence("quiet.wav", start=0, duration=12, gain=.5)
        self.check()
        first = seconds(1, 48_000)
        curve = take.gain.linear([(0, .5), (first, .75), (11, 1)], fill="freeze")
        approved = self.page.freeze()
        self.check()
        with self.assertRaises(ValueError):
            curve.set_key(at=first, value=-.1)
        self.assertEqual(self.page.freeze(), approved)
        curve.set_key(at=first, value=0)
        key = ET.fromstring(self.page.freeze().ncf()).find("sequence/animate/key[@time='1/48000s']")
        self.assertEqual(key.get("value"), "0")
        self.check()

    def test_adding_sound_to_a_child_preserves_both_parent_gain_tracks(self):
        child = n.Scene(320, 180, fps=24)
        child.circle(at=(90, 90), r=8, fill="white")
        path = self.folder / "child.nothing"
        path.write_bytes(child.freeze().ncf())
        take = self.page.sequence("child.nothing", start=0, duration=12, gain=.5)
        fade = take.gain.linear([(0, .5), (11, 1)])
        title = self.page.sequence(start=0, duration=12)
        title.content.circle(at=(30, 30), r=8, fill="red")
        title_gain = title.gain.linear([(0, 0), (11, 1)])
        before = self.page.freeze()
        self.check()

        self.silence()
        child.sequence("quiet.wav", start=2, duration=4)
        path.write_bytes(child.freeze().ncf())
        self.check()
        self.assertEqual(self.page.freeze(), before)

        fade.set_key(frame=11, value=.25)
        expected = ET.fromstring(before.ncf())
        expected[0].find("animate/key[@frame='11']").set("value", "0.25")
        self.assertEqual(ET.tostring(ET.fromstring(self.page.freeze().ncf())), ET.tostring(expected))
        self.check()
        title_gain.set_key(frame=11, value=.75)
        expected[1].find("animate/key[@frame='11']").set("value", "0.75")
        self.assertEqual(ET.tostring(ET.fromstring(self.page.freeze().ncf())), ET.tostring(expected))
        self.check()

    def test_half_sample_slip_fails_and_one_sample_recovers(self):
        self.silence()
        take = self.page.sequence("quiet.wav", start=0, duration=12)
        take.slip(source_start=seconds(1, 96_000))
        self.assertIn(b'source-start="1/96000s"', self.page.freeze().ncf())
        self.check("48 kHz sample grid")
        take.slip(source_start=seconds(1, 48_000))
        self.assertIn(b'source-start="1/48000s"', self.page.freeze().ncf())
        self.check()

    def test_only_the_resource_changes_for_rate_and_channel_refusals(self):
        self.page.sequence("quiet.wav", start=0, duration=12)
        self.silence(rate=44_100)
        self.check("stereo 48 kHz PCM")
        self.silence(channels=1)
        self.check("stereo 48 kHz PCM")
        self.silence()
        self.check()
