"""Reproduce a second author's point edits, then move a column in a new process."""

from difflib import unified_diff
import json
from pathlib import Path
import re
from subprocess import run
import sys

from examples import INPUTS, KINDS, generate, save
from reopen import patch, recover
from table import decode

HERE = Path(__file__).resolve().parent

# Verbatim edits made by an independent agent given only sdk-ear.nothing and art.
# Apply each change to the matching drawing in all three representations.
GUEST = {
    "arcade": ("490.2475,321.2", "490.2475,331.2", "Lowered the center of the fringe by 10 units."),
    "map": ("395.75,56.5", "405.75,56.5", "Moved the upper-right shadow corner 10 units right."),
}


def second_artist(subject, source):
    before, after, note = GUEST[subject]
    line, = (line for line in source.splitlines()
             if ('morph="pose-extra-up"' in line or 'column="extra" row="up"' in line)
             and before in line.split())
    indent = line[:len(line)-len(line.lstrip())]
    return source.replace(line, f"{indent}<!-- {note} -->\n" + line.replace(before, after))


def fresh(path, axis, target, *args):
    result = run([sys.executable, "-B", HERE/"reopen.py", path, axis, "--out", target, *args],
                 check=True, capture_output=True, text=True)
    return json.loads(result.stdout)


def handoff(folder, subject, axis, kind):
    ext = "xml" if kind == "table" else "nothing"
    def read(stage):
        return (folder/f"{kind}-{stage}.{ext}").read_text()
    hand = second_artist(subject, read("ear"))
    if kind == "sdk" and (folder/"guest.nothing").exists():
        assert (folder/"guest.nothing").read_bytes() == hand.encode()
    save(folder, kind, "hand", hand)
    path = folder/f"{kind}-hand.{ext}"
    if kind == "table":
        decode(hand)
        # The direct syntax stores a single attribute for each axis.
        data = hand.encode()
        moved = patch(data, [data.index(b"<morph-grid ")], b"x-at", .25, 1/3)
        save(folder, kind, "moved", moved.decode())
    else:
        noop = folder/f"{kind}-noop.nothing"
        report = fresh(path, axis, noop)
        assert noop.read_bytes() == path.read_bytes()
        assert len(report["owners"]) == (4 if subject == "arcade" else 3)
        assert all(o["cells"] == 12 for o in report["owners"])
        (folder/f"{kind}-owners.json").write_text(json.dumps(report, indent=2) + "\n")
        fresh(path, axis, folder/f"{kind}-moved.nothing", "--move", ".25", str(1/3))

    result = {}
    for start, end in [("base", "corner"), ("base", "neutral"), ("base", "inserted"),
                       ("inserted", "ear"), ("ear", "hand"), ("hand", "moved")]:
        before, after = read(start), read(end)
        lines = list(unified_diff(before.splitlines(True), after.splitlines(True), start, end, n=0))
        (folder/f"{kind}-{start}-{end}.diff").write_text("".join(lines))
        def is_drawing(s):
            return "<grid-target " in s or "<morph-target " in s
        def count(sign, drawing):
            return sum(line.startswith(sign) and is_drawing(line) == drawing
                       for line in lines[2:] if "<!--" not in line)
        result[end] = dict(added_or_changed_wiring=count("+", False),
                           replaced_wiring=count("-", False), written_drawings=count("+", True),
                           replaced_drawings=count("-", True), bytes=len(after.encode()))
    assert result["moved"]["written_drawings"] == 0
    assert result["moved"]["added_or_changed_wiring"] == (3 if kind == "ordinary" else 1)
    assert result["inserted"]["written_drawings"] == (12 if subject == "arcade" else 9)
    assert result["inserted"]["replaced_drawings"] == 0
    for stage in ("corner", "neutral", "ear", "hand"):
        assert result[stage]["written_drawings"] == result[stage]["replaced_drawings"] == 1
    assert read("moved").replace(str(1/3), "0.25") == hand
    result["base"] = dict(bytes=len(read("base").encode()))
    return result


