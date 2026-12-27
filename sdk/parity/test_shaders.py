"""Repaint a sign, a linked lamp, a shot and the whole picture. Both writers save the same files."""

import json
from pathlib import Path
import re
import subprocess
from xml.etree import ElementTree as ET

from nothing import Scene
from nothing.animation import seconds
from nothing.edit import Composition, Shot
from semantic_case import SemanticCase, native_override

ROOT = Path(__file__).resolve().parents[2]
LOOKS = {
    "looks/pencil.wgsl": b"""
fn effect(p: vec2f, color: vec4f, amount: f32, paper: vec4f) -> vec4f {
    let stripe = step(0.5, fract((p.x + p.y) / 8.0));
    return mix(color, mix(paper * color.a, color, stripe), amount);
}
""",
    "looks/dusk.wgsl": b"""
fn effect(p: vec2f, color: vec4f, amount: f32) -> vec4f {
    return vec4f(color.rgb * (1.0 - amount), color.a);
}
""",
    "looks/plain.wgsl": b"fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }\n",
}

Case = tuple[str, dict[str, float | str], str]


def reserved(path: str, opening: str) -> set[str]:
    """Read one list of WGSL's reserved words from its source."""
    source = (ROOT / path).read_text(encoding="utf-8").split(opening, 1)[1]
    return set(re.split(r'"|`', source, maxsplit=1)[0].replace("\\\n", " ").split())


def javascript(cases: list[Case]) -> dict[str, object]:
    script = ROOT / "sdk/js/test/shaders.ts"
    given = json.dumps([[href, controls] for href, controls, _ in cases])
    result: dict[str, object] = json.loads(subprocess.check_output(["node", script], input=given.encode()))
    return result


