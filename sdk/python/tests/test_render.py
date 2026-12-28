"""Exercise the CLI handoff without requiring an installed renderer or Metal."""

import json
import struct
import subprocess
import unittest
import zlib
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import nothing as n
from _batches import Cursor, Replay, Short


def swatch(red: int) -> bytes:
    """Encode a single opaque pixel for checking frame identity."""

    def chunk(kind, data):
        return (
            struct.pack(">I", len(data))
            + kind
            + data
            + struct.pack(">I", zlib.crc32(kind + data))
        )

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">II5B", 1, 1, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes([0, red, 0, 0, 255])))
        + chunk(b"IEND", b"")
    )


class RenderTests(unittest.TestCase):
    def setUp(self):
        scene = n.Scene(1, 1, fps=24)
        box = scene.rect(at=(0, 0), anchor=(0, 0), width=1, height=1, fill="white")
        box.width.linear([(0, 1), (2, 2)], fill="freeze")
        self.drawing = scene.freeze()
        self.consent = []

    def deliver(self, args, **kwargs):
        _, command, strict, *consent, source, flag, numbers, out, output = args
        self.assertEqual(consent, self.consent)
        self.assertEqual(
            (command, strict, flag, out), ("render", "--strict", "--frames", "--out")
        )
        self.assertEqual(source.suffix, ".nothing")
        self.assertEqual(source.read_bytes(), self.drawing.ncf())
        self.assertEqual(source.parent, output.parent)
        self.addCleanup(lambda: self.assertFalse(output.parent.exists()))
        output.mkdir()
        entries = []
        for index, frame in enumerate(map(int, numbers.split(","))):
            name = f"{index:03}-f{frame:04}.png"
            (output / name).write_bytes(swatch(frame))
            entries.append(
                {
                    "file": name,
                    "trace": {"request": {"timeline_frame": frame}},
                    "render": {"painter": "gpu", "fidelity": "raster"},
                }
            )
        receipt = {"painter": "gpu", "frames": entries}
        (output / "receipt.json").write_text(json.dumps(receipt), encoding="utf-8")
        return subprocess.CompletedProcess(args, 0, stderr=b"")

    def test_one_strict_batch_retains_order_repeats_and_owned_bytes(self):
        executable = Path("/path with spaces/other-cli")
        with patch("subprocess.run", side_effect=self.deliver) as run:
            images = n.render(self.drawing, frames=[2, 0, 1, 2], executable=executable)
        run.assert_called_once()
        args = run.call_args.args[0]
        self.assertEqual(args[0], executable)
        self.assertEqual(args[5], "2,0,1,2")
        self.assertFalse(args[-1].parent.exists())
        self.assertEqual(images, (swatch(2), swatch(0), swatch(1), swatch(2)))

    def test_a_drawing_lets_its_own_shaders_run(self):
        scene = n.Scene(1, 1, fps=24)
        scene.camera("view").shader("looks/dusk.wgsl", amount=1)
        self.drawing, self.consent = scene.freeze(), ["--allow-shaders"]
        with patch("subprocess.run", side_effect=self.deliver) as run:
            self.assertEqual(n.render(self.drawing, frames=[0]), (swatch(0),))
        run.assert_called_once()

    def test_invalid_batches_never_launch(self):
        with patch("subprocess.run") as run:
            with self.assertRaisesRegex(ValueError, "standalone render needs width and height"):
                n.render(n.Scene().freeze(), frames=[0])
            for frames in ([], [0, -1], [0, 2**32], [True], [1.0], "1", b"0", {0}):
                with (
                    self.subTest(frames=frames),
                    self.assertRaises((TypeError, ValueError)),
                ):
                    n.render(self.drawing, frames=frames)
            with self.assertRaises(TypeError):
                n.render(n.Scene(1, 1), frames=[0])
            with self.assertRaisesRegex(ValueError, "8192"):
                n.render(n.Scene(8193, 1).freeze(), frames=[0])
        run.assert_not_called()

    def test_reject_a_partial_request_before_launch_then_render_the_retry(self):
        pending = Cursor([2, 0, 2])
        next(pending)
        with patch("subprocess.run", side_effect=self.deliver) as run:
            with self.assertRaisesRegex(TypeError, "frames"):
                n.render(self.drawing, frames=pending)
            self.assertEqual(pending.position, 1)
            with self.assertRaisesRegex(ValueError, "frames"):
                n.render(self.drawing, frames=Short([2, 0, 2]))
            with self.assertRaisesRegex(ValueError, r"frames\[2\].*32-bit"):
                n.render(self.drawing, frames=[2, 0, 2**32])
            run.assert_not_called()
            self.assertEqual(n.render(self.drawing, frames=Replay([2, 0, 2])),
                             (swatch(2), swatch(0), swatch(2)))
            run.assert_called_once()

    def test_missing_executable(self):
        with TemporaryDirectory() as root, self.assertRaises(FileNotFoundError):
            n.render(self.drawing, frames=[0], executable=Path(root) / "missing")

    def test_native_refusal_keeps_diagnostic_and_discards_output(self):
        with patch("subprocess.run") as run:
            run.return_value = subprocess.CompletedProcess(
                [], 1, stderr=b"frame 3 outside interval"
            )
            with self.assertRaisesRegex(RuntimeError, "frame 3 outside interval"):
                n.render(self.drawing, frames=[0, 3])
        run.assert_called_once()
        self.assertFalse(run.call_args.args[0][-1].parent.exists())

    def test_successful_recovery_surfaces_native_warning(self):
        def recovered(args, **kwargs):
            result = self.deliver(args, **kwargs)
            result.stderr = b"device recovered"
            return result

        with (
            patch("subprocess.run", side_effect=recovered),
            self.assertWarnsRegex(RuntimeWarning, "device recovered"),
        ):
            self.assertEqual(n.render(self.drawing, frames=[0]), (swatch(0),))

    def test_invalid_receipt_rejects_whole_batch(self):
        def invalid(args, **kwargs):
            result = self.deliver(args, **kwargs)
            path = args[-1] / "receipt.json"
            receipt = json.loads(path.read_bytes())
            change(receipt["frames"])
            path.write_text(json.dumps(receipt), encoding="utf-8")
            return result

        changes = {
            "short": lambda entries: entries.pop(),
            "extra": lambda entries: entries.append(entries[0]),
            "reordered": lambda entries: entries.reverse(),
            "unsafe path": lambda entries: entries[1].update(file="../image.png"),
            "wrong frame": lambda entries: entries[1]["trace"]["request"].update(
                timeline_frame=2
            ),
            "boolean frame": lambda entries: entries[1]["trace"]["request"].update(
                timeline_frame=True
            ),
            "draft": lambda entries: entries[1]["render"].update(fidelity="draft"),
            "mixed painters": lambda entries: entries[1]["render"].update(
                painter="cpu"
            ),
            "missing request": lambda entries: entries[1].pop("trace"),
        }
        with patch("subprocess.run", side_effect=invalid):
            for label, change in changes.items():
                with self.subTest(label), self.assertRaises(RuntimeError):
                    n.render(self.drawing, frames=range(2))

    def test_invalid_files_reject_whole_batch(self):
        def invalid(args, **kwargs):
            result = self.deliver(args, **kwargs)
            output = args[-1]
            change(output / "receipt.json", output / "001-f0001.png")
            return result

        def symlink(receipt, png):
            actual = png.rename(png.with_suffix(".backup"))
            png.symlink_to(actual)

        changes = {
            "missing receipt": lambda receipt, png: receipt.unlink(),
            "invalid JSON": lambda receipt, png: receipt.write_bytes(b"{"),
            "missing frame": lambda receipt, png: png.unlink(),
            "symlink": symlink,
            "wrong format": lambda receipt, png: png.write_bytes(b"not a png"),
            "truncated": lambda receipt, png: png.write_bytes(swatch(1)[:-1]),
            "wrong size": lambda receipt, png: png.write_bytes(
                swatch(1)[:19] + b"\x02" + swatch(1)[20:]
            ),
        }
        with patch("subprocess.run", side_effect=invalid):
            for label, change in changes.items():
                with self.subTest(label), self.assertRaises(RuntimeError):
                    n.render(self.drawing, frames=(0, 1))
