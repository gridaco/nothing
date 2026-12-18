"""Read a ten-picture take on a different clock. The producer owns its bytes."""

from fractions import Fraction
from pathlib import Path

import nothing as n


def open_take(folder: Path) -> n.Source[bytes]:
    # Capture every numbered input before replacing a previously accepted take.
    pictures = tuple((folder / f"{i}.png").read_bytes() for i in range(1001, 1011))

    def sample(t: Fraction) -> bytes:
        return pictures[int(t * 30)]

    return n.Source(duration=Fraction(10, 30), fps=30, sample=sample)


def two_cuts(take: n.Source[bytes]) -> n.Source[bytes]:
    def sample(t: Fraction) -> bytes:
        # Film [0, 6) uses source time zero. [6, 12) starts two film frames in.
        local = t if t < Fraction(6, 24) else t - Fraction(6, 24) + Fraction(2, 24)
        (picture,) = take.request(frames=[int(local * 30)])
        return picture

    return n.Source(duration=Fraction(12, 24), fps=24, sample=sample)
