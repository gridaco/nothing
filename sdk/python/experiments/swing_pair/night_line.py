"""Night Line. Bake the measured pair onto two straps in a train at dusk."""

import json
from pathlib import Path
import sys

from nothing import Scene, paint
from nothing.timeline import Timeline


INK, TEAL, PAPER, GOLD = "#102038FF", "#275667FF", "#FFF0CAFF", "#FFB741FF"


def box(g, x, y, w, h, fill, radius=0):
    g.rect(at=(x, y), width=w, height=h, fill=fill, radius=radius)


def carriage(scene):
    sky = paint.linear(
        (0, 100), (0, 550), [(0, "#344387FF"), (0.48, "#CC6684FF"), (1, "#FFBF6AFF")]
    )
    scene.path("M0 0H1280V720H0Z", fill=sky)
    scene.circle(at=(492, 327), r=60, fill=PAPER)
    for x, y, width in [(188, 253, 160), (500, 345, 213), (786, 310, 144), (1090, 265, 280)]:
        box(scene, x, y, width, 5, "#FFA894AA", 3)
    for layer, color in enumerate(("#724C79FF", "#343967FF", "#192A50FF")):
        for i in range(23):
            x = 60 * i + 15 * layer
            top = 367 + 57 * layer + (123 * i + 22 * layer) % 87 - (i % 5 == 3) * 69
            box(scene, x, top + 140, 60, 280, color)
            if layer == 1:
                box(scene, x, top, 4, 50, color)
            if layer:
                for j in range(3):
                    box(
                        scene,
                        x - 17 + 16 * j,
                        top + 18 + 19 * (j % 2),
                        8,
                        9,
                        GOLD if (i + j) % 3 else "#EC8267FF",
                    )
    for x in (216, 806, 1150):
        for offset, width in ((0, 52), (42, 11)):
            box(scene.group(at=(x + offset, 340), rotation=22), 0, 0, width, 680, "#FFF7E511")
    frame = scene.path(
        "M0 0H1280V720H0Z M110 152H536Q598 152 598 214V493Q598 555 536 555H110Q48 555 48 493V214Q48 152 110 152Z "
        "M744 152H1170Q1232 152 1232 214V493Q1232 555 1170 555H744Q682 555 682 493V214Q682 152 744 152Z",
        fill=TEAL,
        fill_rule="evenodd",
    )
    frame.stroke(INK, width=14)
    box(scene, 640, 351, 6, 463, INK)
    box(scene, 640, 39, 1280, 82, INK)
    for x in (322, 958):
        box(scene, x, 24, 541, 17, PAPER, 8)
    for y, h, color in ((96, 42, INK), (92, 30, "#81ADAFFF"), (85, 8, PAPER)):
        box(scene, 640, y, 1280, h, color)


def strap(scene, x, readings, spacing):
    handle = scene.group(at=(x, 95))
    handle.rotation.linear(
        [(r["project_frame"] * spacing, r["after_spring"]) for r in readings], fill="freeze"
    )
    box(handle, 0, 115, 37, 230, INK, 9)
    box(handle, 0, 113, 27, 226, PAPER, 8)
    box(handle, 0, 117, 6, 180, "#D4975FFF")
    grip = "M-26 218Q0 175 26 218L84 317Q101 351 61 351H-61Q-101 351 -84 317Z"
    for y, color, width in ((3, INK, 43), (0, "#C35433FF", 32), (-4, GOLD, 25)):
        handle.group(at=(0, y)).path(grip).stroke(color, width=width, join="round")
    for y in (4, 205):
        box(handle, 0, y, 59, 63, INK, 13)
        box(handle, 0, y - 3, 47, 50, "#E86548FF", 9)
        handle.circle(at=(0, y - 3), r=8, fill=INK)
        handle.circle(at=(0, y - 4), r=5, fill=PAPER)


def build(report, project):
    film = Timeline(1280, 720, fps=24)
    project.mkdir(parents=True)
    for take, label, spacing in (("step", "Just stopped", 3), ("rest", "At rest", 2)):
        scene = Scene(1280, 720, fps=24)
        carriage(scene)
        rows = report[take]["playback"]["readings"]
        for track, x in (("V1", 322), ("V2", 958)):
            turns = [r for r in rows if r["occurrence"] == f"{track}:swing.nothing@0"]
            if [r["project_frame"] for r in turns] != list(range(25)):
                raise ValueError(f"expected all 25 readings for {take} {track}")
            strap(scene, x, turns, spacing)
        box(scene, 640, 655, 1280, 142, INK)
        box(scene, 640, 589, 1280, 7, GOLD)
        scene.circle(at=(100, 654), r=34, fill=GOLD)
        for text, x, size, color, anchor in (
            ("N", 100, 39, INK, "middle"),
            ("Night Line", 159, 45, PAPER, "start"),
            (label, 1210, 42, GOLD, "end"),
        ):
            scene.text(
                text,
                at=(x, 669),
                size=size,
                anchor=anchor,
                font="Avenir Next",
                weight=700,
                fill=color,
            )
        source = f"{take}.nothing"
        (project / source).write_bytes(scene.freeze().ncf())
        film.place(source, start=film.duration, duration=25 * spacing)
    (project / "composition.timeline").write_bytes(film.index())


if __name__ == "__main__":
    build(json.loads(Path(sys.argv[1]).read_bytes()), Path(sys.argv[2]))
