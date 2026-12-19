"""Two six-second Station takes. Run with an installed libnothing trial."""

import argparse
from pathlib import Path

import captions
import edit
import nothing as n

NAVY, IVORY = "#102335FF", "#FFF4DCFF"
MINT, AMBER = "#83E7CCFF", "#FFBB55FF"
FONT = {"font": "Arial", "weight": 700}
WORDS = (
    captions.Word("a", "Next", 48, 56),
    captions.Word("b", " stop,", 56, 66),
    captions.Word("c", " East", 66, 78),
    captions.Word("d", " Harbor.", 84, 108),
)


def title(scene, name, entrance):
    """Two independently timed words, one centered line and one fixed exit."""
    if type(entrance) is not int or not 0 <= entrance <= 32:
        raise ValueError("the eight-frame entrance must fit before frame 40")

    heading = scene.group()
    line = heading.text("", at=(640, 184), size=82, anchor="middle", fill=IVORY, **FONT)

    def fade_in(copy, color, start):
        # Keep each word's RGB while its alpha rises. It always reserves space.
        clear = color[:7] + "00"
        word = line.span(copy, fill=clear)
        word.fill.linear([(start, clear), (start + 8, color)], fill="freeze")

    fade_in("EAST", IVORY, 0)
    fade_in(" " + name, MINT, entrance)
    heading.opacity.linear([(40, 1), (46, 0)], fill="freeze")


def draw_route(scene, end_x):
    """The ticket rides with the train. Only the map pushes in."""
    route = scene.group(at=(640, 400))
    route.rect(at=(0, 0), width=960, height=8, radius=4, fill=MINT)
    for x in range(-400, 401, 200):
        route.circle(at=(x, 0), r=16, fill=MINT)
        route.circle(at=(x, 0), r=10, fill=NAVY)

    train = route.group(at=(-400, 0))
    train.circle(at=(0, 0), r=24, fill=NAVY)
    train.circle(at=(0, 0), r=18, fill=AMBER)
    train.rect(at=(0, -62), width=78, height=50, radius=10, fill=AMBER)
    train.text("07", at=(0, -51), size=32, anchor="middle", fill=NAVY, **FONT)

    depart, arrive = 24, 96
    zoom = [(depart, 1), (arrive, 1.1)]
    route.scale_x.linear(zoom, fill="freeze")
    route.scale_y.linear(zoom, fill="freeze")
    return train.x.linear([(depart, -400), (arrive, end_x)], fill="freeze")


def station(*, name, entrance, end_x, break_before) -> n.Drawing:
    """Build an editable drawing. All times are local frames at 24 fps."""
    scene = n.Scene(1280, 720, fps=24, background=NAVY)
    title(scene, name, entrance)
    draw_route(scene, end_x)
    pages = captions.paginate(WORDS, break_before=[break_before])
    captions.draw(
        scene, pages, at=(640, 601), size=52, fill=IVORY, active_fill=AMBER, **FONT
    )
    return scene.freeze()


def program():
    a = station(name="HARBOR", entrance=8, end_x=400, break_before="d")
    b = station(name="QUAY", entrance=12, end_x=300, break_before="c")

    cut = edit.sequence(fps=24)
    cut.append(a, frames=144)
    cut.append(b, frames=144)
    return cut.files({a: "base/station.nothing", b: "revised/station.nothing"}), a, b


def write_review(root: Path) -> None:
    """Write a new project and independent controls for the handoff tests."""
    film, a, b = program()
    longer = station(name="WATERFRONT", entrance=8, end_x=400, break_before="d")
    root.mkdir(parents=True)

    def deliver(folder, files):
        for name, data in files.items():
            path = folder / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as file:
                file.write(data)

    deliver(root, film)
    for take, drawing in (("base", a), ("revised", b), ("longer", longer)):
        single = edit.sequence(fps=24)
        single.append(drawing, frames=144)
        files = single.files({drawing: "station.nothing"})
        if take != "longer":
            # The main film already delivered this exact drawing.
            del files["station.nothing"]
        deliver(root / take, files)

    for take, drawing in (("base", a), ("revised", b)):
        recut = edit.sequence(fps=24)
        recut.append(drawing, frames=72)
        recut.append(drawing, start=64, frames=48)
        deliver(root / take / "recut", recut.files({drawing: "station.nothing"}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("project", type=Path, help="a new directory")
    write_review(parser.parse_args().project)
