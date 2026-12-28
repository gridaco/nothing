"""Author-side edit isolation and delivery failure boundaries, without a native binary."""

from collections import UserDict, UserList
from hashlib import sha256
import json
from pathlib import Path
from subprocess import CompletedProcess
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import call, patch

from _batches import Cursor, Replay, Short
from nothing.delivery import deliver, inspect, verify
from nothing.timeline import Timeline


class Replacement(unittest.TestCase):
    def test_replacing_a_pair_keeps_all_cues_and_the_previous_edit(self):
        cut = Timeline(32, 18, fps=24, name="Night train")
        cut.place("a/window.nothing", start=0, duration=240)
        cut.place("b/window.nothing", start=240, duration=168)
        second = cut.place("a/window.nothing", start=408, duration=72, source_start=408)
        second.marker("home", at=421)
        cut.marker("thumb", at=299)
        cut.track("A2", enabled=False)
        cut.place("train.wav", track="A2", start=0, duration=480)
        before = cut.index()
        revised = cut.replace_source("a/window.nothing", "takes/sky #2.mp4")
        self.assertEqual(revised.index(), before.replace(b"a/window.nothing", b'"takes/sky #2.mp4"'))
        revised.placements[-1].slip(source_start=25)
        self.assertEqual(cut.index(), before)
        self.assertEqual(second.source_start, 408)
        with self.assertRaisesRegex(ValueError, "already belongs"):
            revised.marker("home", at=0)

    def test_no_match_and_illegal_overlay_leave_the_original_intact(self):
        film = Timeline(32, 18, fps=24)
        film.place("a.nothing", start=0, duration=5)
        film.place("a.nothing", track="V2", start=0, duration=5)
        before = film.index()
        with self.assertRaisesRegex(ValueError, "no direct placement"):
            film.replace_source("missing.nothing", "b.mp4")
        with self.assertRaisesRegex(ValueError, "V2 needs"):
            film.replace_source("a.nothing", "b.mp4")
        self.assertEqual(film.index(), before)


