"""The editor receives either ten stills or one movie. No Blender dependency."""

from fractions import Fraction

from nothing import Scene, Source
from nothing.paint import image
from nothing.timeline import Timeline


def two_cuts():
    film = Timeline(640, 360, fps=24)
    film.place("shot.nothing", start=0, duration=6)
    second = film.place("shot.nothing", start=6, duration=6, source_start=2)
    return film, second


def check_windows(film):
    # NCF can intentionally go transparent. This commission requires full coverage.
    for use in film.placements:
        end = use.source_start + use.duration
        if Fraction(end, film.fps) > Fraction(10, 30):
            first_gap = use.start + max(0, 8 - use.source_start)
            raise ValueError(
                f"{use.source}@{use.start} needs [{use.source_start},{end}), "
                f"take supplies [0,8), first uncovered film frame {first_gap}"
            )


def requests(film, frames):
    """Return all callback addresses in order, including repeated times."""
    calls = []

    def sample(at):
        calls.append(1001 + int(at * 30))

    take = Source(duration=Fraction(10, 30), fps=30, sample=sample)
    indices = []
    for frame in frames:
        (use,) = [u for u in film.placements if u.start <= frame < u.end]
        indices.append(int(use.source_time(frame).value * take.fps))
    take.request(frames=indices)
    return calls


def movie_shot():
    scene = Scene(640, 360, fps=30)
    scene.sequence("take.mp4", start=0, duration=10)
    return scene.freeze()


def numbered_shot():
    scene = Scene(640, 360, fps=30)
    for i in range(10):
        cell = scene.sequence(start=i, duration=1)
        cell.content.rect(at=(320, 180), width=640, height=360, fill=image(f"{1001 + i}.png"))
    return scene.freeze()
