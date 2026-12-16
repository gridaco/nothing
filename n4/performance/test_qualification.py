"""Deterministic protocol tests. No devices, project files or timing limits."""

import hashlib
from io import BytesIO
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from build_pair import save, sha
from frames import compare, read_frames
from native import eligible, play
from playback import score
from qualify import attempt, history, input_id, read_plan


def receipt():
    # 30000/1001 gives 1601.6 audio samples per address. Frame 1 starts
    # at sample 1602. Frame 2 arrives after audio EOF and earns no credit.
    return {
        "video_driver": "cocoa", "audio_driver": "coreaudio", "inspector": {},
        "project_frames": 3, "fps": [30000, 1001], "project_open_to_first_picture_ms": 10,
        "last_requested_frame": 2, "last_displayed_frame": 2,
        "playback_trace": {
            "trigger": "first-usable", "thumbnails_at_play": 2, "thumbnails_expected": 3,
            "project_open_to_play_ms": 12, "picture_hold_audio_samples": 100,
            "audio": {"monitor_muted": True, "delivered_sample_frames": 4805,
                      "starved_sample_frames": 24},
            "space_to_first_play_picture_us": 9000, "space_to_parked_end_us": 120000,
            "final_picture_arrived_while_parked": True,
            "presents_us_frame_cursor_audio_sample_wants_play": [
                [9000, 0, 0, 0, True], [19000, 0, 0, 512, True],
                [75734, 1, 1, 1601, True], [117000, 2, 2, 4805, False]],
            "shots": [
                {"span": [0, 1], "presented_during_play": 1, "within_audio_slot": 1,
                 "by_wall_deadline": 1, "longest_picture_hold_us": 10000},
                {"span": [1, 3], "presented_during_play": 1, "within_audio_slot": 0,
                 "by_wall_deadline": 0, "longest_picture_hold_us": 41266}],
        },
    }


class Playback(unittest.TestCase):
    def test_fractional_rate_duplicate_and_parked(self):
        r = score(receipt())
        self.assertEqual((r["playing"], r["duplicates"], r["missing"]), (2, 1, 1))
        self.assertEqual((r["in_slot"], r["on_wall"], r["expected_samples"]), (1, 1, 4805))
        self.assertEqual((r["starved"], r["hold_samples"]), (24, 100))
        self.assertTrue(r["parked_eof"])

    def test_half_open_boundaries(self):
        d = receipt()
        t = d["playback_trace"]
        t["presents_us_frame_cursor_audio_sample_wants_play"][2] = [75733, 1, 1, 1602, True]
        t["shots"][1].update(within_audio_slot=1, by_wall_deadline=1, longest_picture_hold_us=41267)
        self.assertEqual(score(d)["in_slot"], 2)

    def test_inconsistent_reports(self):
        for key, value in [("trigger", "filmstrip"), ("space_to_parked_end_us", 7000),
                           ("final_picture_arrived_while_parked", False)]:
            d = receipt()
            d["playback_trace"][key] = value
            with self.assertRaises(ValueError):
                score(d)
        d = receipt()
        d["playback_trace"]["shots"][1]["presented_during_play"] += 1
        with self.assertRaises(ValueError):
            score(d)

    base = dict(power="ac", low_power=False, active=True, console=True, locked=False,
                thermal=0, competing_jobs=0, display=1, width=800, height=450,
                refresh=60, output=2, physical_hz=48000)

    def test_conditions(self):
        base = self.base
        eligible(base, "ac", base)
        for key, value in [("thermal", 2), ("locked", True), ("display", 2),
                           ("power", "battery"), ("competing_jobs", 1)]:
            with self.assertRaises(ValueError):
                eligible({**base, key: value}, "ac", base)


    @patch("native.observe")
    @patch("native.subprocess.Popen")
    def test_block_order_and_receipts(self, launch, observe):
        observe.return_value = {**self.base, "window": [800, 450]}
        child = launch.return_value.__enter__.return_value
        child.poll.side_effect = [None, None, 0] * 4
        child.wait.side_effect = [subprocess.TimeoutExpired("player", 1), 0] * 4
        child.returncode = 0
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)

            def simulate(args, **kwargs):
                save(Path(args[-1]), receipt())
                return launch.return_value

            launch.side_effect = simulate
            scores = play(root, root / "conditions", root, root / "input", "BAAB", "ac", 60)
            self.assertEqual([r["run"] for r in scores], ["1B", "2A", "3A", "4B"])
            self.assertEqual([Path(c.args[0][2]).parent.name for c in launch.call_args_list],
                             list("BAAB"))
            self.assertTrue(all(r["parked_eof"] and r["starved"] == 24 for r in scores))

    @patch("native.observe")
    @patch("native.subprocess.Popen")
    def test_blocked_before_launch(self, launch, observe):
        observe.return_value = {**self.base, "competing_jobs": 1}
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            with self.assertRaises(ValueError):
                play(root, root / "conditions", root, root / "input", "ABBA", "ac", 60)
        launch.assert_not_called()


