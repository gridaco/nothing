"""Deterministic protocol tests. No devices, project files or timing limits."""

import hashlib
from io import BytesIO
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from build_pair import artifacts, engine_names, player_target, probe_entry, save, sha, workspace_in
from frames import compare, read_frames
from native import FLAGS, activity, eligible, play
from playback import score
from qualify import attempt, history, input_id, read_plan, sequence, status


def manifest(command):
    return (f'[package]\nname = "{command}-engine"\ndefault-run = "{command}"\n'
            f'[[bin]]\nname = "{command}"\n[[bin]]\nname = "{command}-player"\n')


def workspaces(pair):
    for name, command in [("A/archive", "former"), ("B/runtime", "nothing")]:
        engine = pair / name / "engine"
        engine.mkdir(parents=True)
        (engine / "Cargo.toml").write_text(manifest(command))


def receipt():
    # 30000/1001 gives 1601.6 audio samples per address. Frame 1 starts
    # at sample 1602. Frame 2 arrives after audio EOF and earns no credit.
    return {
        "video_driver": "cocoa", "audio_driver": "coreaudio", "inspector": {},
        "project_frames": 3, "fps": [30000, 1001], "project_open_to_first_picture_ms": 10,
        "last_requested_frame": 2, "last_displayed_frame": 2,
        "playback_trace": {
            "schema": 2, "opening_pictures": 1, "drawable_sizes": [[1600, 900]],
            "project_size": [16, 16],
            "pictures": [{"frame": f, "size": [16, 16], "cached": False,
                          "target": [16, 16], "readback": [16, 16], "diagnostics": [],
                          "render": {"painter": "gpu", "fidelity": "raster"}}
                         for f in [0, 0, 0, 1, 2]],
            "trigger": "first-usable", "thumbnails_at_play": 2, "thumbnails_expected": 3,
            "project_open_to_play_ms": 12, "picture_hold_audio_samples": 100,
            "audio": {"monitor_muted": True, "silent_mix": False, "delivered_sample_frames": 4805,
                      "starved_sample_frames": 24},
            "space_to_first_play_picture_us": 9000, "space_to_parked_end_us": 120000,
            "final_picture_arrived_while_parked": True,
            "presents_us_frame_cursor_audio_sample_wants_play": [
                [9000, 0, 0, 0, True], [19000, 0, 0, 512, True],
                [75734, 1, 1, 1601, True], [117000, 2, 2, 4805, False]],
            "shots": [
                {"span": [0, 1], "presented_during_play": 1, "within_audio_slot": 1,
                 "by_wall_deadline": 1, "longest_picture_hold_us": 66734},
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
        self.assertEqual(r["max_hold_us"], 66734)
        self.assertEqual(r["delivery_delta_samples"], 0)

    def test_half_open_boundaries(self):
        d = receipt()
        t = d["playback_trace"]
        t["presents_us_frame_cursor_audio_sample_wants_play"][2] = [75733, 1, 1, 1602, True]
        t["shots"][0]["longest_picture_hold_us"] = 66733
        t["shots"][1].update(within_audio_slot=1, by_wall_deadline=1, longest_picture_hold_us=41267)
        self.assertEqual(score(d)["in_slot"], 2)

    def test_player_fallback_and_recovery(self):
        for i in (0, 3):
            d = receipt()
            pic = d["playback_trace"]["pictures"][i]
            pic["render"]["painter"] = "cpu"
            pic["diagnostics"] = [{"code": "gpu_artwork_failed", "recovery": "cpu_artwork"}]
            issues = score(d)["delivery_issues"]
            self.assertEqual(issues["unexpected painter or fidelity"], i)
            self.assertEqual(issues["render recovery"], i)
        d = receipt()
        t = d["playback_trace"]
        t["pictures"][1].update(cached=True, target=None, readback=None)
        self.assertFalse(score(d)["delivery_issues"])
        t["drawable_sizes"].append([1200, 750])
        self.assertIn("drawable changed", score(d)["delivery_issues"])
        t["pictures"].pop()
        with self.assertRaises(ValueError):
            score(d)

    def test_cached_and_new_target_must_be_native(self):
        d = receipt()
        t = d["playback_trace"]
        t["pictures"][1].update(cached=True, target=None, readback=None, size=[8, 8])
        self.assertIn("unexpected target", score(d)["delivery_issues"])
        t["pictures"][1]["size"] = [16, 16]
        t["pictures"][2]["target"] = [8, 8]
        self.assertIn("unexpected target", score(d)["delivery_issues"])
        t["pictures"][2]["target"] = [16, 16]
        t["pictures"][3]["render"]["fidelity"] = "draft"
        self.assertIn("unexpected painter or fidelity", score(d)["delivery_issues"])

    def test_audio_domains_and_origin(self):
        for field, bad in (("starved_sample_frames", -1), ("delivered_sample_frames", 0),
                           ("delivered_sample_frames", 4804.5), ("silent_mix", True)):
            d = receipt()
            d["playback_trace"]["audio"][field] = bad
            with self.assertRaises(ValueError):
                score(d)
        d = receipt()
        t = d["playback_trace"]
        t["audio"].update(silent_mix=True, starved_sample_frames=0)
        self.assertTrue(score(d)["silent_mix"])
        t["presents_us_frame_cursor_audio_sample_wants_play"][0][3] = 1
        with self.assertRaises(ValueError):
            score(d)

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

    def test_only_the_measured_players_own_audio_decode_is_internal(self):
        snapshot = "11 10 80 /bin/ffmpeg\n10 9 50 /bin/nothing-player"
        self.assertEqual(activity(snapshot, 9), (10, 0, 1))
        self.assertEqual(activity(snapshot, None), (None, 2, 0))
        self.assertEqual(activity(snapshot + "\n12 99 0 /bin/ffmpeg", 9), (10, 1, 1))
        self.assertEqual(activity(snapshot + "\n13 10 40 /bin/rustc", 9), (10, 1, 1))
        self.assertEqual(activity(snapshot + "\n13 99 30 /bin/nothing-host", 9), (10, 1, 1))
        self.assertEqual(activity(snapshot + "\n13 99 30 /bin/former-player", 9,
                                  {"nothing", "former"}), (10, 1, 1))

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
        child.poll.side_effect = [None, None, None, 0] * 4
        child.wait.side_effect = [subprocess.TimeoutExpired("player", 1), 0] * 4
        child.returncode = 0
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            workspaces(root)

            def simulate(args, **kwargs):
                save(Path(args[-1]), receipt())
                return launch.return_value

            launch.side_effect = simulate
            scores = play(root, root / "conditions", root, root / "input", "BAAB", "ac", 60)
            self.assertEqual([r["run"] for r in scores], ["1B", "2A", "3A", "4B"])
            self.assertEqual([Path(c.args[0][2]).parent.name for c in launch.call_args_list],
                             list("BAAB"))
            self.assertEqual([c.kwargs["cwd"].name for c in launch.call_args_list],
                             ["runtime", "archive", "archive", "runtime"])
            self.assertTrue(all(r["parked_eof"] and r["starved"] == 24 for r in scores))

    @patch("native.observe")
    @patch("native.subprocess.Popen")
    def test_window_loss_or_resize_after_first_observation(self, launch, observe):
        child = launch.return_value.__enter__.return_value
        for change in ({}, {"window": [700, 400]}):
            observe.side_effect = [self.base, self.base, {**self.base, "window": [800, 450]},
                                   {**self.base, **change}]
            child.poll.side_effect = [None, None, None, None, 0]
            child.wait.side_effect = subprocess.TimeoutExpired("player", 1)
            with tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                workspaces(root)
                with self.assertRaisesRegex(ValueError, "window"):
                    play(root, root / "conditions", root, root / "input", "ABBA", "ac", 60)

    @patch("native.observe")
    @patch("native.subprocess.Popen")
    def test_blocked_before_launch(self, launch, observe):
        observe.return_value = {**self.base, "competing_jobs": 1}
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            workspaces(root)
            with self.assertRaises(ValueError):
                play(root, root / "conditions", root, root / "input", "ABBA", "ac", 60)
        launch.assert_not_called()


def stream(rgba=b"abcd", painter="gpu"):
    header = dict(size=[1, 1], duration=1, fps=[15, 1], adapter="test", open_bytes=None)
    frame = dict(address=0, render={"painter": painter, "fidelity": "raster"}, diagnostics=[],
                 draft=0, preview=0, pitch=256, gpu_paints=1, device_bytes=None, generation=0)
    return BytesIO((json.dumps(header) + "\n" + json.dumps(frame) + "\n").encode()
                   + rgba + b'{"idle_250ms":null,"closed_250ms":null,"closed_1000ms":null}\n')


class Frames(unittest.TestCase):
    def test_complete_and_truncated(self):
        report = read_frames(stream(), None)
        self.assertIsNone(report["sampled_max_bytes"])
        self.assertEqual(report["rows"][0]["rgba"], hashlib.sha256(b"abcd").hexdigest())
        for data, requests in [(stream(), [1]), (stream(painter="cpu"), [0]), (stream(b""), None)]:
            with self.assertRaises(ValueError):
                read_frames(data, requests)

    def test_history_and_work_are_independent(self):
        a, b, c = [read_frames(stream(data), [0]) for data in (b"abcd", b"abcd", b"abc0")]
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
        save(self.root / "plan.json", {"schema": 2, "walk": [0], "pair": "/pair", "project": "/input"})
        (self.root / "plan.sha256").write_text(sha(self.root / "plan.json"))

    def timing(self, raw):
        save(raw / "before.json", {})
        summaries = []
        for tag, _ in sequence(read_plan(self.root), "ABBA"):
            path = raw / (tag + ".json")
            save(path, receipt())
            save(path.with_suffix(".argv"), ["/usr/bin/time", "-l", f"/pair/{tag[1]}/nothing-player",
                                            "/input", *FLAGS, "--report", str(path)])
            for suffix in (".err", ".jsonl"):
                path.with_suffix(suffix).touch()
            summaries.append({"run": tag, **score(receipt())})
        return summaries

    def walk(self, raw):
        for tag, _ in sequence(read_plan(self.root), "walk"):
            report = read_frames(stream(), [0])
            save(raw / (tag + ".json"), report)
            (raw / (tag + ".err")).touch()
        return {}

    def test_swapped_orders_and_request_histories(self):
        for original, substitute, action in (("ABBA", "BAAB", self.timing),
                                             ("walk", "fresh", self.walk)):
            attempt(self.root, original, action)
            path = self.root / (original + "-001")
            swapped = self.root / (substitute + "-001")
            path.rename(swapped)
            with self.assertRaisesRegex(ValueError, "identity"):
                list(history(self.root, substitute))
            swapped.rename(path)
        self.assertIn("device_samples", status(self.root)["walk"]["walk-001"])

    def test_reject_wrong_inventory_and_order(self):
        with self.assertRaisesRegex(ValueError, "inventory"):
            attempt(self.root, "fresh", self.walk)
        def reversed_order(raw):
            return self.timing(raw)[::-1]
        with self.assertRaisesRegex(ValueError, "order"):
            attempt(self.root, "ABBA", reversed_order)

    def test_wrong_visit_order_and_attempt_are_rejected(self):
        def wrong_address(raw):
            self.walk(raw)
            path = raw / "1A-0.json"
            data = json.loads(path.read_text())
            data["rows"][0]["address"] = 1
            save(path, data)
            return {}
        with self.assertRaisesRegex(ValueError, "frame history"):
            attempt(self.root, "walk", wrong_address)
        (self.root / "walk-001").rename(self.root / "walk-002")
        with self.assertRaisesRegex(ValueError, "moved attempt"):
            list(history(self.root, "walk"))

    def test_cargo_selects_reported_executable(self):
        workspace = self.root.resolve()
        target = workspace / "target"
        stale = target / "release/nothing-player"
        stale.parent.mkdir(parents=True)
        stale.write_bytes(b"unused")
        for player in ("former-player", "nothing-player"):
            with self.subTest(player=player):
                messages = []
                for name, kind in ((player, "bin"), ("verify_frames", "example")):
                    path = target / "aarch64-apple-darwin/release" / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(b"current")
                    messages.append(json.dumps(dict(reason="compiler-artifact",
                        target=dict(name=name, kind=[kind]), executable=str(path),
                        manifest_path=str(workspace / "engine/Cargo.toml"))))
                selected = artifacts(messages, target, workspace, player)["nothing-player"]
                self.assertEqual(selected.name, player)
                self.assertEqual(selected.read_bytes(), b"current")
                for bad in (messages[1:], messages * 2):
                    with self.assertRaises(ValueError):
                        artifacts(bad, target, workspace, player)

    def test_player_target_comes_from_each_archived_manifest(self):
        workspaces(self.root)
        self.assertEqual(engine_names(self.root), {"former", "nothing"})
        workspace = workspace_in(self.root / "A")
        self.assertEqual(player_target(workspace), "former-player")
        self.assertIn(b"use former_engine as ", probe_entry(workspace))
        cargo = workspace / "engine/Cargo.toml"
        cargo.write_text(manifest("nothing") + '[lib]\nname = "explicit_crate"\n')
        self.assertIn(b"use explicit_crate as ", probe_entry(workspace))
        cargo.write_text(manifest("nothing").replace("nothing-player", "other-player"))
        with self.assertRaisesRegex(ValueError, "Native player target not found"):
            player_target(workspace)
        (workspace.parent / "extra/engine").mkdir(parents=True)
        (workspace.parent / "extra/engine/Cargo.toml").touch()
        with self.assertRaisesRegex(ValueError, "one native workspace"):
            workspace_in(workspace.parent)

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
        attempt(self.root, "ABBA", self.timing)
        results = [r for _, r in history(self.root, "ABBA")]
        self.assertEqual([r["state"] for r in results], ["incomplete", "incomplete", "complete"])
        self.assertEqual([r["run"] for r in results[2]["summary"]], ["1A", "2B", "3B", "4A"])
        with self.assertRaises(ValueError):
            attempt(self.root, "ABBA", interrupted)
        (self.root / "ABBA-001/raw/1A.json").write_text("changed")
        with self.assertRaises(ValueError):
            list(history(self.root, "ABBA"))

    def test_plan_changed(self):
        self.assertEqual(read_plan(self.root)["schema"], 2)
        save(self.root / "plan.json", {"schema": 1, "walk": [9]})
        with self.assertRaises(ValueError):
            read_plan(self.root)
