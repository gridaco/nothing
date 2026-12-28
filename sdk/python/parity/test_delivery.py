"""Check independent native reads and recipient-side asset validation."""

import os
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import nothing as n
from nothing.delivery import deliver, inspect
from nothing.timeline import Timeline
from nothing.typography import measure

CLI = os.getenv("NOTHING_BIN")


@unittest.skipUnless(CLI, "set NOTHING_BIN to preflight project deliveries")
class Delivery(unittest.TestCase):
    def setUp(self):
        self.cli = CLI
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.folder = self.root / "out"
        self.film = Timeline(64, 36, fps=24)
        self.card = n.Scene(64, 36, fps=24, background="#441144FF").freeze()

    def test_reopen_nested_crops_disabled_uses_and_standalone_excerpts(self):
        child = Timeline(64, 36, fps=24)
        child.place("card.nothing", start=2, duration=10, source_start=6)
        self.film.place("part", start=10, duration=6, source_start=4)
        self.film.place("card.nothing", track="V2", start=12, duration=2)
        self.film.track("V2", enabled=False)
        ending = self.film.excerpt(start=12, duration=4)
        files = self.film.files(drawings={"card.nothing": self.card, "cover.nothing": self.card},
                                timelines={"part": child, "closing": ending})
        license_file = self.root / "credit"
        license_file.write_bytes(b"illustration")
        received = deliver(self.folder, files, assets={"LICENSE": license_file},
                           also=("cover.nothing",), executable=self.cli)
        license_file.write_bytes(b"changed")
        moved = self.folder.rename(self.root / "other #2")
        received.verify(moved, executable=self.cli)
        self.assertEqual(len(received.entries), 4)
        self.assertEqual(len(received.sha256), 6)
        film = inspect(moved, executable=self.cli)
        self.assertEqual((film.duration, film.fps, film.missing_families), (16, 24, ()))
        self.assertEqual(film.definition_ids, {"part", "card.nothing"})
        self.assertEqual({p.relative_to(moved).as_posix() for p in film.inputs},
                         {"composition.timeline", "part/composition.timeline", "card.nothing"})
        shown, off = film.uses("card.nothing")
        self.assertEqual((shown.start, shown.end, shown.source_start), (10, 16, 8))
        self.assertEqual(shown.source_time(12).frame(fps=24), 10)
        self.assertFalse(off.enabled)
        with self.assertRaises(ValueError):
            shown.source_time(16)
        tail = inspect(moved / "closing", executable=self.cli)
        self.assertEqual(tail.definition_ids, {"../part", "../card.nothing"})
        self.assertEqual(tail.uses("../card.nothing")[0].source_time(0), shown.source_time(12))
        cover = inspect(moved / "cover.nothing", executable=self.cli)
        self.assertEqual(cover.definition_ids, {"cover.nothing"})
        self.assertEqual(cover.uses("cover.nothing"), cover.placements)
        self.assertEqual(cover.uses("scene"), ())
        (moved / "LICENSE").write_bytes(b"substitute")
        with self.assertRaisesRegex(ValueError, "changed: LICENSE"):
            received.verify(moved, executable=self.cli)

    def test_the_same_label_fits_only_one_of_two_project_editions(self):
        fonts = Path(__file__).resolve().parents[3] / "runtime/fixtures/fonts"
        entry = self.root / "title.nothing"
        entry.write_bytes(n.Scene(520, 120).freeze().ncf())
        face = self.root / "face"
        (self.root / "ncf-fonts.json").write_text(json.dumps([
            {"family": "Arial", "weight": 900, "path": face.name}
        ]))

        def label():
            return measure("Double Cherry", font="Arial", size=42, weight=900,
                           entry=entry, executable=self.cli)

        face.write_bytes((fonts / "Aileron-Black.otf").read_bytes())
        spot = label()
        face.unlink()
        with self.assertRaisesRegex(RuntimeError, "ncf-fonts.json"):
            label()
        face.write_bytes((fonts / "NothingGridSans.ttf").read_bytes())
        display = label()
        self.assertAlmostEqual(spot.advance, 301.938, places=3)
        self.assertAlmostEqual(display.advance, 291.270, places=3)
        self.assertLess(display.advance, 296)
        self.assertGreater(spot.advance, 296)

    def test_missing_family_appears_in_inspection_and_blocks_handoff(self):
        family = "Libnothing Missing Family Test 782"
        caption = n.Scene(64, 36, fps=24)
        caption.text("ABC", at=(4, 20), font=family, size=12, fill="white")
        drawing = caption.freeze()
        path = self.root / "caption.nothing"
        path.write_bytes(drawing.ncf())
        self.assertEqual(inspect(path, executable=self.cli).missing_families, (family,))
        self.film.place(path.name, start=0, duration=4)
        with self.assertRaisesRegex(ValueError, family):
            deliver(self.folder, self.film.files(drawings={path.name: drawing}), executable=self.cli)
        self.assertFalse(self.folder.exists())

    def test_repair_a_missing_nested_input_then_detect_a_broken_move(self):
        scene = n.Scene(64, 36, fps=24)
        scene.sequence("ink/card.nothing", start=0, duration=8)
        self.film.place("art/frame.nothing", start=0, duration=8)
        files = self.film.files(drawings={"art/frame.nothing": scene.freeze()})
        with self.assertRaisesRegex(RuntimeError, "card.nothing"):
            deliver(self.folder, files, executable=self.cli)
        self.assertFalse(self.folder.exists())
        nested = "art/ink/card.nothing"
        files[nested] = self.card.ncf()
        received = deliver(self.folder, files, executable=self.cli)
        self.assertIn(self.folder / nested, inspect(self.folder, executable=self.cli).inputs)
        (self.folder / nested).rename(self.root / "misplaced.nothing")
        with self.assertRaisesRegex(FileNotFoundError, "card.nothing"):
            received.verify(self.folder, executable=self.cli)
        (self.folder / nested).symlink_to(self.root / "misplaced.nothing")
        with self.assertRaisesRegex(ValueError, "regular delivered file"):
            received.verify(self.folder, executable=self.cli)

    def test_the_file_of_a_shader_is_an_input_like_any_other(self):
        scene = n.Scene(64, 36, fps=24)
        scene.camera("view").shader("looks/dusk.wgsl", amount=.5)
        self.film.place("art/frame.nothing", start=0, duration=8)
        files = self.film.files(drawings={"art/frame.nothing": scene.freeze()})
        with self.assertRaisesRegex(RuntimeError, "dusk.wgsl"):
            deliver(self.folder, files, executable=self.cli)
        self.assertFalse(self.folder.exists())
        look = "art/looks/dusk.wgsl"
        files[look] = b"fn effect(p: vec2f, color: vec4f, amount: f32) -> vec4f { return color * amount; }"
        received = deliver(self.folder, files, executable=self.cli)
        self.assertIn(self.folder / look, inspect(self.folder, executable=self.cli).inputs)
        (self.folder / look).write_bytes(files[look].replace(b"*", b"/"))
        with self.assertRaisesRegex(ValueError, "changed: " + look):
            received.verify(self.folder, executable=self.cli)

    def test_resolvable_but_undeclared_external_dependency_blocks_delivery(self):
        (self.root / "outside.nothing").write_bytes(self.card.ncf())
        self.film.place("../outside.nothing", start=0, duration=8)
        with self.assertRaisesRegex(ValueError, "outside the delivery: .*outside.nothing"):
            deliver(self.folder, self.film.files(), executable=self.cli)
        self.assertFalse(self.folder.exists())

    def test_references_cannot_depend_on_the_staging_folders_name(self):
        self.film.place("../project/card.nothing", start=0, duration=8)
        with self.assertRaisesRegex(RuntimeError, "card.nothing"):
            deliver(self.folder, self.film.files(drawings={"card.nothing": self.card}),
                    executable=self.cli)
        self.assertFalse(self.folder.exists())

    def test_a_broken_alternate_edit_or_cover_fails_the_whole_candidate(self):
        self.film.place("card.nothing", start=0, duration=8)
        bad = Timeline(64, 36, fps=24)
        bad.place("late.nothing", start=0, duration=10)
        files = self.film.files(drawings={"card.nothing": self.card}, timelines={"alt": bad})
        with self.assertRaisesRegex(RuntimeError, "late.nothing"):
            deliver(self.folder, files, executable=self.cli)
        files = self.film.files(drawings={"card.nothing": self.card})
        files["poster.nothing"] = b"<broken"
        with self.assertRaisesRegex(RuntimeError, "poster.nothing"):
            deliver(self.folder, files, also=("poster.nothing",), executable=self.cli)
        self.assertFalse(self.folder.exists())
