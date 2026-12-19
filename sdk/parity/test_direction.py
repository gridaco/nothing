"""Direct one of two placements and verify the saved performance in both writers."""

from fractions import Fraction
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

from nothing import Scene
from nothing.animation import seconds
from nothing.edit import Composition, Shot, controls
from semantic_case import PICTURES, SemanticCase, sample, native_override

HERE = Path(__file__).resolve().parent
BIRD = (HERE.parents[1] / "ncf/docs/media/bird-pair/bird-hop.nothing").read_bytes()


BLINK = ((0, 0), (8, 1), (12, 0))


def bird(
    *, fps: int = 24, delayed: bool = False, keys: tuple[tuple[int, int], ...] = (), name: str = "blink",
) -> bytes:
    """Prepare received art and picture controls by changing the child itself."""
    root = ET.fromstring(BIRD)
    root.set("frame-rate", str(fps))
    if delayed:
        first, second = root.findall("action/play")
        first.set("begin", "6f")
        second.set("begin", "30f")
    eye, = root.findall(".//morph")
    eye.set("id", name)
    for target in root.iter("morph-target"):
        target.set("morph", name)
    if keys:
        track = ET.SubElement(eye, "animate", attributeName="weight", fill="freeze")
        for frame, value in keys:
            key = ET.SubElement(track, "key", frame=str(frame), value=str(value))
            if frame != keys[-1][0]:
                key.set("ease", "linear")
    return ET.tostring(root)


KEYED = bird(keys=BLINK, name="hop")
COLLISION = {"held", "zero", "released"}
EXPECTED = {
    "plain": "", "delayed": "hop.delay=6f", "blink": "blink=0@0f,1@8f,0@12f hop.delay=6f",
    "typo": "hop.delay=6f wink=1", "mixed": "blink=0@20f,1@1/2s",
    "held": "hop=0 hop.delay=6f", "zero": "hop=0", "released": "hop.delay=6f",
}
for state, delta in (("early", -1), ("equal", 0), ("later", 1)):
    EXPECTED[state] = f"blink=0@12f,1@{Fraction(1, 2) + Fraction(delta, 10**30)}s"


def typescript() -> dict[str, bytes]:
    script = """
      import { readFileSync } from 'node:fs';
      import { direct } from './test/direction.ts';
      const [source, keyed] = JSON.parse(readFileSync(0, 'utf8'));
      console.log(JSON.stringify(direct(source, keyed)));
    """
    result = subprocess.check_output(
        ["node", "--input-type=module", "-e", script], cwd=HERE.parent / "js",
        input=json.dumps([BIRD.decode(), KEYED.decode()]).encode(),
    )
    return {name: data.encode() for name, data in json.loads(result).items()}


