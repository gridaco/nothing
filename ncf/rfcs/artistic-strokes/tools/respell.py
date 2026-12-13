#!/usr/bin/env python3
"""Write one brushed scene in each candidate spelling, and measure edits.

  spell <scene> <A|B|C>      Print the scene in a candidate spelling.
  edits <scene> --out DIR    Apply each study edit, write every result in
                             every spelling, and count the source tokens
                             each spelling had to touch.

The input uses spelling B, a `brush` child of `stroke`. Spelling A gives each
kind of brush its own stroke element. Spelling C puts the brush in attributes
of `stroke`. Standard library only.
"""

from __future__ import annotations

import argparse
import copy
import difflib
import os
import xml.etree.ElementTree as ET


def respell(root: ET.Element, spelling: str) -> ET.Element:
    root = copy.deepcopy(root)
    if spelling == "B":
        return root
    for shape in root.iter("shape"):
        for stroke in shape.findall("stroke"):
            brush = stroke.find("brush")
            if brush is None:
                continue
            stroke.remove(brush)
            tracks = brush.findall("animate")
            if spelling == "C":
                attributes = dict(stroke.attrib)
                attributes["brush-href"] = brush.get("href")
                for name in ("type", "spacing", "orient"):
                    if brush.get(name) is not None:
                        attributes[f"brush-{name}"] = brush.get(name)
                stroke.attrib.clear()
                stroke.attrib.update(attributes)
                for track in tracks:
                    track.set("attributeName", "brush-" + track.get("attributeName"))
                    stroke.insert(0, track)
            elif brush.get("type") == "stretch":
                stroke.tag = "art-stroke"
                attributes = {"href": brush.get("href"), "width": stroke.get("stroke-width")}
                stroke.attrib.clear()
                stroke.attrib.update(attributes)
                for track in stroke.findall("animate"):
                    if track.get("attributeName") == "stroke-width":
                        track.set("attributeName", "width")
            else:
                stroke.tag = "stamp-stroke"
                for name in ("spacing", "orient"):
                    if brush.get(name) is not None:
                        stroke.set(name, brush.get(name))
                for track in tracks:
                    stroke.insert(0, track)
                stroke.insert(len(tracks), ET.Element("tip", {"href": brush.get("href")}))
    return root


def text(root: ET.Element) -> str:
    root = copy.deepcopy(root)
    ET.indent(root, "  ")
    return ET.tostring(root, encoding="unicode") + "\n"


def tokens(root: ET.Element) -> list[str]:
    """One line per element and per attribute, in document order."""
    out = []
    for node in root.iter():
        out.append(f"<{node.tag}>")
        out += [f"  {name}={value}" for name, value in node.attrib.items()]
    return out


def touched(before: ET.Element, after: ET.Element) -> int:
    """Tokens removed plus tokens added. A changed value counts once."""
    removed = added = 0
    for line in difflib.ndiff(tokens(before), tokens(after)):
        removed += line.startswith("- ")
        added += line.startswith("+ ")
    return max(removed, added)


def the_stroke(root):
    return next(stroke for stroke in root.iter("stroke") if stroke.find("brush") is not None)


def edit_retime(root):
    key = the_stroke(root).findall("trim/animate/key")[-1]
    key.set("frame", str(int(key.get("frame")) * 3 // 5))


def edit_route(root):
    path = next(root.iter("path"))
    path.set("d", "M60 470 C150 250 240 120 420 96 C500 90 520 180 470 260")


def edit_widen(root):
    stroke = the_stroke(root)
    stroke.set("stroke-width", str(float(stroke.get("stroke-width")) * 1.25).rstrip("0").rstrip("."))


def edit_swell(root):
    stroke = the_stroke(root)
    width = float(stroke.get("stroke-width"))
    track = ET.Element("animate", {"attributeName": "stroke-width", "fill": "freeze"})
    ET.SubElement(track, "key", {"frame": "0", "value": f"{width * 0.5:g}", "ease": "linear"})
    ET.SubElement(track, "key", {"frame": "40", "value": f"{width:g}"})
    stroke.insert(0, track)


def edit_artwork(root):
    the_stroke(root).find("brush").set("href", "./assets/taper.svg")


def edit_plain(root):
    stroke = the_stroke(root)
    stroke.remove(stroke.find("brush"))
    stroke.set("stroke-width", "12")


def edit_scatter(root):
    stroke = the_stroke(root)
    brush = stroke.find("brush")
    brush.attrib.update({"type": "scatter", "href": "./assets/chevron.svg", "spacing": "56", "orient": "auto"})
    stroke.set("stroke-width", "40")


def edit_center_line(root):
    shape = next(shape for shape in root.iter("shape") if shape.find("stroke") is not None)
    line = ET.SubElement(shape, "stroke", {"stroke-width": "2"})
    ET.SubElement(ET.SubElement(line, "paint"), "solid", {"color": "#C8102EFF"})


def edit_second_tone(root):
    shape = next(shape for shape in root.iter("shape") if shape.find("stroke") is not None)
    second = copy.deepcopy(the_stroke(root))
    second.set("stroke-width", "60")
    second.find("paint/solid").set("color", "#C8102EFF")
    shape.append(second)


def edit_recolor(root):
    the_stroke(root).find("paint/solid").set("color", "#1B3A6BFF")


EDITS = {
    "retime": (edit_retime, "Finish the write-on sooner"),
    "route": (edit_route, "Send the mark along another route"),
    "widen": (edit_widen, "Make the mark a quarter wider"),
    "swell": (edit_swell, "Key the width from half to full"),
    "artwork": (edit_artwork, "Swap the artwork"),
    "plain": (edit_plain, "Take the brush off"),
    "scatter": (edit_scatter, "Scatter a tip in place of the stretched strip"),
    "center-line": (edit_center_line, "Add a plain line on the same guide"),
    "second-tone": (edit_second_tone, "Add a second brushed stroke in another color"),
    "recolor": (edit_recolor, "Change the ink"),
}


def run_spell(args):
    print(text(respell(ET.parse(args.scene).getroot(), args.spelling)), end="")


def run_edits(args):
    base = ET.parse(args.scene).getroot()
    os.makedirs(args.out, exist_ok=True)
    spelled = {s: respell(base, s) for s in "ABC"}
    for s, root in spelled.items():
        with open(f"{args.out}/base.{s}.nothing", "w", encoding="utf-8") as file:
            file.write(text(root))
    print("| Edit | A | B | C |")
    print("| --- | --- | --- | --- |")
    totals = {s: 0 for s in "ABC"}
    for name, (edit, label) in EDITS.items():
        edited = copy.deepcopy(base)
        edit(edited)
        row = []
        for s in "ABC":
            after = respell(edited, s)
            with open(f"{args.out}/{name}.{s}.nothing", "w", encoding="utf-8") as file:
                file.write(text(after))
            count = touched(spelled[s], after)
            totals[s] += count
            row.append(str(count))
        print(f"| {label} | " + " | ".join(row) + " |")
    print("| Total | " + " | ".join(str(totals[s]) for s in "ABC") + " |")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    s = commands.add_parser("spell")
    s.add_argument("scene")
    s.add_argument("spelling", choices=["A", "B", "C"])
    s.set_defaults(run=run_spell)
    e = commands.add_parser("edits")
    e.add_argument("scene")
    e.add_argument("--out", required=True)
    e.set_defaults(run=run_edits)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
