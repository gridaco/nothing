"""Check a moved delivery, a clipped definition and coverage through two cuts."""

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from nothing import Scene
from nothing.delivery import deliver, inspect, verify
from nothing.timeline import Timeline

from playback import native_cli, sample

CLI = native_cli()
FONTS = Path(__file__).resolve().parents[3] / "runtime/fixtures" / "fonts"


class Handoff(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()

    def test_wrapped_edits_match_pictures_but_only_the_attached_cue_follows_a_slip(self):
        def motion(y, end, color):
            scene = Scene(64, 32, fps=24)
            light = scene.circle(at=(8, y), r=4, fill=color)
            light.x.linear([(0, 8), (end, 56)], fill="freeze")
            return scene.freeze()

        drawings = {
            "base.nothing": motion(22, 11, "red"),
            "cue.nothing": motion(8, 6, "white"),
        }
        program = Timeline(64, 32, fps=24)
        program.place("base.nothing", start=0, duration=12)
        overlay = program.place("cue.nothing", track="V2", start=5, duration=6)
        overlay.marker("middle", at=3)
        program.marker("opening", at=0)
        program.marker("enter", at=5)

        lobby = Timeline(64, 32, fps=24)
        tail = lobby.place("program", start=0, duration=4, source_start=8)
        lobby.place("program", start=4, duration=8)

        # The production kept the rows directly editable. Copy both in-points
        # and reissue the known cues on the new ruler.
        flat = Timeline(64, 32, fps=24)
        for offset, start, length in [(0, 8, 4), (4, 0, 8)]:
            strip = program.excerpt(start=start, duration=length)
            for row in strip.placements:
                flat.place(
                    row.source,
                    track=row.track,
                    start=offset + row.start,
                    duration=row.duration,
                    source_start=row.source_start,
                )
        for name, at in [("opening", 0), ("enter", 5), ("middle", 8)]:
            flat.marker(name, at=(at - 8) % 12)

        def reopen(name):
            files = lobby.files(drawings=drawings, timelines={"program": program, "flat": flat})
            folder = self.root / name
            receipt = deliver(folder, files, executable=CLI)
            receipt.verify(folder, executable=CLI)
            return folder

        def cues(entry):
            raw = subprocess.check_output([CLI, "inspect", "--check-inputs", entry])
            markers = json.loads(raw)["markerOccurrences"]
            return [(m["id"], m["exactStart"]) for m in markers if m["visible"]]

        root = reopen("shifted")
        source = sample(root / "program", list(range(12)))
        self.assertEqual(len(set(source)), 12)
        frames = [*range(12), 0, 11, 0, 4, 3]
        expected = tuple(source[(frame + 8) % 12] for frame in frames)
        for entry in (root, root / "flat"):
            with self.subTest(entry=entry.name):
                self.assertTrue(sample(entry, frames) == expected)
                uses = inspect(entry, executable=CLI).placements
                windows = [(u.start, u.end, u.source_start) for u in uses if u.track == "V2"]
                self.assertEqual(windows, [(0, 3, 3), (9, 12, 0)])
                self.assertCountEqual(cues(entry), [("middle", "0"), ("opening", "4"), ("enter", "9")])

        # A valid in-point can omit the last frame and repeat the one before restart.
        tail.slip(source_start=7)
        wrong = sample(reopen("early"), list(range(12)))
        self.assertTrue(wrong[0] == wrong[-1])
        self.assertEqual([i for i in range(12) if wrong[i] != expected[i]], [0, 1, 2, 3])

        # Restore the wrap. Slip the artwork by one source frame in each edit.
        # Source frame 3 now falls in the other half of the split overlay.
        tail.slip(source_start=8)
        overlay.slip(source_start=1)
        for row in flat.placements:
            if row.track == "V2":
                row.slip(source_start=row.source_start + 1)
        revised = reopen("slipped")
        pictures = sample(revised, frames)
        self.assertTrue(pictures == sample(revised / "flat", frames))
        self.assertEqual([i for i in range(12) if pictures[i] != expected[i]], [0, 1, 2, 9, 10, 11])
        fixed = [("opening", "4"), ("enter", "9")]
        self.assertCountEqual(cues(revised), [*fixed, ("middle", "11")])
        self.assertCountEqual(cues(revised / "flat"), [*fixed, ("middle", "0")])

    def test_refresh_the_preview_but_preserve_the_booked_cut(self):
        def take(color):
            scene = Scene(64, 32, fps=24)
            badge = scene.circle(at=(8, 16), r=5, fill=color)
            badge.x.linear([(0, 8), (8, 56)], fill="freeze")
            return scene.freeze()

        master = Timeline(64, 32, fps=24)
        master.place("badge.nothing", start=0, duration=8, source_start=1)
        booked = master.excerpt(start=2, duration=4)
        revision = master.replace_source("badge.nothing", "new.nothing")
        preview = revision.excerpt(start=2, duration=4)
        original, new = take("#FF435AFF"), take("#176BFFFF")

        def reopen(name, edit, drawings, trailer):
            files = edit.files(drawings=drawings, timelines={"booked": booked, "preview": trailer})
            folder = self.root / name
            receipt = deliver(folder, files, executable=CLI)
            receipt.verify(folder, executable=CLI)
            main = sample(folder, [2, 3, 4, 5, 2])
            cuts = {}
            for entry in ("booked", "preview"):
                use, = inspect(folder / entry, executable=CLI).placements
                self.assertEqual((use.start, use.end, use.source_start), (0, 4, 3))
                cuts[entry] = sample(folder / entry, [0, 1, 2, 3, 0])
            self.assertTrue(main == cuts["preview"], name)
            self.assertTrue(main[0] == main[-1], name)
            self.assertEqual(len(set(main[:4])), 4)
            return main, cuts["booked"]

        first, locked = reopen("first", master, {"badge.nothing": original}, booked)
        self.assertTrue(first == locked)
        # A freshly verified delivery can still change a protected cut.
        wrong, leaked = reopen("overwritten", master, {"badge.nothing": new}, booked)
        self.assertTrue(leaked == wrong)
        self.assertTrue(all(a != b for a, b in zip(locked, leaked, strict=True)))
        revised, kept = reopen(
            "revised", revision, {"badge.nothing": original, "new.nothing": new}, preview
        )
        self.assertTrue(revised == wrong)
        self.assertTrue(kept == locked)

    def test_retry_keeps_the_cover_then_only_the_display_changes(self):
        card = Scene(192, 48, fps=24)
        card.text("PIP!", at=(8, 36), font="Pip Sans", size=36, weight=900, fill="white")
        shot = card.freeze()
        main = Timeline(192, 48, fps=24)
        main.place("card.nothing", start=0, duration=12)
        display = main.excerpt(start=2, duration=6)
        files = main.files(
            drawings={"card.nothing": shot, "cover.nothing": shot},
            timelines={"display": display},
        )
        binding = json.dumps([dict(family="Pip Sans", weight=900, path="type/face")]).encode()
        files["ncf-fonts.json"] = files["display/ncf-fonts.json"] = binding
        face = FONTS / "Aileron-Black.otf"
        assets = {"type/face": face, "display/type/face": face}
        # Keep the same entry list through both failures. A retry must check the cover too.
        incoming = iter(("cover.nothing",))
        staged = self.root / "staged"
        broken = files | {"cover.nothing": b"<broken"}
        with self.assertRaisesRegex(TypeError, "also"):
            deliver(staged, broken, assets=assets, also=incoming, executable=CLI)
        self.assertFalse(staged.exists())
        covers = tuple(incoming)
        self.assertEqual(covers, ("cover.nothing",))
        with self.assertRaisesRegex(RuntimeError, "ncf-fonts.json"):
            deliver(staged, broken, assets={"type/face": face}, also=covers, executable=CLI)
        self.assertFalse(staged.exists())
        with self.assertRaisesRegex(RuntimeError, "cover.nothing"):
            deliver(staged, broken, assets=assets, also=covers, executable=CLI)
        self.assertFalse(staged.exists())
        old = deliver(staged, files, assets=assets, also=covers, executable=CLI)
        accepted = staged.rename(self.root / "accepted #1")
        self.assertCountEqual(
            old.entries, ["composition.timeline", "display/composition.timeline", "cover.nothing"]
        )
        old.verify(accepted, executable=CLI)

        assets["display/type/face"] = FONTS / "NothingGridSans.ttf"
        new = deliver(staged, files, assets=assets, also=covers, executable=CLI)
        new.verify(staged, executable=CLI)
        with self.assertRaisesRegex(ValueError, "display/type/face"):
            old.verify(staged, executable=CLI)
        for entry in old.entries:
            before, after = accepted / entry, staged / entry
            self.assertEqual(
                inspect(before, executable=CLI).placements,
                inspect(after, executable=CLI).placements,
            )
            self.assertEqual(
                sample(before, [0]) != sample(after, [0]), entry.startswith("display/")
            )
        # A leaf-only check misses a link in its parent. Restore the actual
        # directory and verify the same candidate again without restaging.
        folder = staged / "display/type"
        moved = folder.rename(self.root / "held")
        folder.symlink_to(moved, target_is_directory=True)
        self.assertEqual((folder / "face").read_bytes(), assets["display/type/face"].read_bytes())
        with self.assertRaisesRegex(ValueError, "display/type/face"):
            new.verify(staged, executable=CLI)
        folder.unlink()
        moved.rename(folder)
        new.verify(staged, executable=CLI)
        old.verify(accepted, executable=CLI)

    def test_recipient_reopens_after_sender_exits_and_detects_a_new_input(self):
        staged = self.root / "outgoing"
        sender = """
import json, sys
from nothing import Scene
from nothing.delivery import deliver
from nothing.timeline import Timeline
shot = Scene(96, 54, fps=24).freeze()
film = Timeline(96, 54, fps=24)
film.place("shot.nothing", start=0, duration=6)
files = film.files(drawings={"shot.nothing": shot, "cover.nothing": shot})
receipt = deliver(sys.argv[1], files, also=["cover.nothing"], executable=sys.argv[2])
print(json.dumps({"entries": receipt.entries, "sha256": dict(receipt.sha256)}))
"""
        record = json.loads(subprocess.check_output([sys.executable, "-IBc", sender, staged, CLI]))
        self.assertEqual(record["entries"], ["composition.timeline", "cover.nothing"])
        moved = staged.rename(self.root / "incoming")
        self.assertIsNone(verify(moved, **record, executable=CLI))
        # All the recorded hashes still match. Nothing starts reading an extra file.
        manifest = moved / "ncf-fonts.json"
        manifest.write_bytes(b"[]")
        with self.assertRaisesRegex(ValueError, "ncf-fonts.json"):
            verify(moved, **record, executable=CLI)
        manifest.unlink()
        verify(moved, **record, executable=CLI)

    def test_a_dependency_can_stop_being_a_definition_without_a_visible_row_changing(self):
        main = Timeline(96, 54, fps=24)
        main.place("sub", start=6, duration=10, source_start=2)
        card = Scene(96, 54, fps=24)
        card.sequence("second.nothing", start=0, duration=12)
        second = Scene(96, 54, fps=24, background="white").freeze()
        art = {"first.nothing": card.freeze(), "second.nothing": second}
        reports = []
        for tail in ("second.nothing", "first.nothing"):
            sub = Timeline(96, 54, fps=24)
            sub.place("first.nothing", start=0, duration=12)
            sub.place(tail, start=12, duration=12)
            folder = self.root / "cut"
            deliver(folder, main.files(drawings=art, timelines={"sub": sub}), executable=CLI)
            report = inspect(folder, executable=CLI)
            self.assertEqual(report.uses("second.nothing"), ())
            self.assertIn(folder / "second.nothing", report.inputs)
            # Independent control on immutable deliveries. Only the first child
            # has a clipped-out row naming the nested dependency.
            raw = subprocess.check_output([CLI, "inspect", "--check-inputs", folder])
            ids = set(json.loads(raw)["definitions"])
            self.assertEqual(report.definition_ids, ids)
            self.assertEqual("second.nothing" in ids, tail == "second.nothing")
            reports.append(report)
            folder.rename(self.root / tail.removesuffix(".nothing"))
        self.assertEqual(reports[0].inputs, reports[1].inputs)
        self.assertEqual(reports[0].placements, reports[1].placements)
        self.assertNotEqual(reports[0].definition_ids, reports[1].definition_ids)

    def test_a_gap_is_visible_twice_but_losing_the_last_cell_is_invisible(self):
        film = Timeline(96, 54, fps=24)
        film.place("shot.nothing", start=0, duration=6)
        film.place("shot.nothing", start=6, duration=6, source_start=2)
        frames = [*range(12), 8, 4, 11]

        def take(name, ticks):
            shot = Scene(96, 54, fps=30)
            for tick in ticks:
                cell = shot.sequence(start=tick, duration=1)
                cell.content.rect(at=(48, 27), width=96, height=54, fill="white")
            folder = self.root / name
            files = film.files(drawings={"shot.nothing": shot.freeze()})
            receipt = deliver(folder, files, executable=CLI)
            receipt.verify(folder, executable=CLI)
            return sample(folder, frames), receipt

        complete, approved = take("full", range(10))
        gap, _ = take("gap", [i for i in range(10) if i != 5])
        blank, _ = take("blank", ())
        shorter, _ = take("shorter", range(9))
        self.assertEqual(len(set(complete)), 1)
        self.assertEqual(
            [f for f, a, b in zip(frames, complete, gap, strict=True) if a != b], [4, 8, 8, 4]
        )
        self.assertTrue(gap[4] == gap[8] == blank[0])
        self.assertTrue(shorter == complete)
        for name in ("gap", "shorter"):
            with self.assertRaisesRegex(ValueError, "shot.nothing"):
                approved.verify(self.root / name, executable=CLI)
        repaired, _ = take("retry", range(10))
        approved.verify(self.root / "retry", executable=CLI)
        self.assertTrue(repaired == complete)