class Direction(SemanticCase):
    def test_discovery(self) -> None:
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "bird.nothing"
            path.write_bytes(BIRD)
            info = controls(path)
            path.write_bytes(bird(fps=48))
            self.assertEqual(controls(path).fps, 48)
            self.assertEqual((info.fps, info.actions), (24, ("hop",)))
            eye, = info.parameters.values()
            self.assertEqual((eye.name, eye.min, eye.max, eye.base, eye.keyed), ("blink", 0, 1, 0, False))
            self.assertNotIn("wink", info.parameters)
            path.write_bytes(KEYED)
            both = controls(path)
            self.assertEqual(both.actions, ("hop",))
            self.assertTrue(both.parameters["hop"].keyed)

    def test_known_clock(self) -> None:
        for fps in (24, 40, 48):
            with self.subTest(fps=fps):
                child = Scene(208, 216, fps=fps)
                child.group().morph("blink", min=0, max=1)
                film = Composition(208, 216, fps=fps)
                right = film.place(Shot("bird", child.freeze(), frames=48), start=0, duration=48)
                before = film.files()
                with self.assertRaisesRegex(ValueError, "wink"):
                    right.parameter("wink", 1)
                if fps != 48:
                    with self.assertRaisesRegex(ValueError, "increase"):
                        right.parameter("blink", [(20, 0), (seconds(1, 2), 1)])
                self.assertEqual(film.files(), before)
                if fps == 48:
                    right.parameter("blink", [(20, 0), (seconds(1, 2), 1)])
                    self.assertIn(b"blink=0@20f,1@1/2s", film.files()["main.nothing"])
                else:
                    right.parameter("blink", [(0, 0), (8, 1)])
                    self.assertIn(b"blink=0@0f,1@8f", film.files()["main.nothing"])

    def python_edits(self) -> dict[str, bytes]:
        page = Scene(416, 216, fps=24)
        page.sequence("bird.nothing", start=0, duration=48)
        right = page.sequence("bird.nothing", start=0, duration=48, at=(208, 0))
        original = page.freeze()
        self.assertFalse(controls(original).parameters)
        self.assertFalse(controls(original).actions)
        cuts = {"plain": original.ncf()}
        right.delay("hop", frames=6)
        cuts["delayed"] = page.freeze().ncf()
        for take in ("delayed", "blink"):
            with self.assertRaisesRegex(ValueError, "increase"):
                right.parameter("blink", [(8, 1), (8, 0)])
            self.assertEqual(page.freeze().ncf(), cuts[take])
            if take == "delayed":
                right.parameter("blink", [(0, 0), (8, 1), (12, 0)])
                cuts["blink"] = page.freeze().ncf()
        right.parameter("blink", None)
        self.assertEqual(page.freeze().ncf(), cuts["delayed"])
        right.parameter("wink", 1)
        cuts["typo"] = page.freeze().ncf()
        right.parameter("wink", None)
        self.assertEqual(page.freeze().ncf(), cuts["delayed"])

        # Same placement, now delivered against the keyed child with a shared ID.
        right.parameter("hop", 0)
        cuts["held"] = page.freeze().ncf()
        with self.assertRaises(ValueError):
            right.delay("hop", frames=-1)
        self.assertEqual(page.freeze().ncf(), cuts["held"])
        right.delay("hop", frames=0)
        cuts["zero"] = page.freeze().ncf()
        right.delay("hop", frames=6)
        right.parameter("hop", None)
        cuts["released"] = page.freeze().ncf()
        self.assertEqual(cuts["released"], cuts["delayed"])
        right.delay("hop", frames=0)
        self.assertEqual(page.freeze(), original)
        right.parameter("blink", [(20, 0), (seconds(1, 2), 1)])
        cuts["mixed"] = page.freeze().ncf()
        scale = 10**30
        for state, shift in (("early", -1), ("equal", 0), ("later", 1)):
            right.parameter("blink", [(12, 0), (seconds(scale // 2 + shift, scale), 1)])
            cuts[state] = page.freeze().ncf()
        self.assertEqual(original.ncf(), cuts["plain"])
        return cuts

    def test_saved_inputs(self) -> None:
        for writer, cuts in (("Python", self.python_edits()), ("TypeScript", typescript())):
            self.assertEqual(cuts.keys(), EXPECTED.keys())
            for state, inputs in EXPECTED.items():
                with self.subTest(writer=writer, state=state):
                    page = ET.fromstring(cuts[state])
                    self.assertEqual(page.tag, "scene")
                    self.assertEqual(page.attrib, {"width": "416", "height": "216", "frame-rate": "24"})
                    left, right = page
                    link = {"begin": "0f", "dur": "48f", "source-start": "0s", "href": "bird.nothing"}
                    self.assertEqual((left.tag, left.attrib, len(left)), ("sequence", link, 0))
                    self.assertEqual(right.tag, "sequence")
                    self.assertEqual(right.attrib, {**link, "translate-x": "208", "translate-y": "0"})
                    self.assertEqual(len(right), int(bool(inputs)))
                    if inputs:
                        node, = right
                        self.assertEqual((node.tag, len(node)), ("performance", 0))
                        self.assertCountEqual(node.attrib["inputs"].split(), inputs.split())
                    if native_override() is not None:
                        self.check_link(state, cuts[state])
            if PICTURES:
                with self.subTest(writer=writer):
                    self.check_pictures(cuts)

    def check_pictures(self, cuts: dict[str, bytes]) -> None:
        # Independent controls have separate artwork per side and no performance.
        # At integer samples the sub-frame step has completed by frame 13.
        controls = {
            "plain": BIRD,
            "delayed": bird(delayed=True),
            "blink": bird(delayed=True, keys=BLINK),
            "held": bird(delayed=True),
            "zero": BIRD,
            "released": bird(delayed=True, keys=BLINK),
            "mixed": bird(fps=48, keys=((20, 0), (24, 1))),
            "later": bird(keys=((12, 0), (13, 1))),
        }
        frames = [*range(48), 8, 0, 8]
        pictures = {}
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            main, reference = root / "main.nothing", root / "reference.nothing"
            reference.write_bytes(
                b'<scene width="416" height="216" frame-rate="24">'
                b'<sequence href="bird.nothing" begin="0f" dur="48f" source-start="0s"/>'
                b'<sequence href="right.nothing" begin="0f" dur="48f" source-start="0s" translate-x="208"/>'
                b'</scene>'
            )
            for state, right in controls.items():
                left = KEYED if state in COLLISION else BIRD
                (root / "bird.nothing").write_bytes(bird(fps=48) if state == "mixed" else left)
                (root / "right.nothing").write_bytes(right)
                main.write_bytes(cuts[state])
                expected = sample(reference, frames)
                actual = sample(main, frames)
                for at, a, b in zip(frames, actual, expected, strict=True):
                    self.assertTrue(a == b, f"{state} differs from direct artwork at frame {at}")
                self.assertTrue(actual[8] == actual[-3] == actual[-1], state)
                pictures[state] = actual
        self.assertTrue(pictures["held"][8] != pictures["released"][8])
        self.assertTrue(pictures["plain"][8] != pictures["delayed"][8])
        for first, second, changed in (
            ("delayed", "blink", range(1, 12)), ("plain", "later", range(13, 48)),
        ):
            self.assertEqual([i for i in range(48) if pictures[first][i] != pictures[second][i]], list(changed))

    def check_link(self, state: str, main: bytes) -> None:
        order = "times must strictly increase"
        if state == "mixed":
            for fps in (48, 40, 24):
                with self.subTest(fps=fps):
                    self.check_files(main, {"bird.nothing": bird(fps=fps)}, None if fps == 48 else order)
            return
        failure = {"early": order, "equal": order, "typo": 'no parameter has id "wink"'}
        assets = {"bird.nothing": KEYED if state in COLLISION else BIRD}
        self.check_files(main, assets, failure.get(state))
        if state == "held":
            for raw, reason in ((b"hop=0 hop=1", 'parameter "hop" is set twice'),
                                (b"hop.delay=6f hop.delay=0f", 'duplicate delay for action "hop"')):
                self.check_files(main.replace(b"hop=0 hop.delay=6f", raw), assets, reason)
