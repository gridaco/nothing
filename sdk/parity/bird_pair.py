"""Check the untouched bird and the follower against their source and independent poses."""

from fractions import Fraction
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


WRITERS = ("Python", "TypeScript")
FRAMES = (8, 14, 18, 28, 34, 38)
COLUMNS = ("Frame", "Left rise", "Right rise", "Right eye")
ART = Path(__file__).resolve().parents[2] / "ncf/docs/media/bird-pair/bird-hop.nothing"


def rise(frame):
    # The source rises 56 pixels over eight frames, then repeats at double speed.
    t = frame if frame < 24 else 2 * (frame - 24)
    return 7 * max(0, min(t, 16 - t))


def check(folder, rows):
    entries = {key: folder / filename for key, filename in (
        ("source", ART.name), ("original", "first.nothing"), ("directed", "revised.nothing"),
    )}
    if entries["source"].read_bytes() != ART.read_bytes():
        raise ValueError("preserve the received bird-hop.nothing bytes")
    for name in ("original", "directed"):
        stage = ET.parse(entries[name]).getroot()
        left, right = stage
        source = {"begin": "0f", "dur": "48f", "source-start": "0s", "href": ART.name}
        if (stage.attrib != {"width": "416", "height": "216", "frame-rate": "24"}
                or left.tag != "sequence" or left.attrib != source or len(left)
                or right.tag != "sequence" or right.attrib != source | {"translate-x": "208", "translate-y": "0"}):
            raise ValueError(f"{name}: preserve both links and leave the left bird untouched")
        if name == "original":
            if len(right):
                raise ValueError("both birds must follow the source in the original cut")
            continue
        cue, = right
        if cue.tag != "performance":
            raise ValueError("expected a performance on the right bird")
        inputs = dict(item.split("=") for item in cue.attrib["inputs"].split())
        keys = [pair.split("@") for pair in inputs.pop("blink").split(",")]
        if (inputs != {"hop.delay": "6f"} or
                [(Fraction(value), at) for value, at in keys] != [(0, "10f"), (1, "14f"), (0, "18f")]):
            raise ValueError("delay only the follower by six frames and blink at frame 14")
    for row in rows:
        frame = row["Frame"]
        actual = (rise(frame), rise(frame - 6), "Closed" if frame == 14 else "Open")
        if tuple(row[key] for key in COLUMNS[1:]) != actual:
            raise ValueError(f"frame {frame}: expected left rise, right rise and eye {actual}")
    return entries


def pictures(entries, rows, sample):
    # Set the right bird's pose directly, without a performance or delay.
    with TemporaryDirectory() as tmp:
        parent = Path(tmp) / "pair.nothing"
        left = Path(tmp) / ART.name
        left.write_bytes(ART.read_bytes())
        stage = ET.parse(entries["original"])
        stage.getroot()[1].set("href", "posed.nothing")
        stage.write(parent)
        pose = ET.parse(ART)
        pose.getroot().remove(pose.find("action"))
        body = pose.find("group")
        wing = body.find("group[@pivot-x='99']")
        body.remove(body.find("animate"))
        wing.remove(wing.find("animate"))
        for name in ("original", "directed"):
            for row, actual in zip(rows, sample(entries[name], FRAMES, seek=14), strict=True):
                height = row["Left rise" if name == "original" else "Right rise"]
                body.set("translate-y", str(-height))
                wing.set("rotate", str(68 * height / 56))
                closed = name == "directed" and row["Right eye"] == "Closed"
                body.find("morph").set("weight", "1" if closed else "0")
                pose.write(parent.with_name("posed.nothing"))
                if actual != sample(parent, [row["Frame"]])[0]:
                    raise ValueError(f"{name} frame {row['Frame']}: follower differs from the direct pose")
