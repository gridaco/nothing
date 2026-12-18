"""Eight seconds of night train interior ambience, synthesized from noise."""

import math
import os
import random
import struct
import wave


RATE = 48_000
FRAMES = 8 * RATE


def _noise(rng, low, high):
    """Remove the slow drift, then soften the top end with two low passes."""
    hp = 1 - math.exp(-math.tau * low / RATE)
    lp = 1 - math.exp(-math.tau * high / RATE)
    drift = first = second = 0.0
    while True:
        x = rng.random() - 0.5
        drift += hp * (x - drift)
        first += lp * (x - drift - first)
        second += lp * (first - second)
        yield second


def _joints(rng):
    envelope = [0.0] * FRAMES
    time = 0.51
    while time < FRAMES / RATE:
        weight = rng.uniform(0.64, 1.0)
        for delay in (0, rng.uniform(0.145, 0.17)):
            start = round((time + delay) * RATE)
            for i in range(start, min(start + RATE // 2, FRAMES)):
                age = (i - start) / RATE
                attack = 1 - math.exp(-age / 0.009)
                envelope[i] += weight * attack * math.exp(-age / 0.069)
            weight *= rng.uniform(0.64, 0.9)
        time += rng.uniform(0.91, 1.08)
    return envelope


def record(path):
    """Write a deterministic mono PCM16 WAV to a filename or binary stream."""
    rng = random.Random(137)
    floor = _noise(rng, 38, 140)
    carriage = _noise(rng, 120, 530)
    air = _noise(rng, 490, 2850)
    wheels = _noise(rng, 62, 255)
    rail = _noise(rng, 320, 1440)
    pcm = bytearray(2 * FRAMES)
    for i, joint in enumerate(_joints(rng)):
        t = i / RATE
        rush = math.exp(-((t - 1.92) / 0.67) ** 2)
        rush += 0.75 * math.exp(-((t - 5.84) / 0.94) ** 2)
        sound = (1 + 0.16 * rush) * next(floor)
        sound += (0.27 + 0.18 * rush) * next(carriage)
        sound += (0.05 + 0.08 * rush) * next(air)
        sound += joint * (1.25 * next(wheels) + 0.32 * next(rail))
        edge = min(1.0, t / 0.16, (FRAMES - 1 - i) / (0.36 * RATE))
        fade = edge * edge * (3 - 2 * edge)
        struct.pack_into("<h", pcm, 2 * i, round(100_000 * fade * sound))
    with wave.open(os.fspath(path) if isinstance(path, os.PathLike) else path, "wb") as out:
        out.setparams((1, 2, RATE, FRAMES, "NONE", "not compressed"))
        out.writeframes(pcm)
