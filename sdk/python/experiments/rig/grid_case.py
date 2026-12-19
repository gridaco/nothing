"""Handoff fixture. The receiving process gets the edited scene, media and a selection."""

from fractions import Fraction
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from grid import Grid
from markup import Markup
from revision import Revision


def unique(root, query):
    nodes = root.findall(query)
    if len(nodes) != 1:
        raise ValueError(f"Review selection {query} with {len(nodes)} matches")
    return nodes[0]


def portrait(root):
    return {
        "ear": unique(root, ".//mesh[@href='art/ear-right.png']"),
        "fringe": unique(root, ".//warp/warp/mesh[@href='art/bangs.png']/../.."),
        "back": unique(root, ".//warp/mesh[@href='art/back-hair.png']/.."),
        "face": unique(root, ".//warp/mesh[@id='face']/.."),
    }


def paper(root):
    return {
        # Select the two base contours by the neighboring fill, independently
        # of which targets survive. The route carries a white under-stroke.
        "paper": unique(root, ".//shape/fill/paint/solid[@color='#FFF0CFFF']/../../../polygon"),
        "shadow": unique(root, ".//shape/fill/paint/solid[@color='#06192DDD']/../../../polygon"),
        "route": unique(root, ".//shape/stroke[@stroke-width='13']/../polyline"),
    }


SELECTION = {"arcade": (("turn", "pitch"), portrait), "map": (("fold-x", "fold-y"), paper)}
FIRST = {"arcade": ("face", 41, "529.0675,435.82"), "map": ("paper", 3, "389.75,35.5")}
SECOND = {"arcade": ("ear", 5, "56.6175,29.41"), "map": ("route", 5, "224.25,123")}
NOTE = "<!-- Keep this diagonal. Artist A · 오른쪽 -->"
GRIDS = Path(__file__).resolve().parents[4] / "ncf/rfcs/parameter-grids"


def receive(path, subject, step):
    before = Revision.read(path)
    grid = Grid(before.data, *SELECTION[subject])
    if step == "insert":
        data = grid.insert(.25)
    elif step == "move":
        data = grid.move(.25, 1/3)
    elif step == "noop":
        data = grid.move(1/3, 1/3)
    else:
        raise ValueError(step)
    plan = before.propose(data)
    plan.check()
    assert path.read_bytes() == before.data
    changed = plan.save()
    assert changed == (step != "noop")
    sys.stdout.buffer.write(plan.diff().encode())


def base(subject):
    # Only the sending artist knows the recipe.
    if str(GRIDS) not in sys.path:
        sys.path.append(str(GRIDS))
    import examples
    import table
    _, *args = next(examples.versions(subject))
    return table.encode(*args, "sdk").encode()


def hand_edit(data, subject):
    role, index, _ = FIRST[subject]
    xml = Markup(data)
    node = SELECTION[subject][1](xml.root)[role].find("morph-target[@morph='pose-right-up']")
    points = node.get("points").split()
    a, b = map(float, points[index].split(","))
    points[index] = f"{a+8},{b-8}"
    xml.set(node, "points", " ".join(points))
    xml.insert_before(node, [NOTE])
    lines = xml.result().decode().splitlines(keepends=True)
    controls = [i for i, line in enumerate(lines)
                if re.match(r'    <morph id="(index-|axis-|pose-)', line)]
    assert len(controls) == 17
    # No hidden ID convention or document order survives. Reverse one pair too.
    names = {lines[i].split('"')[1]: f"artist-{j}" for j, i in enumerate(controls)}
    for i, updated in zip(controls, [lines[i] for i in reversed(controls)]):
        lines[i] = updated
    source = "".join(lines).replace("axis-left axis-down", "axis-down axis-left")
    return re.sub("|".join(names), lambda m: names[m[0]], source).encode()


def coords(target):
    return tuple(map(Fraction, target.get("points").replace(",", " ").split()))