def negative_controls(folder, axis):
    """An unrelated product is legal. An incomplete table must not be auto-repaired."""
    source = (folder/"sdk-hand.nothing").read_text()
    table = (folder/"table-hand.xml").read_text()
    output = {}
    def refuse(name, read, source):
        try:
            read(source)
        except ValueError as error:
            output[name] = str(error)
        else:
            raise AssertionError(name)
    def inspect(src):
        return recover(src.encode(), axis)[0]

    line = next(line for line in source.splitlines() if 'morph="pose-extra-up"' in line)
    entry = next(line for line in table.splitlines() if 'column="extra" row="up"' in line)
    for name, fn, document, item in (("sdk", inspect, source, line), ("table", decode, table, entry)):
        refuse(name+"-missing", fn, document.replace(item, "", 1))
        refuse(name+"-duplicate", fn, document.replace(item, item+"\n"+item, 1))
        short = re.sub('points="[^"]+"', 'points="5,6"', item)
        refuse(name+"-count", fn, document.replace(item, short, 1))
    refuse("table-unknown", decode, table.replace('row="up"', 'row="north"', 1))
    refuse("table-unsorted", decode, table.replace('-1 0 0.25 1', '-1 0 0 1', 1))
    # Move the remap and the hats in source order, and rename every helper.
    helpers = re.findall(r'<morph id="((?:index|axis|pose)-[^"]+)">', source)
    anonymous = source
    for i, name in enumerate(sorted(helpers, key=len, reverse=True)):
        anonymous = anonymous.replace(name, f"aux{i}")
    lines = anonymous.splitlines(True)
    indices = [i for i, line in enumerate(lines) if '<morph id="aux' in line]
    lines[indices[0]:indices[-1]+1] = [lines[i] for i in reversed(indices)]
    alternate = "".join(lines)
    assert inspect(alternate)["axes"] == inspect(source)["axes"]
    other = INPUTS[folder.name][1]
    # A spare corrective built from two other drives of the same inputs.
    unrelated = (f'<morph id="shade-x"><drive morph="{axis}" weight-at="-1 1" weight="0.1 0.9"/></morph>\n'
                 f'    <morph id="shade-y"><drive morph="{other}" weight-at="-1 1" weight="0.9 0.1"/></morph>\n'
                 '    <morph id="accent"><combine by="product" morphs="shade-x shade-y"/></morph>')
    alt = alternate.replace('<morph id="aux', unrelated+'\n    <morph id="aux', 1)
    memo = """xmlns:h="urn:test" h:memo="Try weight-at='0.25' first > later" """
    alt = alt.replace(f'<drive morph="{axis}" weight-at="-1 0 0.25 1"',
                      f'<drive {memo}morph="{axis}" weight-at="-1 0 0.25 1"')
    assert memo in alt
    assert inspect(alt)["axes"] == inspect(source)["axes"]
    renamed = folder/"reordered.nothing"
    renamed.write_text(alt)
    out = folder/"reordered-moved.nothing"
    fresh(renamed, axis, out, "--move", ".25", str(1/3))
    # A rejected edit cannot create even an empty destination.
    refused = folder/"invalid-move.nothing"
    result = run([sys.executable, "-B", HERE/"reopen.py", renamed, axis,
                  "--out", refused, "--move", ".25", "1"], capture_output=True)
    assert result.returncode and b"neighbors" in result.stderr and not refused.exists()
    assert out.read_text() == alt.replace('weight-at="-1 0 0.25 1"', f'weight-at="-1 0 {1/3} 1"')
    ordinary = (folder/"ordinary-hand.nothing").read_text()
    refuse("ordinary-unrelated", inspect,
           ordinary.replace('<morph id="axis-left"', unrelated+'\n    <morph id="axis-left"', 1))
    # Extra dependency on one of the generated products must not be silently retimed.
    shared = f'<morph id="accent"><combine by="product" morphs="pose-extra-up {other}"/></morph>'
    refuse("sdk-shared", inspect, source.replace('<morph id="index-x"', shared+'\n    <morph id="index-x"'))
    return output


def run_edits(out):
    report = {}
    for subject, (axis, _) in INPUTS.items():
        folder = out / subject
        row = report[subject] = {kind: handoff(folder, subject, axis, kind) for kind in KINDS}
        for stage in ("base", "corner", "neutral", "inserted", "ear", "hand", "moved"):
            a = (folder/f"ordinary-{stage}.nothing").read_bytes()
            assert a == (folder/f"table-{stage}.nothing").read_bytes()
        row["controls"] = negative_controls(folder, axis)
        print(subject, {k: (row[k]["base"]["bytes"], row[k]["moved"]["added_or_changed_wiring"])
                        for k in KINDS})
    (out/"handoff.json").write_text(json.dumps(report, indent=2)+"\n")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    generate(folder)
    run_edits(folder)
