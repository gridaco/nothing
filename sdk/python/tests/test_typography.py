"""Place known measurements and test the CLI boundary without installed fonts."""

import json
import subprocess
from pathlib import Path
from unittest import TestCase
from unittest.mock import patch
from xml.etree import ElementTree as ET

import nothing as n
from nothing.typography import _Cluster, _Line, measure

from _batches import Replay


class PlacementTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(160, 90, fps=24)
        # Two identical words. The second contains the same indivisible accent
        # and ligature, but the two spaces before it still affect its position.
        self.line = _Line(40, (
            _Cluster(" ", 0, 2), _Cluster("fi", 2, 10), _Cluster("e\u0301", 12, 6),
            _Cluster("  ", 18, 4), _Cluster("fi", 22, 10),
            _Cluster("e\u0301", 32, 6), _Cluster(" ", 38, 2),
        ), "Example", 16, 700)

    def test_clusters_default_to_start_and_keep_their_measured_origins(self):
        parts = self.line.draw(self.scene.group(), at=Replay([10, 30]), fill="white")
        self.assertEqual([p.text for p in parts], ["fi", "e\u0301"] * 2)
        self.assertEqual([(p.x, p.y) for p in parts], [(17, 30), (25, 30), (37, 30), (45, 30)])
        parts[-1].group.y.linear([(0, 12), (8, parts[-1].y)], fill="freeze")
        root = ET.fromstring(self.scene.freeze().ncf())
        groups = root.findall("group/group")
        self.assertEqual(len(groups), 4)
        for g, p, origin in zip(groups, parts, [12, 22, 32, 42]):
            text = g.find("shape/text")
            self.assertEqual(text.text, p.text)
            self.assertEqual(text.get("text-anchor"), "start")
            self.assertEqual(float(g.get("translate-x")) + float(text.get("x")), origin)
            self.assertEqual(float(g.get("translate-y")) + float(text.get("y")), p.y)
            self.assertEqual(text.get("font-family"), "Example")
            self.assertEqual(text.get("font-size"), "16")
            self.assertEqual(text.get("font-weight"), "700")
        self.assertIsNone(groups[1].find("animate"))
        self.assertEqual(groups[-1].find("animate").get("attributeName"), "translate-y")

    def test_word_pivots_keep_internal_offsets_and_separate_repeated_occurrences(self):
        for anchor, centers in [("middle", [70, 90]), ("end", [50, 70])]:
            scene = n.Scene(160, 90, fps=24)
            parts = self.line.draw(scene, at=(80, 50), fill="red", anchor=anchor, by="word")
            self.assertEqual([p.text for p in parts], ["fie\u0301"] * 2)
            self.assertEqual([p.x for p in parts], centers)
            parts[1].group.rotation.linear([(0, 0), (12, 45)])
            groups = ET.fromstring(scene.freeze().ncf()).findall("group")
            self.assertEqual(len(groups), 2)
            for g in groups:
                nodes = g.findall("shape/text")
                self.assertEqual([t.text for t in nodes], ["fi", "e\u0301"])
                self.assertEqual([float(t.get("x")) for t in nodes], [-8, 2])
            self.assertIsNone(groups[0].find("animate"))
            self.assertEqual(groups[1].find("animate").get("attributeName"), "rotate")

    def test_follow_uses_the_whole_path_by_default_and_keeps_unwrapped_positions(self):
        route = self.scene.path("M 0,0 L 20,0 L 20,30 Z")
        parts = self.line.follow(route, fill="white")
        self.assertEqual([p.along for p in parts], [7/40, 15/40, 27/40, 35/40])
        words = self.line.follow(route, start=0.75, end=1.25, fill="red", by="word")
        self.assertEqual([p.along for p in words], [0.875, 1.125])
        words[1].group.along.linear([(0, words[1].along), (24, words[1].along + 1)])
        groups = ET.fromstring(self.scene.freeze().ncf()).findall("shape/group")
        self.assertEqual(len(groups), 6)
        self.assertTrue(all(g.get("orient") == "auto" for g in groups))
        self.assertEqual(groups[-1].get("along"), "1.125")
        self.assertEqual(groups[-1].find("animate").get("attributeName"), "along")
        self.assertEqual(groups[-1].find("animate")[-1].get("value"), "2.125")

    def test_draw_uses_the_content_of_an_inline_sequence(self):
        placement = self.scene.sequence(start=12, duration=24)
        self.line.draw(placement.content, at=(10, 30), fill="white", by="word")
        before = self.scene.freeze()
        self.assertEqual(len(ET.fromstring(before.ncf()).findall("sequence/group")), 2)
        with self.assertRaisesRegex(TypeError, r"\.content"):
            self.line.draw(placement, at=(10, 30), fill="white")
        self.assertEqual(self.scene.freeze(), before)

    def test_repeated_warp_refusals_preserve_the_draft_and_live_handles(self):
        parent = self.scene.warp(width=100, height=80, columns=1, rows=1).group()
        motion = parent.x.linear([(0, 0), (8, 12)])
        first = self.scene.freeze()
        saved = first.ncf()
        drafts = [saved]
        for _ in range(2):
            with self.assertRaisesRegex(ValueError, "warp"):
                self.line.draw(parent, at=(10, 30), fill="white", by="word")
            drafts.append(self.scene.freeze().ncf())
        self.assertEqual([draft.count(b"<group") for draft in drafts], [1, 1, 1])
        self.assertEqual(drafts, [saved] * 3)

        words = self.line.draw(self.scene, at=(10, 30), fill="white", by="word")
        self.assertEqual(len(words), 2)
        self.assertEqual(self.scene.freeze().ncf().count(b"<group"), 3)
        motion.set_key(frame=8, value=24)
        self.assertIn(b'frame="8" value="24"', self.scene.freeze().ncf())
        self.assertEqual(first.ncf(), saved)

    def test_follow_rejects_ineligible_hosts_without_insertion_and_accepts_a_circle(self):
        path = self.scene.path("M0 0h10 M20 0h10")
        region = self.scene.boolean("union")
        operand = region.circle(at=(10, 10), r=5)
        region.circle(at=(15, 10), r=5)
        circle = self.scene.circle(at=(80, 45), r=40)
        before = self.scene.freeze()
        with self.assertRaisesRegex(ValueError, "single contour"):
            self.line.follow(path, fill="white")
        with self.assertRaisesRegex(ValueError, "operand"):
            self.line.follow(operand, fill="white")
        with self.assertRaisesRegex(TypeError, "contour"):
            self.line.follow(self.scene, fill="white")
        self.assertEqual(self.scene.freeze(), before)
        words = self.line.follow(circle, start=0.75, end=1.25, fill="white", by="word")
        self.assertEqual([word.along for word in words], [0.875, 1.125])

    def test_bad_options_and_late_overflow_leave_existing_artwork_untouched(self):
        route = self.scene.polyline([(0, 0), (60, 0)])
        self.line.follow(route, start=0.1, end=0.6, fill="red")
        before = self.scene.freeze()
        for options in (
            {"anchor": "center"}, {"at": None}, {"at": (False, 0)},
            {"at": (0, float("nan"))}, {"fill": "blue"}, {"by": "letter"},
        ):
            with self.subTest(options=options), self.assertRaises((ValueError, TypeError)):
                self.line.draw(self.scene, **({"at": (0, 0), "fill": "red"} | options))
        for options in (
            {"start": -0.01}, {"end": 1.01}, {"start": 1}, {"end": False},
            {"start": 0.5, "end": 0.2}, {"fill": "#123"}, {"by": "line"},
        ):
            with self.subTest(options=options), self.assertRaises((ValueError, TypeError)):
                self.line.follow(route, **({"fill": "red"} | options))
        huge = _Line(2e38, (_Cluster("A", 0, 1e38), _Cluster("V", 1e38, 1e38)),
                     "Example", 1e38, 400)
        with self.assertRaisesRegex(ValueError, "single-precision"):
            huge.draw(self.scene, at=(2e38, 0), fill="white")
        self.assertEqual(self.scene.freeze(), before)


