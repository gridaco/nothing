"""Small cross-writer revisions from Station and Lucky Cats, without production assets."""

import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

from nothing import Scene
from nothing.animation import seconds
from nothing.edit import Composition, Shot
from semantic_case import PICTURES, SemanticCase, sample, native_override

GOLD = "#FFC308FF"


def station_control(train_x: int, ticket_x: int, zoom: float) -> bytes:
    """Place the two objects at known screen coordinates without a moving parent."""
    page = Scene(1280, 720, fps=24)
    page.group(at=(train_x, 400), scale=(zoom, zoom)).circle(at=(0, 0), r=18, fill=GOLD)
    ticket = page.group(at=(ticket_x, 400), scale=(zoom, zoom))
    ticket.rect(at=(0, -62), width=78, height=50, radius=10, fill=GOLD)
    ticket.text("07", at=(0, -51), size=32, anchor="middle", font="Arial", weight=700, fill="#211B44FF")
    return page.freeze().ncf()


class Films(SemanticCase):
    js: dict[str, dict[str, str]]

    @classmethod
    def setUpClass(cls) -> None:
        script = Path(__file__).resolve().parents[1] / "js/test/films.ts"
        cls.js = json.loads(subprocess.check_output(["node", script]))

    def test_ticket(self) -> None:
        for parent in ("train", "route"):
            with self.subTest(parent=parent):
                self.check_ticket(parent)

    def check_ticket(self, parent: str) -> None:
        page = Scene(1280, 720, fps=24)
        route = page.group(at=(640, 400))
        for scale in (route.scale_x, route.scale_y):
            scale.linear([(24, 1), (96, 1.1)], fill="freeze")
        train = route.group(at=(-400, 0))
        train.circle(at=(0, 0), r=18, fill=GOLD)
        owner, x = (train, 0) if parent == "train" else (route, 200)
        owner.rect(at=(x, -62), width=78, height=50, radius=10, fill=GOLD)
        owner.text("07", at=(x, -51), size=32, anchor="middle", font="Arial", weight=700, fill="#211B44FF")
        trip = train.x.linear([(24, -400), (96, 400)], fill="freeze")
        approved = page.freeze()
        before = approved.ncf()
        with self.assertRaisesRegex(ValueError, "95"):
            trip.set_key(frame=95, value=300)
        self.assertEqual(page.freeze().ncf(), before)
        with self.assertRaisesRegex(ValueError, "frame=96"):
            trip.set_key(at=seconds(4), value=300)
        self.assertEqual(page.freeze().ncf(), before)
        trip.set_key(frame=96, value=300)
        shorter = page.freeze()
        trip.set_key(frame=96, value=400)
        self.assertEqual(page.freeze().ncf(), before)
        self.assertEqual(approved.ncf(), before)

        expected = ET.fromstring(before)
        stop, = expected.findall("group/group/animate[@attributeName='translate-x']/key[@frame='96']")
        self.assertEqual(stop.get("value"), "400")
        stop.set("value", "300")
        self.assertEqual(ET.canonicalize(shorter.ncf()), ET.canonicalize(ET.tostring(expected)))
        host = "group/group" if parent == "train" else "group"
        card, = expected.findall(f"{host}/shape[@translate-x='{x}']/rect")
        label, = expected.findall(f"{host}/shape/text[@x='{x}']")
        self.assertEqual((card.get("width"), label.text), ("78", "07"))
        for state, py, end in (("before", before, 1080), ("shorter", shorter.ncf(), 970)):
            ts = self.js[parent][state].encode()
            self.assertEqual(ET.canonicalize(py, strip_text=True), ET.canonicalize(ts, strip_text=True))
            if native_override() is not None:
                for take in (py, ts):
                    stop_at = station_control(end, end if parent == "train" else 860, 1.1)
                    self.check_files(take, {}, frame=96, control=(stop_at, 0))
                    if PICTURES:
                        start_at = station_control(240, 240 if parent == "train" else 840, 1)
                        self.check_files(take, {}, frame=24, control=(start_at, 0))

    def test_wave(self) -> None:
        page = Scene(40, 40, fps=24)
        paw = page.group()
        paw.circle(at=(20, 20), r=8, fill=GOLD)
        wave = page.action("wave", duration=12)
        wave.linear(paw.y, [(0, 0), (6, -8), (12, 0)])
        # The last delayed opening play ends at frame 40 (0 + 28 + 12).
        for start in (0, 48, 104):
            wave.play(start=start)
        blink = page.action("blink", duration=4)
        blink.linear(paw.opacity, [(0, 1), (2, 0), (4, 1)])
        blink.play(start=16)

        shot = Shot("paw", page.freeze(), frames=168)
        film = Composition(600, 40, fps=24)
        middle = []
        for seat in range(15):
            for start, end in ((0, 40), (40, 96), (96, 168)):
                copy = film.place(shot, start=start, duration=end - start, source_start=start)
                copy.x.linear([(0, seat * 40), (39, seat * 40)], fill="freeze")
                copy.delay("blink", frames=(7 * seat) % 17)
                if start == 40:
                    copy.delay("wave", frames=2 * seat)
                    middle.append(copy)
                elif start == 0 and seat == 0:
                    copy.delay("wave", frames=1)
                elif start == 96 and seat == 14:
                    copy.delay("wave", frames=3)
        before = film.files()
        original = before["main.nothing"]
        for copy in middle:
            copy.delay("wave", frames=0)
        after = film.files()
        self.assertEqual(before["main.nothing"], original)
        self.assertEqual(after["paw.nothing"], before["paw.nothing"])

        expected = ET.fromstring(original)
        self.assertEqual(len(expected), 45)
        windows = [("0f", "40f", "0s"), ("40f", "56f", "5/3s"), ("96f", "72f", "4s")]
        for index, layer in enumerate(expected):
            seat, phase = divmod(index, 3)
            self.assertEqual(layer.get("href"), "./paw.nothing")
            self.assertEqual(tuple(layer.get(k) for k in ("begin", "dur", "source-start")), windows[phase])
            track, = layer.findall("animate[@attributeName='translate-x']")
            self.assertEqual([k.get("value") for k in track], [str(seat * 40)] * 2)
            delay = 2 * seat if phase == 1 else {0: 1, 44: 3}.get(index, 0)
            cues = {"blink": (7 * seat) % 17, "wave": delay}
            inputs = [f"{name}.delay={n}f" for name, n in cues.items() if n]
            self.assertEqual([cue.get("inputs") for cue in layer.findall("performance")],
                             [" ".join(inputs)] if inputs else [])
            if phase == 1 and delay:
                cue, = layer.findall("performance")
                cue.set("inputs", " ".join(inputs[:-1]))
        self.assertEqual(ET.canonicalize(after["main.nothing"]), ET.canonicalize(ET.tostring(expected)))
        py = {"shot": before["paw.nothing"], "rolling": original, "together": after["main.nothing"]}
        ts = {k: v.encode() for k, v in self.js["cats"].items()}
        for key in py:
            self.assertEqual(ET.canonicalize(py[key], strip_text=True), ET.canonicalize(ts[key], strip_text=True))
        if native_override() is not None:
            for files in (py, ts):
                for key in ("rolling", "together"):
                    self.check_files(files[key], {"paw.nothing": files["shot"]})
        if PICTURES:
            self.assertTrue(self.wave_pictures(py) == self.wave_pictures(ts), "Writers disagree")

    def wave_pictures(self, files: dict[str, bytes]) -> tuple[bytes, ...]:
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "paw.nothing").write_bytes(files["shot"])
            frames = [54, 6, 39, 40, 95, 96, 110, 54]
            takes = []
            for key in ("rolling", "together"):
                entry = root / f"{key}.nothing"
                entry.write_bytes(files[key])
                take = sample(entry, frames)
                self.assertTrue(take[0] == take[-1], "Frame 54 changed after a seek")
                takes.append(take)
            rolling, together = takes
            self.assertTrue(rolling[0] != together[0], "Wave did not change")
            for i, frame in enumerate(frames[1:-1], start=1):
                self.assertTrue(rolling[i] == together[i], f"Edit escaped the wave at frame {frame}")
            raised = Scene(600, 40, fps=24)
            for x in range(20, 600, 40):
                raised.circle(at=(x, 12), r=8, fill=GOLD)
            control = root / "raised.nothing"
            control.write_bytes(raised.freeze().ncf())
            self.assertTrue(together[0] == sample(control, [0])[0], "Expected all fifteen paws up")
            return rolling + together
