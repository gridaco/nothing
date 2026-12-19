"""Open Me! Insert a foil heart without rethrowing any of the paper."""

from argparse import ArgumentParser
from math import cos, exp, sin
from pathlib import Path
from random import Random
from typing import NamedTuple

import nothing as n
from nothing.animation import seconds
from nothing.timeline import Timeline

import _surprise_art as art

PAPER = tuple(range(1, 57))
HEART = 0


class Flight(NamedTuple):
    start: int
    reach: float
    height: float
    rise: int
    phase: float

    def position(self, age):
        """Launch, lose sideways speed, then flutter down. Age is in frames."""
        t = age / self.rise
        drift = 1 - exp(-1.6*t)
        x = 480 + self.reach * (0.24 + drift) + 13*drift*sin(age*.24 + self.phase)
        y = 354 - self.height * (1 - (1-t)**2)
        return round(x, 2), round(y, 2)


def throw(rng):
    reach = rng.choice((-1, 1)) * rng.uniform(125, 357)
    height = rng.uniform(158, 301)
    rise = rng.randint(17, 28)
    return Flight(rng.randint(24, 30), reach, height, rise, rng.random()*6.28)


def flights(pieces=PAPER, seed=55, *, shared=False):
    """Try the shared stream as a control. Ticket numbers stay with the paper."""
    stream = Random(seed)
    plans = {}
    for ticket in pieces:
        if type(ticket) is not int or ticket < 0 or ticket in plans:
            raise ValueError(f"expected a unique nonnegative paper number, got {ticket!r}")
        plans[ticket] = throw(stream if shared else Random(f"{seed}/{ticket}"))
    return plans


def burst(scene, plans):
    # Paint order is a separate choice. Only sort after assigning the flights.
    for ticket in sorted(plans, key=lambda i: (i == HEART, i)):
        plan = plans[ticket]
        piece = scene.group(name=f"paper-{ticket}", opacity=0)
        life = 2*plan.rise + 6
        start = plan.start
        ages = range(0, life+1, 2)
        xy = [plan.position(t) for t in ages]
        for axis, coords in zip((piece.x, piece.y), zip(*xy)):
            axis.linear([(start+t, v) for t, v in zip(ages, coords)], fill="freeze")
        piece.opacity.linear([(start, 0), (start+2, 1), (start+life-8, 1),
                              (start+life, 0)], fill="freeze")
        if ticket == HEART:
            art.heart(piece)
            piece.rotation.linear([(start+t, 21*sin(t*.16)) for t in ages], fill="freeze")
        else:
            art.scrap(piece, ticket)
            turn = 11 if plan.reach > 0 else -11
            piece.rotation.linear([(start, ticket*37), (start+life, ticket*37 + turn*life)],
                                  fill="freeze")
            piece.scale_x.linear([(start+t, .14 + .86*abs(cos(t*.18 + plan.phase)))
                                  for t in ages], fill="freeze")


def film(plans, *, sound=False):
    """Give the illustrator resolved flights. These can also come from a saved take."""
    scene = n.Scene(960, 540, fps=24)
    art.stage(scene)
    burst(scene, plans)
    art.present(scene)
    film = Timeline(960, 540, fps=24, name="Open Me!")
    film.place("puppy.nothing", start=0, duration=96)
    film.marker("open", at=24, label="Off with the lid")
    film.marker("pop", at=48, label="Check the confetti")
    film.marker("wave", at=68, label="A paw says hello")
    cover = n.Scene(960, 540, fps=24)
    cover.sequence("puppy.nothing", start=0, duration=1, source_start=seconds(2))
    if sound:
        film.place("paper.wav", track="A1", start=0, duration=96)
    files = film.files(drawings={"puppy.nothing": scene.freeze(), "thumbnail.nothing": cover.freeze()})
    if sound:
        from _surprise_foley import paper_sounds
        files["paper.wav"] = paper_sounds()
    return files


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--heart", action="store_true", help="Insert one new ticket at the front")
    parser.add_argument("--reverse", action="store_true", help="Reverse the incoming list")
    parser.add_argument("--shared", action="store_true", help="Draw in sequence to see what moves")
    parser.add_argument("--seed", type=int, default=55, help="Choose a different throw")
    parser.add_argument("--sound", action="store_true", help="Add original wrapping paper effects")
    args = parser.parse_args()
    tickets = (HEART, *PAPER) if args.heart else PAPER
    plans = flights(tickets[::-1] if args.reverse else tickets, seed=args.seed, shared=args.shared)
    files = film(plans, sound=args.sound)
    args.folder.mkdir(parents=True)
    for name, data in files.items():
        (args.folder / name).write_bytes(data)
