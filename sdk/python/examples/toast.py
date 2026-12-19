"""Perfect toast. Change the pop, the rattle or the pause in scene frames."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.timing import beat, parallel, sequence, wait

import _toast_art as art

EXIT = 60


def timing(pop=12, rattle=6, pause=0):
    jump = parallel(beat("rise", 12), beat("rattle", rattle))
    return sequence(jump, wait(pause), beat("title", 8), wait(4)).at(pop, by=EXIT)


def opening(times):
    scene = n.Scene(1280, 720, fps=24, background=art.CREAM)
    art.breakfast(scene, times["rise"], times["rattle"])

    # The entrance follows the action. The exit belongs to the edit.
    start, full = times["title"]
    exit_group = scene.group()
    exit_group.opacity.linear([(EXIT, 1), (EXIT + 8, 0)], fill="freeze")
    title = exit_group.group(opacity=0)
    title.opacity.linear([(start, 0), (full, 1)], fill="freeze")
    art.headline(title, "Perfect.")
    return scene.freeze()


def write_film(folder: Path, *, pop=12, rattle=6, pause=0):
    times = timing(pop, rattle, pause)
    first = opening(times)
    second = art.burnt()
    folder.mkdir(parents=True)
    (folder / "pop.nothing").write_bytes(first.ncf())
    (folder / "burnt.nothing").write_bytes(second.ncf())
    (folder / "composition.timeline").write_text(
        "#timeline 0.9\n"
        "composition fps 24/1 size 1280x720\n"
        "[0,72) V1 pop.nothing\n"
        "[72,96) V1 burnt.nothing\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pop", type=int, default=12)
    parser.add_argument("--rattle", type=int, default=6)
    parser.add_argument("--pause", type=int, default=0)
    try:
        write_film(**vars(parser.parse_args()))
    except (ValueError, FileExistsError) as error:
        parser.error(str(error))