def stream(rgba=b"abcd"):
    header = dict(size=[1, 1], duration=1, fps=[15, 1], adapter="test", open_bytes=None)
    frame = dict(address=0, render={"painter": "gpu", "fidelity": "raster"}, diagnostics=[],
                 draft=0, preview=0, pitch=256, gpu_paints=1, device_bytes=None)
    return BytesIO((json.dumps(header) + "\n" + json.dumps(frame) + "\n").encode()
                   + rgba + b'{"idle_250ms":null,"closed_250ms":null,"closed_1000ms":null}\n')


class Frames(unittest.TestCase):
    def test_complete_and_truncated(self):
        report = read_frames(stream(), None, "gpu")
        self.assertIsNone(report["sampled_max_bytes"])
        self.assertEqual(report["rows"][0]["rgba"], hashlib.sha256(b"abcd").hexdigest())
        for data, requests, painter in [(stream(), [1], "gpu"), (stream(), [0], "cpu"),
                                        (stream(b""), None, "gpu")]:
            with self.assertRaises(ValueError):
                read_frames(data, requests, painter)

    def test_history_and_work_are_independent(self):
        a, b, c = [read_frames(stream(data), [0], "gpu") for data in (b"abcd", b"abcd", b"abc0")]
        b["rows"][0]["gpu_paints"] = 0
        reports = [("A", "a", a), ("B", "b", b)]
        results = compare(reports)
        self.assertEqual(results["A/B"]["exact_output"], "supported")
        self.assertIn("gpu_paints", results["A/B"]["differences"])
        self.assertNotIn("A/A", results)
        with self.assertRaises(ValueError):
            compare(reports + [("B", "return", c)])
        repeated = compare(reports + [("B", "return", c), ("A", "return", a)])
        self.assertEqual(repeated["A/A"]["exact_output"], "supported")
        self.assertEqual(repeated["B/B"]["exact_output"], "contradicted")
        self.assertEqual(repeated["A/B"]["exact_output"], "contradicted")
        b["rows"][0]["diagnostics"] = ["unexpected"]
        self.assertEqual(compare(reports)["A/B"]["exact_output"], "contradicted")


class Evidence(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        save(self.root / "plan.json", {"schema": 1})
        (self.root / "plan.sha256").write_text(sha(self.root / "plan.json"))

    def test_frozen_input(self):
        project = self.root / "input"
        project.mkdir()
        asset = project / "asset"
        asset.write_bytes(b"x")
        manifest = self.root / "list"
        manifest.write_text(sha(asset) + "  ./asset\n")
        self.assertEqual(input_id(project), input_id(project, manifest))
        extra = project / "extra"
        extra.write_bytes(b"x")
        with self.assertRaises(ValueError):
            input_id(project, manifest)
        extra.unlink()
        asset.write_bytes(b"y")
        with self.assertRaises(ValueError):
            input_id(project, manifest)
        extra.symlink_to(asset)
        with self.assertRaises(ValueError):
            input_id(project)

    def test_resume_whole_block_only(self):
        def interrupted(raw):
            (raw / "1A.json").write_text("partial")
            raise KeyboardInterrupt

        with self.assertRaises(KeyboardInterrupt):
            attempt(self.root, "ABBA", interrupted)
        (self.root / "ABBA-002").mkdir()  # no final checkpoint after process termination
        attempt(self.root, "ABBA", lambda raw: [1, 2, 3, 4])
        results = [r for _, r in history(self.root, "ABBA")]
        self.assertEqual([r["state"] for r in results], ["incomplete", "incomplete", "complete"])
        self.assertEqual(results[2]["summary"], [1, 2, 3, 4])
        with self.assertRaises(ValueError):
            attempt(self.root, "ABBA", interrupted)
        (self.root / "ABBA-001/raw/1A.json").write_text("changed")
        with self.assertRaises(ValueError):
            list(history(self.root, "ABBA"))

    def test_plan_changed(self):
        self.assertEqual(read_plan(self.root)["schema"], 1)
        save(self.root / "plan.json", {"schema": 1, "walk": [9]})
        with self.assertRaises(ValueError):
            read_plan(self.root)