def reply(*pieces):
    clusters = []
    offset = x = 0
    for text, width in pieces:
        end = offset + len(text.encode())
        clusters.append({"start": offset, "end": end, "x": x, "advance": width})
        offset, x = end, x + width
    data = json.dumps({"advance": x, "clusters": clusters}).encode()
    return subprocess.CompletedProcess([], 0, stdout=data, stderr=b"")


class MeasureTests(TestCase):
    def test_one_query_preserves_exact_utf8_and_both_placements_reuse_it(self):
        response = reply((" ", 2), ("e\u0301", 8), (" ", 2), ("fi", 6), (" ", 2))
        cli = Path("/custom path/n4")
        scene = n.Scene(160, 90)
        with patch("subprocess.run", return_value=response) as run:
            line = measure(" e\u0301 fi ", font="Test Face", size=12.5, executable=cli)
            parts = line.draw(scene, at=(0, 0), fill="red")
            arc = scene.path("M 5,10 Q 20,0 30,10")
            line.follow(arc, fill="white")
            scene.freeze()
        run.assert_called_once_with(
            [cli, "measure-text", "--font-family", "Test Face",
             "--font-size", "12.5", "--font-weight", "400"],
            input=" e\u0301 fi ".encode(), capture_output=True, check=False,
        )
        self.assertEqual(line.advance, 20)
        self.assertEqual([(p.text, p.x) for p in parts], [("e\u0301", 6), ("fi", 15)])

    def test_entry_selects_the_font_environment_once_and_a_refusal_never_retries_installed(self):
        entry = Path("other cut/composition.timeline")
        error = subprocess.CompletedProcess([], 1, b"", b"ncf-fonts.json: read font local/face.ttf")
        with patch("subprocess.run", side_effect=[reply(("X", 12)), error]) as run:
            line = measure("X", font="Title", size=20, entry=entry)
            with self.assertRaisesRegex(RuntimeError, "local/face.ttf"):
                measure("X", font="Title", size=20, entry=str(entry))
            part, = line.draw(n.Scene(40, 40), at=(0, 20), fill="white")
        self.assertEqual(part.x, 6)
        self.assertEqual(run.call_count, 2)
        for call in run.call_args_list:
            self.assertEqual(call.args[0][-2:], ["--entry", entry.absolute()])
            self.assertEqual(call.kwargs["input"], b"X")

    def test_remeasuring_new_copy_repositions_the_title_without_changing_the_first_revision(self):
        def draw(copy):
            scene = n.Scene(160, 90)
            line = measure(copy, font="Example", size=20, weight=700)
            parts = line.draw(scene, at=(80, 40), anchor="middle", fill="white")
            return scene, parts

        responses = [reply(*zip("SPIN", [8, 7, 4, 9])), reply(*zip("SWIRL", [8, 13, 4, 8, 7]))]
        with (
            patch.dict("os.environ", {"NOTHING_BIN": "", "N4_BIN": ""}),
            patch("shutil.which", return_value=None),
            patch("subprocess.run", side_effect=responses) as run,
        ):
            first, old = draw("SPIN")
            before = first.freeze()
            _, new = draw("SWIRL")
        self.assertEqual(run.call_args.args[0][0], "nothing")
        self.assertEqual(run.call_args.args[0][-1], "700")
        self.assertEqual(first.freeze(), before)
        self.assertEqual([p.x for p in old], [70, 77.5, 83, 89.5])
        self.assertEqual([p.x for p in new], [64, 74.5, 83, 89, 96.5])

    def test_only_spaces_advance_without_adding_any_groups(self):
        scene = n.Scene(80, 50)
        route = scene.polyline([(0, 0), (50, 20)])
        parent = scene.warp(width=40, height=20, columns=1, rows=1).group()
        compound = scene.path("M0 0h10 M20 0h10")
        before = scene.freeze()
        with patch("subprocess.run", return_value=reply((" ", 4), (" ", 4))):
            line = measure("  ", font="Example", size=10)
        self.assertEqual(line.advance, 8)
        self.assertEqual(line.draw(scene, at=(0, 0), fill="white"), ())
        self.assertEqual(line.follow(route, by="word", fill="white"), ())
        self.assertEqual(line.draw(parent, at=(0, 0), by="word", fill="white"), ())
        self.assertEqual(line.follow(compound, fill="white"), ())
        self.assertEqual(scene.freeze(), before)

    def test_bad_copy_or_style_never_launches(self):
        with patch("subprocess.run") as run:
            for change in (
                {"copy": ""}, {"copy": "two\nlines"}, {"copy": "a\tb"},
                {"copy": b"X"}, {"font": " "}, {"size": True}, {"size": 0},
                {"entry": ""}, {"entry": False},
                {"size": float("inf")}, {"weight": False}, {"weight": 1001},
            ):
                with self.subTest(change=change), self.assertRaises((TypeError, ValueError)):
                    measure(**({"copy": "X", "font": "Example", "size": 10} | change))
        run.assert_not_called()

    def test_native_refusal_and_diagnostics_reach_the_caller(self):
        outcome = reply(("X", 8))
        outcome.stderr = b"family unavailable"
        outcome.returncode = 1
        with patch("subprocess.run", return_value=outcome):
            with self.assertRaisesRegex(RuntimeError, "family unavailable"):
                measure("X", font="Example", size=10)
            outcome.returncode = 0
            with self.assertWarnsRegex(RuntimeWarning, "family unavailable"):
                measure("X", font="Example", size=10)

    def test_malformed_partitions_never_reach_placement(self):
        for bad in (
            b"bad json", b"{}", b"[]",
            reply(("é", 4)).stdout,
            reply(("é", 4), ("W", 0)).stdout,
            reply(("é", 4), ("W", float("nan"))).stdout,
        ):
            with self.subTest(bad=bad), patch("subprocess.run") as run:
                run.return_value = subprocess.CompletedProcess([], 0, stdout=bad, stderr=b"")
                with self.assertRaises(RuntimeError):
                    measure("éW", font="Example", size=10)
        for change in (
            {"start": True}, {"end": 1}, {"end": 5}, {"advance": -2},
            {"x": False}, {"x": 2}, {"advance": 8},
        ):
            with self.subTest(change=change), patch("subprocess.run") as run:
                result = reply(("é", 4), ("W", 6))
                payload = json.loads(result.stdout)
                payload["clusters"][0].update(change)
                result.stdout = json.dumps(payload).encode()
                run.return_value = result
                with self.assertRaises(RuntimeError):
                    measure("éW", font="Example", size=10)
