"""Check both takes of the moving light against the guide's observation table."""

from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


WRITERS = ("Python", "TypeScript")
FRAMES = (0, 6, 12)
TAKES = {"first": "First take · x", "revised": "Revised take · x"}
COLUMNS = ("Frame", *TAKES.values())


def positions(path: Path) -> tuple[Fraction, Fraction, Fraction]:
    """Read the two keyed endpoints. Derive the midpoint only for this linear track."""
    scene = ET.parse(path).getroot()
    if scene.tag != "scene" or scene.attrib != {"width": "160", "height": "90", "frame-rate": "24"}:
        raise ValueError("expected a 160 × 90 scene at 24 fps")
    group, = scene
    if group.tag != "group" or group.get("translate-y") != "45":
        raise ValueError("the light must stay at y = 45")
    shape, = group.findall("shape")
    if any(shape.get(axis, "0") != "0" for axis in ("translate-x", "translate-y")):
        raise ValueError("the light must stay at the group origin")
    if any(node.get("opacity", "1") != "1" for node in (group, shape)):
        raise ValueError("the light must remain opaque")
    circle, = shape.findall("circle")
    paint, = shape.findall("fill/paint/solid")
    if circle.get("r") != "6" or paint.get("color") != "#FF8054FF":
        raise ValueError("the light's radius or paint changed")
    track, = group.findall("animate")
    if track.attrib != {"attributeName": "translate-x", "fill": "freeze"}:
        raise ValueError("expected one horizontal track with a held final key")
    start, end = track
    if (start.tag != "key" or end.tag != "key" or start.get("ease") != "linear"
            or start.get("frame") != "0" or end.get("frame") != "12"):
        raise ValueError("expected linear keys at frames 0 and 12")
    a, b = Fraction(start.attrib["value"]), Fraction(end.attrib["value"])
    if Fraction(group.attrib["translate-x"]) != a:
        raise ValueError("the group moved away from its starting key")
    return a, (a + b) / 2, b


def check(folder: Path, rows):
    if any(type(row[col]) is not int for row in rows for col in TAKES.values()):
        raise ValueError("expected integer positions for both takes")
    first, revised = TAKES.values()
    if rows[0][first] != rows[0][revised] or rows[-1][first] <= rows[-1][revised]:
        raise ValueError("preserve the start and shorten the move")
    captures = {column: folder / f"{take}.nothing" for take, column in TAKES.items()}
    errors = []
    for column, path in captures.items():
        for row, actual in zip(rows, positions(path), strict=True):
            if actual != row[column]:
                errors.append(f"{path.name} frame {row['Frame']}: expected x = {row[column]}, got {actual}")
    if errors:
        raise ValueError("\n".join(errors))
    return captures


def pictures(captures, rows, sample):
    # Place the static control directly, bypassing both writers and the group.
    with TemporaryDirectory() as tmp:
        control = Path(tmp) / "static.nothing"
        for column, path in captures.items():
            frames = sample(path, FRAMES, seek=6)
            for row, actual in zip(rows, frames, strict=True):
                x = row[column]
                control.write_text(
                    f'<scene width="160" height="90" frame-rate="24"><shape translate-x="{x}" translate-y="45">'
                    '<circle r="6"/><fill><paint><solid color="#FF8054FF"/></paint></fill></shape></scene>',
                    encoding="utf-8",
                )
                if actual != sample(control, [0])[0]:
                    raise ValueError(f"{path.name} frame {row['Frame']} differs from a static light at x = {x}")
