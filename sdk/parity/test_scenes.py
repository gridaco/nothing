"""Small revisions to a station board. Preserve the surrounding drawing on every retry."""

from fractions import Fraction
import json
from pathlib import Path
import subprocess
from xml.etree import ElementTree as ET

from nothing import Drawing, Scene
from nothing.animation import seconds
from semantic_case import Control, SemanticCase, native_override


class Stations(SemanticCase):
    def test_board(self) -> None:
        """Check the narrower TypeScript profile against explicit delivery expectations."""
        script = Path(__file__).resolve().parents[1] / "js/test/board.ts"
        files = json.loads(subprocess.check_output(["node", script]))
        board = ET.fromstring(files["board"])
        self.assertEqual(board.attrib, {"width": "320", "height": "180", "frame-rate": "24"})
        sign, = board.findall("group/group")
        self.assertEqual(sign.get("opacity"), "0.9")
        card, label = sign.findall("shape")
        rect, = card.findall("rect")
        self.assertEqual(rect.get("corner-radius"), "12")
        paint, = card.findall("fill/paint/solid")
        self.assertEqual(paint.get("color"), "#FFF4D9FF")
        text, = label.findall("text")
        self.assertEqual("".join(text.itertext()), "A & B\t07\t")
        flash, = text.findall("span/fill/paint/solid/animate/key[@frame='6']")
        self.assertEqual(flash.get("value"), "#FFCC44FF")
        base, correction = board.findall("group/animate[@attributeName='translate-x']")
        self.assertEqual((base.get("repeatCount"), correction.get("repeatCount")), ("1", None))
        self.assertEqual(base[-1].attrib, {"frame": "6", "value": "160"})
        self.assertEqual(correction[-1].attrib, {"time": "1/4s", "value": "156"})
        first, second = board.findall("action[@id='pulse']/play")
        self.assertEqual((first.get("begin"), first.get("fade-out")), ("0f", None))
        self.assertEqual(second.attrib, {"begin": "5/4s", "fade-out": "0f", "fill": "freeze", "rate": "1"})
        opening, closing = ET.fromstring(files["main"])
        self.assertEqual(opening.attrib, {"begin": "6f", "dur": "12f", "source-start": "1/6s", "href": "board.nothing"})
        self.assertEqual(closing.attrib, {"begin": "24f", "dur": "12f", "source-start": "0s", "href": "board.nothing"})
        if native_override() is not None:
            reference = Scene(320, 180, fps=24)
            panel = reference.group(at=(156, 90)).group(opacity=.7)
            panel.rect(at=(0, 0), width=260, height=72, radius=12, fill="#FFF4D9FF")
            label_ref = panel.text("A & B    ", at=(0, 8), font="Arial", size=24, anchor="middle", fill="#132846FF")
            label_ref.span("07    ", fill="#FFCC44FF")
            self.check_files(files["board"].encode(), {}, frame=6, control=(reference.freeze().ncf(), 0))
            self.check_files(files["main"].encode(), {"board.nothing": files["board"].encode()},
                             frame=8, control=(files["board"].encode(), 6))

    def check_edit(
        self, before: bytes, after: Drawing, path: str, changes: dict[str, str],
        control: Control, assets: dict[str, bytes] | None = None, *, frame: int = 6,
    ) -> None:
        """Only the named XML attributes of one known owner may change."""
        expected = ET.fromstring(before)
        owner, = expected.findall(path)
        for name, value in changes.items():
            self.assertNotEqual(owner.get(name), value)
            owner.set(name, value)
        self.assertEqual(ET.canonicalize(after.ncf()), ET.canonicalize(ET.tostring(expected)))
        self.check_drawing(after, assets, frame=frame, control=control)

    def test_scene(self) -> None:
        page = Scene(fps=Fraction(30000, 1001))
        lamp = page.group().group(at=(12, 24))
        lamp.circle(at=(0, 0), r=4, fill="red")
        before = page.freeze().ncf()
        self.assertEqual(ET.fromstring(before).attrib, {"frame-rate": "30000/1001"})
        with self.assertRaisesRegex(ValueError, "opacity"):
            lamp.transform(at=(18, 24), opacity=2)
        self.assertEqual(page.freeze().ncf(), before)
        lamp.transform(at=(18, 24))
        revised = page.freeze().ncf()
        self.assertEqual(before.count(b'translate-x="12"'), 1)
        self.assertEqual(revised, before.replace(b'translate-x="12"', b'translate-x="18"'))
        if native_override() is not None:
            self.check_files(revised, {}, refusal="needs width and height")
        board = Scene(160, 90, fps=24)
        board.sequence("lamp.nothing", start=0, duration=24)
        reference = Scene(160, 90, fps=24)
        reference.circle(at=(18, 24), r=4, fill="red")
        self.check_drawing(board.freeze(), {"lamp.nothing": revised}, control=(reference.freeze().ncf(), 0))

    def test_geometry(self) -> None:
        page = Scene(160, 90, fps=24)
        route = page.polyline([(12, 45), (80, 25), (148, 45)])
        route.stroke("white", width=2)
        route.at_vertex(1).circle(at=(0, 0), r=4, fill="red")
        before = page.freeze().ncf()
        self.assertIsNotNone(ET.fromstring(before).find("shape/group[@vertex='1']"))
        with self.assertRaisesRegex(ValueError, "vertices"):
            route.set_points([(12, 45), (148, 45)])
        self.assertEqual(page.freeze().ncf(), before)
        route.set_points([(12, 45), (80, 60), (148, 45)])
        reference = Scene(160, 90, fps=24)
        reference.polyline([(12, 45), (80, 60), (148, 45)]).stroke("white", width=2)
        reference.circle(at=(80, 60), r=4, fill="red")
        self.check_edit(before, page.freeze(), "shape/polyline", {"points": "12,45 80,60 148,45"},
                        (reference.freeze().ncf(), 0), frame=0)

    def test_lettering(self) -> None:
        page = Scene(320, 180, fps=24)
        line = page.group().text("A & B\t", at=(160, 90), anchor="middle", font="Arial", size=24)
        number = line.span("07\t", fill="white")
        flash = number.fill.hold([(0, "white"), (6, "red"), (12, "white")])
        before = page.freeze().ncf()
        text, = ET.fromstring(before).findall("group/shape/text")
        self.assertEqual("".join(text.itertext()), "A & B\t07\t")
        self.assertNotIn("font-size", text[0].attrib)
        with self.assertRaises(ValueError):
            flash.set_key(frame=6, value="#FFCC44")
        self.assertEqual(page.freeze().ncf(), before)
        flash.set_key(frame=6, value="#FFCC44FF")
        reference = Scene(320, 180, fps=24)
        label = reference.text("A & B    ", at=(160, 90), anchor="middle", font="Arial", size=24)
        label.span("07    ", fill="#FFCC44FF")
        self.check_edit(before, page.freeze(), ".//span/fill/paint/solid/animate/key[@frame='6']",
                        {"value": "#FFCC44FF"}, (reference.freeze().ncf(), 0))

    def test_view(self) -> None:
        page = Scene(160, 90, fps=24)
        page.circle(at=(24, 45), r=4, fill="red")
        wide = page.camera("wide")
        detail = page.camera("detail", center=(24, None), zoom=2)
        cut = page.view.hold([(0, wide), (12, detail), (24, wide)])
        before = page.freeze().ncf()
        camera, = ET.fromstring(before).findall("camera[@id='detail']")
        self.assertNotIn("center-y", camera.attrib)
        foreign = Scene(160, 90).camera("wide")
        with self.assertRaisesRegex(ValueError, "scene"):
            cut.set_key(frame=12, value=foreign)
        self.assertEqual(page.freeze().ncf(), before)
        cut.set_key(frame=12, value=wide)
        self.check_edit(before, page.freeze(), "animate[@attributeName='camera']/key[@frame='12']",
                        {"value": "wide"}, (before, 0), frame=12)

    def test_tracks(self) -> None:
        page = Scene(160, 90, fps=24)
        car = page.group()
        car.rect(at=(0, 45), width=16, height=8, radius=2, fill="white")
        car.x.linear([(0, 12), (6, 48)], repeat=1)
        correction = car.x.hold([(0, 12), (seconds(1, 4), 48)], overlap=True, fill="freeze")
        before = page.freeze().ncf()
        tracks = ET.fromstring(before).findall("group/animate")
        self.assertEqual([t.get("repeatCount") for t in tracks], ["1", None])
        with self.assertRaisesRegex(ValueError, "multiple"):
            car.x.set_key(frame=6, value=60)
        with self.assertRaisesRegex(ValueError, "seconds"):
            correction.set_key(frame=6, value=60)
        self.assertEqual(page.freeze().ncf(), before)
        correction.set_key(at=seconds(1, 4), value=60)
        reference = Scene(160, 90, fps=24)
        reference.rect(at=(60, 45), width=16, height=8, radius=2, fill="white")
        self.check_edit(before, page.freeze(), "group/animate/key[@time='1/4s']", {"value": "60"},
                        (reference.freeze().ncf(), 0))

    def test_actions(self) -> None:
        page = Scene(160, 90, fps=24)
        lamp = page.group()
        lamp.circle(at=(24, 45), r=6, fill="red")
        pulse = page.action("pulse", duration=12)
        pulse.linear(lamp.opacity, [(0, 1), (6, 0), (12, 1)])
        pulse.play(start=0)
        last = pulse.play(start=24, fade_out=6)
        before = page.freeze().ncf()
        self.assertNotIn("fade-out", ET.fromstring(before).findall("action/play")[0].attrib)
        with self.assertRaisesRegex(ValueError, "fade"):
            last.retime(start=30, fill="freeze")
        self.assertEqual(page.freeze().ncf(), before)
        last.retime(start=30, fill="freeze", fade_out=0)
        self.check_edit(before, page.freeze(), "action/play[@begin='24f']",
                        {"begin": "30f", "fill": "freeze", "fade-out": "0f"}, (before, 6), frame=36)

    def test_actions_cross_unit_start(self) -> None:
        page = Scene(160, 90, fps=24)
        car = page.group()
        car.rect(at=(0, 45), width=16, height=8, fill="white")
        depart = page.action("depart", duration=12)
        depart.linear(car.x, [(0, 12), (12, 148)])
        play = depart.play(start=24)
        before = page.freeze().ncf()
        with self.assertRaises(ValueError):
            play.retime(start=-1)
        self.assertEqual(page.freeze().ncf(), before)
        play.retime(start=seconds(5, 4))
        self.check_edit(before, page.freeze(), "action/play[@begin='24f']", {"begin": "5/4s"}, (before, 30), frame=36)
        play.start = seconds(1, 2)
        self.check_edit(before, page.freeze(), "action/play[@begin='24f']", {"begin": "1/2s"}, (before, 30), frame=18)

    def test_placement(self) -> None:
        source = Scene(160, 90, fps=48)
        source.circle(at=(12, 45), r=4, fill="red").x.linear([(0, 12), (48, 148)])
        page = Scene(160, 90, fps=24)
        first = page.sequence("train.nothing", start=3, duration=15, source_start=seconds(1, 48))
        page.sequence("train.nothing", start=24, duration=12)
        before = page.freeze().ncf()
        with self.assertRaisesRegex(ValueError, "crop"):
            first.crop(start=18)
        self.assertEqual(page.freeze().ncf(), before)
        first.crop(start=6)
        self.assertEqual(first.source_time(6).frame(fps=48), 7)
        with self.assertRaises(ValueError):
            first.source_time(18)
        self.check_edit(before, page.freeze(), "sequence[@begin='3f']",
                        {"begin": "6f", "dur": "12f", "source-start": "7/48s"},
                        (source.freeze().ncf(), 7),
                        {"train.nothing": source.freeze().ncf()})