def check_column(subject, hand, inserted):
    left, right = [Grid(data, *SELECTION[subject]) for data in (hand, inserted)]
    assert left.x.stops == (-1, 0, 1) and right.x.stops == (-1, 0, .25, 1)
    assert NOTE.encode() in inserted
    checked = 0
    for part, old in left.parts.items():
        new = right.parts[part]
        for (i, j), node in old.items():
            assert new[i + (i >= 2), j].attrib == node.attrib
        for j in range(3):
            a, b = coords(old[1, j]), coords(old[2, j])
            want = tuple((3*p+q)/4 for p, q in zip(a, b, strict=True))
            assert coords(new[2, j]) == want
            checked += len(want) // 2
    role, index, pair = FIRST[subject]
    point = coords(right.parts[role][2, 2])[2*index:2*index+2]
    assert point == tuple(map(Fraction, pair.split(",")))
    return checked


def correct(subject, data):
    role, point, pair = SECOND[subject]
    grid = Grid(data, *SELECTION[subject])
    target = grid.parts[role][2, 2]
    points = target.get("points").split()
    x, y = map(Fraction, points[point].split(","))
    dx, dy = (-8, -8) if subject == "arcade" else (12, -12)
    assert (x+dx, y+dy) == tuple(map(Fraction, pair.split(",")))
    points[point] = pair
    grid.xml.set(target, "points", " ".join(points))
    grid.xml.insert_before(target, ["<!-- Artist B: keep the upper correction -->"])
    return grid.xml.result()


def handoff(folder, subject):
    initial = base(subject)
    import arcade
    import reopen
    folder.mkdir()
    if subject == "arcade":
        shutil.copytree(arcade.RIG / "art", folder / "art")
    hand = hand_edit(initial, subject)
    (folder / "sdk-base.nothing").write_bytes(initial)
    (folder / "received.nothing").write_bytes(hand)
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "take.nothing"
        if subject == "arcade":
            shutil.copytree(folder / "art", path.parent / "art")
        path.write_bytes(hand)

        def fresh(step):
            return subprocess.check_output([sys.executable, "-B", __file__, path, subject, step])

        (folder / "insert.diff").write_bytes(fresh("insert"))
        inserted = path.read_bytes()
        (folder / "inserted.nothing").write_bytes(inserted)
        checked = check_column(subject, hand, inserted)
        corrected = correct(subject, inserted)
        path.write_bytes(corrected)
        (folder / "corrected.nothing").write_bytes(corrected)
        (folder / "move.diff").write_bytes(fresh("move"))
        moved = path.read_bytes()
        (folder / "moved.nothing").write_bytes(moved)
        assert moved != corrected and corrected.count(b'weight-at="-1 0 0.25 1"') == 1
        assert moved == corrected.replace(b'weight-at="-1 0 0.25 1"',
                                          f'weight-at="-1 0 {1/3} 1"'.encode())
        # The original RFC reader independently recognizes and moves the new cells.
        report, _ = reopen.recover(moved, SELECTION[subject][0][0])
        assert moved == reopen.move(corrected, SELECTION[subject][0][0], .25, 1/3)
        revised = Grid(moved, *SELECTION[subject])
        role, index, pair = SECOND[subject]
        upper = revised.parts[role][revised.x.stops.index(1/3), revised.y.stops.index(1)]
        assert coords(upper)[2*index:2*index+2] == tuple(map(Fraction, pair.split(",")))
        inode = path.stat().st_ino
        assert not fresh("noop") and path.read_bytes() == moved and path.stat().st_ino == inode
    return {"owners": len(report["owners"]), "new_drawings": len(report["owners"]) * 3,
            "new_point_pairs": checked, "inserted_point": FIRST[subject][-1],
            "corrected_point": SECOND[subject][-1], "changed_numbers_on_move": 1}


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O")
    receive(Path(sys.argv[1]), *sys.argv[2:])