class Delivery(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.target = self.root / "film"
        self.files = {"composition.timeline": b"index"}

    def test_bad_tables_identify_the_argument_and_never_stage(self):
        class CursorTable(UserDict):
            def __iter__(self):
                return self

            def __next__(self):
                raise AssertionError("read a one-shot table")

        for bad in (False, [], list(self.files.items()), {1: b"bad"}, CursorTable(self.files)):
            with self.subTest(table=type(bad)), self.assertRaisesRegex(TypeError, "files"):
                deliver(self.target, bad)
            with self.assertRaisesRegex(TypeError, "assets"):
                deliver(self.target, self.files, assets=bad)
            with self.assertRaisesRegex(TypeError, "sha256"):
                verify(self.target, entries=list(self.files), sha256=bad)
        with self.assertRaisesRegex(TypeError, "files"):
            deliver(self.target, None)
        with self.assertRaisesRegex(TypeError, "sha256"):
            verify(self.target, entries=list(self.files), sha256=None)
        with self.assertRaisesRegex(TypeError, "files.*card"):
            deliver(self.target, self.files | {"card": None})
        with self.assertRaisesRegex(TypeError, "assets.*card"):
            deliver(self.target, self.files, assets={"card": False})
        self.assertEqual(list(self.root.iterdir()), [])

    def test_entries_and_also_refuse_partial_batches_and_leave_iterators_unread(self):
        pending = iter(["cover.nothing"])
        cursor = Cursor(["first.nothing", "cover.nothing"])
        next(cursor)
        for bad in (None, "", b"", bytearray(), memoryview(b""), {}, set(), pending, cursor, [1],
                    Short(["cover.nothing"])):
            error = ValueError if isinstance(bad, Short) else TypeError
            with self.subTest(batch=type(bad)), self.assertRaisesRegex(error, "also"):
                deliver(self.target, self.files, also=bad)
            with self.assertRaisesRegex(error, "entries"):
                verify(self.target, entries=bad, sha256={})
        self.assertEqual(next(pending), "cover.nothing")
        self.assertEqual(cursor.position, 1)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_false_mapping_wrappers_are_read_once_and_cover_order_survives_a_move(self):
        class Table(UserDict):
            def __bool__(self):
                return False

            def __getitem__(self, key):
                if key in self.read:
                    raise AssertionError(f"read {key} twice")
                self.read.add(key)
                return super().__getitem__(key)

            def __init__(self, data):
                super().__init__(data)
                self.read = set()

        alternate = self.root / "edit"
        alternate.write_bytes(b"alt index")
        files = Table(self.files | {"a.nothing": b"A", "b.nothing": b"B"})
        assets = Table({"alt/composition.timeline": alternate})
        covers = Replay(["b.nothing", "a.nothing", "b.nothing"])
        expected = ("alt/composition.timeline", "composition.timeline", "b.nothing", "a.nothing", "b.nothing")
        with patch("nothing.delivery.inspect", side_effect=read_entry) as opened:
            receipt = deliver(self.target, files, assets=assets, also=covers)
            self.assertEqual(receipt.entries, expected)
            self.assertEqual([c.args[0].name for c in opened.call_args_list], [Path(n).name for n in expected])
            self.assertEqual((self.target / expected[0]).read_bytes(), b"alt index")
            with self.assertRaises(TypeError):
                receipt.sha256["a.nothing"] = "changed"
            moved = self.target.rename(self.root / "received").resolve()
            opened.reset_mock()
            self.assertIsNone(verify(moved, entries=Replay(expected), sha256=Table(receipt.sha256),
                                     executable="reader"))
            self.assertEqual(opened.call_args_list, [call(moved / n, executable="reader") for n in expected])
            self.assertIsNone(receipt.verify(moved))

    def test_one_cover_list_survives_missing_asset_then_bad_cover_then_repair(self):
        covers = UserList(["cover.nothing"])
        files = self.files | {"cover.nothing": b"bad"}
        source = self.root / "notice"
        assets = {"NOTICE": source}
        with patch("nothing.delivery.inspect", side_effect=read_entry):
            with self.assertRaisesRegex(ValueError, "NOTICE"):
                deliver(self.target, files, assets=assets, also=covers)
            source.write_bytes(b"credit")
            with self.assertRaisesRegex(RuntimeError, "cover.nothing"):
                deliver(self.target, files, assets=assets, also=covers)
            self.assertFalse(self.target.exists())
            files["cover.nothing"] = b"good"
            receipt = deliver(self.target, files, assets=assets, also=covers)
            self.assertEqual(receipt.entries, ("composition.timeline", "cover.nothing"))

    def test_invalid_record_is_rejected_before_opening_any_path(self):
        root, alt = "composition.timeline", "sub/composition.timeline"
        digest = "a" * 64
        valid = {root: digest}
        for entries, hashes, error, field in (
            ([alt], {alt: digest}, ValueError, root),
            ([], valid, ValueError, root),
            ([root], valid | {alt: digest}, ValueError, alt),
            ([root, root], valid, ValueError, "duplicate"),
            ([root, alt, alt], valid | {alt: digest}, ValueError, "duplicate"),
            ([root, "missing.nothing"], valid, ValueError, "missing.nothing"),
            ([root, "face"], valid | {"face": digest}, ValueError, "face"),
            ([root, "../cover.nothing"], valid, ValueError, "entries"),
            ([root], valid | {"sub/../face": digest}, ValueError, "project-relative"),
            ([root], {root: 1}, TypeError, "sha256"),
            ([root], {root: digest[:-1]}, ValueError, "sha256"),
            ([root], {root: digest.upper()}, ValueError, "sha256"),
            ([root], {root: "x" * 64}, ValueError, "sha256"),
        ):
            with self.subTest(entries=entries, hashes=hashes), self.assertRaisesRegex(error, field):
                verify(self.target, entries=entries, sha256=hashes)

    def test_recipient_checks_every_member_then_reopens_and_can_retry_with_the_same_fields(self):
        self.target.mkdir()
        folder = self.target / "alt" / "type"
        folder.mkdir(parents=True)
        notice = folder / "NOTICE"
        files = self.files | {"alt/type/NOTICE": b"credit"}
        for name, data in files.items():
            (self.target / name).write_bytes(data)
        record = dict(entries=["composition.timeline"], sha256={k: sha256(v).hexdigest() for k, v in files.items()})
        with patch("nothing.delivery.inspect", side_effect=read_entry) as opened:
            held = notice.rename(self.root / "held")
            with self.assertRaises(FileNotFoundError):
                verify(self.target, **record)
            notice.symlink_to(held)
            with self.assertRaisesRegex(ValueError, "regular delivered file"):
                verify(self.target, **record)
            notice.unlink()
            notice.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "changed: alt/type/NOTICE"):
                verify(self.target, **record)
            held.replace(notice)
            linked = folder.rename(self.root / "fonts")
            folder.symlink_to(linked, target_is_directory=True)
            with self.assertRaisesRegex(ValueError, "regular delivered file"):
                verify(self.target, **record)
            folder.unlink()
            linked.rename(folder)
            opened.assert_not_called()
            extra = self.target / "ncf-fonts.json"
            extra.write_bytes(b"[]")
            opened.side_effect = None
            opened.return_value = SimpleNamespace(inputs=(extra.resolve(),), missing_families=())
            with self.assertRaisesRegex(ValueError, "outside the delivery"):
                verify(self.target, **record)
            opened.side_effect = read_entry
            self.assertIsNone(verify(self.target, **record))

    def test_file_table_never_escapes_or_overwrites(self):
        for name in ("../escape", "/etc/example", ".", "C:/scene", "a\\b", "a//b", "a/./b", "x\0"):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "project-relative"):
                deliver(self.target, {**self.files, name: b"data"})
        with self.assertRaisesRegex(ValueError, "duplicate"):
            deliver(self.target, self.files, assets={"composition.timeline": "other"})
        with self.assertRaises(OSError):
            deliver(self.target, {**self.files, "a": b"a", "a/b": b"b"})
        self.assertEqual(list(self.root.iterdir()), [])

    def test_missing_supplies_and_bad_entry_names(self):
        with self.assertRaisesRegex(ValueError, "composition.timeline"):
            deliver(self.target, {})
        with self.assertRaisesRegex(ValueError, "poster.nothing"):
            deliver(self.target, self.files, also=("poster.nothing",))
        for path in [self.root, self.root / "missing"]:
            with self.assertRaisesRegex(ValueError, "sound.wav"):
                deliver(self.target, self.files, assets={"sound.wav": path})
        self.assertEqual(list(self.root.iterdir()), [])

    def test_existing_folder_even_if_empty_and_dangling_link_are_preserved(self):
        self.target.mkdir()
        link = self.root / "link"
        link.symlink_to(self.root / "missing")
        for dst in (self.target, link):
            with self.assertRaises(FileExistsError):
                deliver(dst, self.files)
        self.assertEqual(list(self.target.iterdir()), [])
        self.assertTrue(link.is_symlink())

    def test_native_failures_are_actionable_and_never_publish(self):
        with self.assertRaises(FileNotFoundError):
            deliver(self.target, self.files, executable=self.root / "no-other-cli")
        with patch("nothing.delivery.subprocess.run") as run:
            run.return_value = CompletedProcess([], 1, b"", b"missing wash.png")
            with self.assertRaisesRegex(RuntimeError, "wash.png"):
                deliver(self.target, self.files)
            run.return_value = CompletedProcess([], 0, b"{}", b"")
            with self.assertRaisesRegex(RuntimeError, "inspect --check-inputs"):
                deliver(self.target, self.files)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_missing_fonts_are_visible_but_block_handoff(self):
        payload = dict(fps=[24, 1], duration=1, placements=[], definitions={},
                       inputs=[str(self.target)],
                       fontReport={"missingFamilies": [{"family": "Missing Sans", "uses": []}]})
        with patch("nothing.delivery.subprocess.run") as run:
            run.return_value = CompletedProcess([], 0, json.dumps(payload).encode(), b"")
            self.assertEqual(inspect(self.root).missing_families, ("Missing Sans",))
            with self.assertRaisesRegex(ValueError, "Missing Sans"):
                deliver(self.target, self.files)
        self.assertFalse(self.target.exists())


def read_entry(path, *, executable):
    if path.read_bytes() == b"bad":
        raise RuntimeError(f"{executable} failed for {path}")
    return SimpleNamespace(inputs=(path,), missing_families=())
