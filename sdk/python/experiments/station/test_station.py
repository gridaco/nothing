"""Revisions to a drawing and the edit should be independent."""

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

import nothing as n
import station


class StationTests(unittest.TestCase):
    def test_move_one_key_after_freeze_without_repainting_the_badge(self):
        scene = n.Scene(1280, 720, fps=24)
        route = station.draw_route(scene, 400)
        original = scene.freeze()
        before = original.ncf()
        route.set_key(frame=96, value=300)
        revised = scene.freeze()
        self.assertEqual(original.ncf(), before)
        self.assertNotEqual(revised, original)
        self.assertEqual(
            revised.ncf(),
            before.replace(b'frame="96" value="400"', b'frame="96" value="300"'),
        )
        fresh = n.Scene(1280, 720, fps=24)
        station.draw_route(fresh, 300)
        self.assertEqual(revised, fresh.freeze())

    def test_new_copy_reflows_without_touching_the_transcript_or_placing_letters(self):
        options = {"entrance": 8, "end_x": 400, "break_before": "d"}
        original = station.station(name="HARBOR", **options).ncf()
        longer = station.station(name="WATERFRONT", **options).ncf()
        self.assertEqual(longer, original.replace(b"HARBOR", b"WATERFRONT"))
        root = ET.fromstring(longer)
        self.assertEqual(
            ["".join(line.itertext()) for line in root.iter("text")],
            ["EAST WATERFRONT", "07", "Next stop, East", "Harbor."],
        )

    def test_a_late_entrance_can_meet_but_cannot_cross_the_shared_exit(self):
        scene = n.Scene(1280, 720, fps=24)
        before = scene.freeze()
        for start in (-1, True, 1.5, 33):
            with self.assertRaises(ValueError):
                station.title(scene, "PIER", start)
        self.assertEqual(before, scene.freeze())
        station.title(scene, "PIER", 32)
        root = ET.fromstring(scene.freeze().ncf())
        arrival = root.findall(".//span")[-1].find("fill/paint/solid/animate")
        exit_track = root.find("group/animate[@attributeName='opacity']")
        self.assertEqual(arrival[-1].get("frame"), "40")
        self.assertEqual(exit_track[0].get("frame"), "40")

    def test_reopening_a_trim_only_needs_the_files_in_its_own_directory(self):
        with TemporaryDirectory() as tmp:
            project = Path(tmp) / "review"
            station.write_review(project)
            with self.assertRaises(FileExistsError):
                station.write_review(project)
            for take in ("base", "revised"):
                folder = project / take
                self.assertEqual(
                    (folder / "station.nothing").read_bytes(),
                    (folder / "recut/station.nothing").read_bytes(),
                )
                self.assertIn(
                    "[72,120) V1 station.nothing in 64",
                    (folder / "recut/composition.timeline").read_text(),
                )
