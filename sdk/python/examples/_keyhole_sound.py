"""Six seconds of surf, breath and spray. Original effects made from noise, CC0."""

import math
import os
import random
import struct
import wave


RATE = 48_000
SAMPLES = 6 * RATE


def _wash(mix, rng, frame, rise, fall, gain, low, high):
    """Peak at a picture frame. Wrap the quiet ends across the loop seam."""
    peak = round(frame * RATE / 24)
    before, after = round(rise * RATE), round(fall * RATE)
    hp = 1 - math.exp(-math.tau * low / RATE)
    lp = 1 - math.exp(-math.tau * high / RATE)
    drift = first = second = 0.0
    for j in range(-before, after):
        x = rng.random() - 0.5
        drift += hp * (x - drift)
        first += lp * (x - drift - first)
        second += lp * (first - second)
        u = 1 + j / before if j < 0 else 1 - j / after
        mix[(peak + j) % SAMPLES] += gain * u * u * (3 - 2*u) * second


def record(path):
    """Write a loop of mono PCM16 to a path or binary stream."""
    mix = [0.0] * SAMPLES
    rng = random.Random(414)
    # Overlapping swells and a little surface foam.
    for frame, level in [(5, 0.8), (48, 1), (109, 0.92)]:
        _wash(mix, rng, frame, 2.4, 3.2, level, 58, 245)
        _wash(mix, rng, frame + 4, 1.1, 2.7, level * 0.18, 320, 1260)

    # The first dip, takeoff, landing and final return to the surface.
    for frame, power, spray in [(18, .61, 7), (34, .8, 12), (102, 1, 24), (125, .49, 8)]:
        _wash(mix, rng, frame, .12, .42, power * 2, 72, 430)
        _wash(mix, rng, frame + 1, .08, .51, power * .47, 540, 2300)
        for _ in range(spray):
            delay = rng.random() ** 2
            _wash(mix, rng, frame + 1 + 13*delay, .006, rng.uniform(.024, .095),
                  power * (.6 - .4*delay), 700, rng.uniform(1400, 3700))

    # The whale exhales, then bubbles trail the last splash.
    _wash(mix, rng, 58, .075, .31, 1.65, 93, 345)
    _wash(mix, rng, 60, .13, .57, .65, 390, 1580)
    for frame in (114, 115.2, 118.4, 122):
        _wash(mix, rng, frame, .014, .08, .83, 490, rng.uniform(850, 1630))

    scale = 11_000 / max(map(abs, mix))
    pcm = bytearray(SAMPLES * 2)
    for i, sample in enumerate(mix):
        struct.pack_into("<h", pcm, i * 2, round(sample * scale))
    with wave.open(os.fspath(path) if isinstance(path, os.PathLike) else path, "wb") as out:
        out.setparams((1, 2, RATE, SAMPLES, "NONE", "not compressed"))
        out.writeframes(pcm)
