"""Miso on the night train. Try --yawn 20 for a longer yawn at the same cut."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.edit import Composition, Shot
from nothing.exposure import Sheet

import _sleeper_cat as cat
import _sleeper_world as world


def acting(*, yawn=8):
    if type(yawn) is not int or not 1 <= yawn <= 24:
        raise ValueError("choose a yawn of 1 to 24 frames to leave room for the nod")
    # Trade time with the drooping eyelids so Miso lands on the same beat.
    return Sheet([
        ("watch", 16), ("lower", 2), ("blink", 3), ("lower", 1), ("gaze", 11),
        ("tired", 7), ("doze", 4), ("dip", 5), ("inhale", 4),
        ("part", 3), ("rise", 4), ("stretch", 4), ("yawn", yawn),
        ("sigh", 3), ("close", 3), ("pout", 3), ("droop", 25-yawn),
        ("lean", 3), ("fall", 2), ("land", 3), ("bounce", 3), ("sleep", 3),
        *([("breathe", 6), ("purr", 10), ("breathe", 6), ("sleep", 18)] * 2),
    ])


def ride(*, yawn=8):
    poses = acting(yawn=yawn)
    steam = Sheet((i % 18, 2) for i in range(poses.duration // 2))
    film = Composition(1920, 1080, fps=24)
    view = Shot("window", world.window(), frames=poses.duration)
    cats = {name: Shot(name, cat.cel(name), frames=poses.duration) for name in cat.POSES}
    wisps = [Shot(f"steam-{i}", world.steam(i), frames=2) for i in range(18)]

    for start, end, at, zoom in world.VIEWS:
        camera = dict(at=at, scale=(zoom, zoom))
        film.place(view, start=start, duration=end-start, source_start=start, **camera)
        for frame, length, name in poses.spans(start=start, end=end):
            film.place(cats[name], start=frame, duration=length, **camera)
        for frame, length, i in steam.spans(start=start, end=end):
            film.place(wisps[i], start=frame, duration=length, **camera)

    chalk = [Shot(f"z-{i}", world.snore(i), frames=3) for i in range(3)]
    world.drift(film, Sheet((cel, 3) for cel in chalk * 4))
    return film


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--yawn", type=int, default=8, help="frames from 1 to 24")
    parser.add_argument("--sound", action="store_true", help="add the train ambience")
    args = parser.parse_args()
    try:
        world.save(args.folder, ride(yawn=args.yawn), sound=args.sound)
    except (ValueError, FileExistsError) as error:
        parser.error(str(error))