class Shaders(SemanticCase):
    def film(self) -> dict[str, bytes]:
        page = Scene(320, 180, fps=24)
        sign = page.group(at=(160, 90))
        sign.circle(at=(0, 0), r=40, fill="#FF703CFF")
        pencil = sign.shader("looks/pencil.wgsl", amount=0, paper="#F6EFE0FF")
        sign.shader("looks/plain.wgsl")
        drawn = pencil.amount.linear([(0, 0), (18, 1)], fill="freeze")
        pencil.paper.hold([(0, "#F6EFE0FF"), (seconds(1, 2), "#102030FF")])
        before = page.freeze()
        for reason, edit in (
            ("amount holds a number", lambda: drawn.set_key(frame=18, value="#FFFFFFFF")),
            ("paper holds a color", lambda: pencil.paper.set_key(at=seconds(1, 2), value=1)),
            ("amount already has a track", lambda: pencil.amount.hold([(0, 0), (18, 1)])),
            ("reserves", lambda: sign.shader("looks/pencil.wgsl", paper="#FFFFFFFF", loop=1)),
        ):
            with self.subTest(reason=reason), self.assertRaisesRegex((TypeError, ValueError), reason):
                edit()
        self.assertEqual(page.freeze(), before)
        drawn.set_key(frame=18, value=.75)
        page.sequence("lamp.nothing", start=0, duration=24).shader("looks/dusk.wgsl", amount=.25)

        front = page.camera("front", center=(150, None), zoom=1.25, roll=3)
        front.shader("looks/dusk.wgsl", amount=.5).amount.linear([(0, 0), (24, .5)])
        front.shader("looks/plain.wgsl")

        film = Composition(320, 180, fps=24)
        shot = Shot("sign", page.freeze(), frames=24)
        film.place(shot, start=0, duration=24)
        again = film.place(shot, start=24, duration=24)
        again.shader("looks/dusk.wgsl", amount=0).amount.linear([(24, 0), (48, 1)])
        return film.files()

    def test_same_files(self) -> None:
        """Compare the writers with each other, and the sign's shader with what the format asks for."""
        python = self.film()
        typescript = javascript([])["files"]
        assert isinstance(typescript, dict)
        self.assertEqual(python.keys(), typescript.keys())
        for name, written in python.items():
            with self.subTest(name=name):
                self.assertEqual(ET.canonicalize(written), ET.canonicalize(typescript[name]))
        sign = ET.fromstring(python["sign.nothing"])
        steps, = sign.findall("group/filter")
        self.assertEqual(ET.canonicalize(ET.tostring(steps), strip_text=True), ET.canonicalize("""
            <filter>
              <shader href="looks/pencil.wgsl">
                <param name="amount" value="0">
                  <animate attributeName="value" fill="freeze">
                    <key frame="0" value="0" ease="linear"/><key frame="18" value="0.75"/>
                  </animate>
                </param>
                <param name="paper" value="#F6EFE0FF">
                  <animate attributeName="value" fill="remove">
                    <key frame="0" value="#F6EFE0FF" ease="hold"/><key time="1/2s" value="#102030FF"/>
                  </animate>
                </param>
              </shader>
              <shader href="looks/plain.wgsl"/>
            </filter>""", strip_text=True))
        self.assertEqual([node.get("href") for node in sign.findall("camera/filter/shader")],
                         ["looks/dusk.wgsl", "looks/plain.wgsl"])
        if native_override() is not None:
            lamp = Scene(320, 180, fps=24).freeze().ncf()
            self.check_files(python["main.nothing"],
                             {"sign.nothing": python["sign.nothing"], "lamp.nothing": lamp, **LOOKS})

    def test_same_refusals(self) -> None:
        """One table for both writers. A name has to be one that WGSL takes for an input."""
        look = "looks/pencil.wgsl"
        words = reserved("ncf/shared/shader.rs", 'const RESERVED: &str = "')
        self.assertGreater(len(words), 100)
        self.assertEqual(reserved("sdk/python/src/nothing/_shader.py", 'frozenset("""'), words)
        self.assertEqual(reserved("sdk/js/src/shader.ts", "new Set(`"), words)
        cases: list[Case] = [
            (look, {}, ""), ("../Looks/Pencil.WGSL", {"amount": -1.5, "ink": "#0a0B0cFf"}, ""),
            (look, {"p1": 1, "_width": 2, "name": 3, "Colour": 4, "vec4f": 5, "Größe": 6, "두께": 7,
                    "nothing": 8, "Nothing_x": 9}, ""),
            ("looks/pencil.glsl", {}, ".wgsl"), ("looks/pencil", {}, ".wgsl"), ("", {}, ""),
            (".wgsl", {}, ".wgsl"), ("looks/.wgsl", {}, ".wgsl"), ("looks/pencil.wgsl/", {}, ".wgsl"),
            ("/looks/pencil.wgsl", {}, "relative"), ("\\looks\\pencil.wgsl", {}, "relative"),
            ("https://example.com/pencil.wgsl", {}, "relative"), ("looks/a:b.wgsl", {}, "relative"),
            (look, {"paper": "#FFF"}, "paper"), (look, {"paper": "beige"}, "paper"),
            (look, {"amount": 1e39}, "amount"), (look, {"size": 1, "amount": "0.5"}, "amount"),
            # What a shader finds without asking. `check_name` in `ncf/shared/shader.rs` has the same.
            (look, {"p": 1}, "the point"), (look, {"color": "#FFFFFFFF"}, "the point"),
            (look, {"source": 1}, "the point"), (look, {"bounds": "#FFFFFFFF"}, "the point"),
            (look, {"nothing_": 1}, "begin with nothing_"), (look, {"nothing_ink": 1}, "begin with nothing_"),
            (look, {"_": 1}, "letters, digits"),
            (look, {"": 1}, "letters, digits"), (look, {"2nd": 1}, "letters, digits"),
            (look, {"line-width": 1}, "letters, digits"), (look, {"line width": 1}, "letters, digits"),
            (look, {"__proto__": 1}, "reserves"), (look, {"__size": 1}, "reserves"),
        ]
        cases.extend((look, {word: 1}, "reserves") for word in sorted(words))
        accepted = [0, 1, 2]
        tried = javascript(cases)["tried"]
        assert isinstance(tried, list)
        for i, ((href, controls, reason), other) in enumerate(zip(cases, tried, strict=True)):
            with self.subTest(href=href, controls=controls):
                scene = Scene(8, 8, fps=24)
                group = scene.group()
                blank = scene.freeze()
                if i in accepted:
                    group.shader(href, **controls)
                    self.assertEqual(ET.canonicalize(scene.freeze().ncf()), ET.canonicalize(other["file"]))
                    continue
                with self.assertRaisesRegex((TypeError, ValueError), re.escape(reason)):
                    group.shader(href, **controls)
                self.assertEqual(scene.freeze(), blank)
                self.assertIn(reason, other["refusal"])
        if native_override() is not None:
            # Only whoever opens the file knows its controls.
            page = Scene(320, 180, fps=24)
            page.group().shader(look, amuont=1, amount=1, paper="#F6EFE0FF")
            self.check_files(page.freeze().ncf(), LOOKS, 'no control "amuont"')
