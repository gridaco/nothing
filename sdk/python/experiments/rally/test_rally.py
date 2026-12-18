"""Consumer checks for RALLY. Run against the installed wheel."""

import tempfile
import unittest
import wave
from fractions import Fraction
from pathlib import Path
from xml.etree import ElementTree as ET

import rally


class Rally(unittest.TestCase):
    def test_every_row_samples_the_same_editable_word_on_a_different_strip(self):
        for vertical, count, repeats, height, top in [
            (False, 12, 1, 70, 120), (True, 6, 3, 100, 60),
        ]:
            with self.subTest(vertical=vertical):
                files = rally.serve(vertical)
                source = ET.fromstring(files["serve.nothing"])
                self.assertEqual([text.text for text in source.iter("text")], ["SERVE"])
                self.assertEqual(int(source.get("height")), height)
                crop = source.find("group/animate")
                offsets = {int(k.get("frame")): int(k.get("value")) for k in crop}
                self.assertEqual(len(offsets), count)
                root = ET.fromstring(files["main.nothing"])
                strips = [s for s in root if s.get("href") == "./serve.nothing"]
                self.assertEqual(len(strips), count * repeats)
                for i, strip in enumerate(strips):
                    frame = Fraction(strip.get("source-start")[:-1]) * 60
                    self.assertEqual(frame, i % count * 120)
                    self.assertEqual(offsets[frame], -top - i % count * height)
                    self.assertEqual(int(strip.get("translate-y")), top + i*height)
                    self.assertEqual(strip.get("dur"), "120f")

    def test_both_layouts_have_the_same_five_cuts_and_no_required_audio(self):
        for vertical, size in [(False, "1920x1080"), (True, "1080x1920")]:
            with self.subTest(vertical=vertical), tempfile.TemporaryDirectory() as temp:
                folder = Path(temp) / "cut"
                rally.build(folder, vertical=vertical)
                lines = (folder / "composition.timeline").read_text().splitlines()
                self.assertEqual(lines[1], f"composition fps 60/1 size {size}")
                images = [line.split() for line in lines if line.startswith("[")]
                self.assertEqual([item[0] for item in images],
                                 ["[0,120)", "[120,240)", "[240,390)", "[390,510)", "[510,720)"])
                for _, track, name in images:
                    self.assertEqual(track, "V1")
                    scene = ET.parse(folder / name).getroot()
                    self.assertEqual(f'{scene.get("width")}x{scene.get("height")}', size)
                cover = ET.parse(folder / "thumbnail.nothing").find("sequence")
                self.assertEqual(cover.get("href"), "./rally.nothing")
                self.assertEqual(cover.get("source-start"), "2s")
                self.assertFalse((folder / "effects.wav").exists())
                with self.assertRaises(FileExistsError):
                    rally.build(folder, vertical=vertical)

    def test_effects_end_in_silence_inside_the_twelve_second_picture(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp) / "spot"
            rally.build(folder, sound=True)
            self.assertIn("[0,720) A1 effects.wav", (folder / "composition.timeline").read_text())
            with wave.open(str(folder / "effects.wav"), "rb") as audio:
                self.assertEqual((audio.getnchannels(), audio.getframerate()), (2, 48000))
                self.assertEqual(audio.getnframes(), 12 * 48000)
                samples = audio.readframes(audio.getnframes())
                self.assertTrue(any(samples))
                self.assertFalse(any(samples[-4*48000:]))
