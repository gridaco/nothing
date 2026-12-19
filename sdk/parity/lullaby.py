"""Verify the scatter brush, its SVG dependency and the common trim clock."""

from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


WRITERS = ("Python",)
FRAMES = (0, 48, 95)
COLUMNS = ("Frame", "Arc revealed (%)", "First spacing", "Dense spacing")


def check(folder: Path, rows):
    entries = {"First": folder / "first", "Dense": folder / "dense"}
    protected = []
    for take, entry in entries.items():
        scene = ET.parse(entry / "main.nothing")
        stroke, = scene.findall("shape/stroke[brush]")
        brush, = stroke.findall("brush")
        if (brush.get("href"), brush.get("type"), brush.get("seed")) != ("spark.svg", "scatter", "7"):
            raise ValueError(f"{take}: keep the same scatter tip and seed")
        keys = stroke.findall("trim/animate[@attributeName='end'][@fill='freeze']/key")
        if [(k.get("frame"), k.get("value"), k.get("ease")) for k in keys] != [
            ("6", "0", "linear"), ("90", "1", None)
        ]:
            raise ValueError(f"{take}: expected the reveal from frame 6 to 90")
        spacing = float(brush.attrib.pop("spacing"))
        for row in rows:
            frame = row["Frame"]
            reveal = 100 * min(84, max(0, frame - 6)) / 84
            if row[f"{take} spacing"] != spacing or row["Arc revealed (%)"] != reveal:
                raise ValueError(f"{take} frame {frame}: expected spacing {spacing} with {reveal}% revealed")
        protected.append((ET.tostring(scene.getroot()), (entry / "spark.svg").read_bytes(),
                          (entry / "composition.timeline").read_bytes()))
    if protected[0] != protected[1] or rows[0]["First spacing"] != 2 * rows[0]["Dense spacing"]:
        raise ValueError("only the brush spacing should change, by half")
    return entries


def pictures(entries, rows, sample):
    first, dense = [sample(entry, FRAMES, seek=48) for entry in entries.values()]
    if first[0] != dense[0] or first[1] == dense[1] or first[2] == dense[2]:
        raise ValueError("only the frames with visible stars should differ")
    # Set the trim directly, independent of its keys. Keep the SVG beside the control.
    with TemporaryDirectory() as tmp:
        control = Path(tmp) / "sky.nothing"
        control.with_name("spark.svg").write_bytes((entries["First"] / "spark.svg").read_bytes())
        scene = ET.parse(entries["First"] / "main.nothing")
        stroke, = scene.findall("shape/stroke[brush]")
        trim = stroke.find("trim")
        trim.remove(trim.find("animate"))
        stroke.find("brush").set("spacing", str(rows[0]["Dense spacing"]))
        for row, picture in zip(rows, dense, strict=True):
            trim.set("end", str(row["Arc revealed (%)"] / 100))
            scene.write(control)
            if sample(control, [0])[0] != picture:
                raise ValueError(f"frame {row['Frame']}: dense sky differs from the static trim")
