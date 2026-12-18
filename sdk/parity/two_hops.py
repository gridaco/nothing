"""Check two schedules of one action against independent ball positions."""

from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


WRITERS = ("Python", "TypeScript")
FRAMES = (6, 12, 14, 18, 20, 24)
TAKES = {"Original y": ("first.nothing", "1/2s", "1"), "Revised y": ("revised.nothing", "16f", "3/2")}
COLUMNS = ("Frame", *TAKES)


def check(folder, rows):
    entries = {}
    for column, (filename, begin, rate) in TAKES.items():
        path = folder / filename
        scene = ET.parse(path).getroot()
        ball = scene.find("group[@translate-x='80']")
        if scene.get("frame-rate") != "24" or ball is None or ball.get("translate-y") != "68":
            raise ValueError(f"{filename}: the ball must rest at (80, 68) on a 24 fps clock")
        track, = ball.findall("animate")
        if (track.attrib != {"attributeName": "translate-y", "action": "hop", "fill": "remove"}
                or [(k.get("frame"), k.get("value"), k.get("ease")) for k in track] != [
                    ("0", "68", "linear"), ("6", "20", "linear"), ("12", "68", None)]):
            raise ValueError(f"{filename}: preserve the shared 12-frame hop")
        action, = scene.findall("action")
        if action.attrib != {"id": "hop", "dur": "12f"}:
            raise ValueError(f"{filename}: expected one 12-frame action")
        first, second = action
        if first.tag != "play" or first.attrib != {"begin": "0f", "rate": "1", "fill": "remove"}:
            raise ValueError(f"{filename}: first play changed")
        if second.tag != "play" or second.attrib != {"begin": begin, "rate": rate, "fill": "remove"}:
            raise ValueError(f"{filename}: second play should start at {begin} with rate {rate}")

        start = int(begin[:-1]) if begin.endswith("f") else 24 * Fraction(begin[:-1])
        for row in rows:
            frame = row["Frame"]
            t = frame if frame < 12 else (frame - start) * Fraction(rate)
            y = 68 - 8 * max(0, min(t, 12 - t))
            if type(row[column]) is not int or y != row[column]:
                raise ValueError(f"{filename} frame {frame}: expected y = {row[column]}, got {y}")
        entries[column] = path
    return entries


def pictures(entries, rows, sample):
    # Remove every action and pose the ball directly at the reviewed heights.
    scene = ET.parse(entries["Original y"])
    scene.getroot().remove(scene.find("action"))
    ball = scene.find("group[@translate-x='80']")
    ball.remove(ball.find("animate"))
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "pose.nothing"
        poses = {}
        for y in {row[column] for row in rows for column in TAKES}:
            ball.set("translate-y", str(y))
            scene.write(path)
            poses[y], = sample(path, [0])
        if len(set(poses.values())) != len(poses):
            raise ValueError("the ball must visibly move between heights")
        for column, entry in entries.items():
            for row, actual in zip(rows, sample(entry, FRAMES, seek=6), strict=True):
                if actual != poses[row[column]]:
                    raise ValueError(f"{entry.name} frame {row['Frame']} differs from the ball at y = {row[column]}")
