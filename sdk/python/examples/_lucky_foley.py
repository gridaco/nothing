"""Soft paws, paper rustle and a confetti pop. Original noise effects, CC0."""

from random import Random
from struct import pack
import wave


def record(path, *, together=False):
    """Write seven seconds of mono foley for the 24 fps animation."""
    mix = [0.0] * (7 * 48000)

    def puff(frame, seconds, gain, color, peak=.02):
        # A pair of low-pass filters softens the noise. Remove the slow rumble.
        start = round(2000 * frame)
        count = round(48000 * seconds)
        a = b = slow = 0.0
        for i in range(count):
            t = i / count
            body = t / peak if t < peak else ((1 - t) / (1 - peak)) ** 2
            k = color * (1 - .65 * t)
            a += k * (rng.uniform(-1, 1) - a)
            b += k * (a - b)
            slow += k * .25 * (b - slow)
            mix[start + i] += (b - slow) * body * gain / color ** .5

    def lift(frame, gain):
        puff(frame, .31, gain, .20, .56)
        puff(frame + 2.8, .14, .33 * gain, .57, .48)

    def pat(frame, gain):
        # Paw pad against wood and a smaller tap as the toes settle.
        puff(frame, .16, gain, .041)
        puff(frame, .054, .64 * gain, .23)
        puff(frame + .87, .052, .32 * gain, .12)

    rng = Random(33)
    lift(5, .49)
    puff(18, .80, .25, .08, .50)
    pat(23, .82)

    # Compress a shared landing into a handful of overlapping contacts.
    rng = Random(41)
    for i in range(5 if together else 15):
        cue = 40 + (0 if together else 2 * i) + rng.uniform(0, .55)
        lift(cue, rng.uniform(.10, .23))
        pat(cue + 23, rng.uniform(.22, .41))

    rng = Random(109)
    lift(101, .55)
    puff(109, .22, 1, .065)
    puff(109, .33, .46, .49)
    for _ in range(42):
        puff(109 + 19 * rng.random() ** 2, rng.uniform(.011, .045),
             rng.uniform(.05, .24), rng.uniform(.38, .92), .10)
    for _ in range(6):
        pat(128 + rng.uniform(-.8, .8), .45)
    puff(139, 1.02, .18, .09, .45)

    gain = 22500 / max(map(abs, mix))
    with wave.open(str(path), "wb") as out:
        out.setparams((1, 2, 48000, 0, "NONE", "not compressed"))
        out.writeframes(pack(f"<{len(mix)}h", *(round(gain * s) for s in mix)))
