"""Table-tennis foley. Run python effects.py output.wav for a 12-second pass."""

import sys
import wave
from array import array
from math import cos, exp, pi, sin, sqrt, tanh, tau
from random import Random

RATE = 48_000
FRAME = RATE // 60


def render(path):
    rng = Random(1968)
    mix = [0.0] * (12 * RATE * 2)

    def place(frame, sound, level, left, right=None, peak=0.5):
        """Add a mono event, optionally moving across the stereo field."""
        right = left if right is None else right
        gain = level / max(map(abs, sound))
        offset = 2 * round(frame * FRAME)
        for i, sample in enumerate(sound):
            pan = left + (right - left) * max(0, min(1, .5 + 2 * (i / len(sound) - peak)))
            mix[offset + 2 * i] += sample * gain * sqrt((1 - pan) / 2)
            mix[offset + 2 * i + 1] += sample * gain * sqrt((1 + pan) / 2)

    def air(start, end, level, left, right, cutoff, peak=0.68, spin=False):
        """A gust of filtered turbulence with a soft leading and trailing edge."""
        n = round((end - start) * FRAME)
        for side in (-1, 1):
            a = b = low = 0.0
            gust = []
            for i in range(n):
                u = i / n
                distance = u / peak if u < peak else (1 - u) / (1 - peak)
                pressure = sin(pi / 2 * distance) ** 2
                if spin:
                    pressure *= 0.74 + 0.26 * cos(tau * (6.2 * u - 2 * u * u))
                # Turbulence brightens as the object approaches the listener.
                k = 1 - exp(-tau * cutoff * (0.25 + 0.75 * pressure) / RATE)
                a += k * (rng.uniform(-1, 1) - a)
                b += k * (a - b)
                low += 0.014 * (b - low)
                gust.append((b - low) * pressure)
            place(start, gust, level * 0.50, left + side * .16, right + side * .16, peak)

    def strike(frame, level, pan, paddle=False, smash=False):
        """A short compression click excites the plastic shell and the surface."""
        modes = [(4880, .004, .34), (2870, .009, .29), (1640, .014, .52)]
        modes += ([(835, .013, .81), (375, .014, .44)] if paddle else
                  [(1280, .017, .39), (705, .012, .19)])
        if smash:
            modes += [(210, .026, .85), (97, .036, 1.45)]
        modes = [(tau * freq * rng.uniform(.975, 1.025), decay, weight)
                 for freq, decay, weight in modes]
        hit = []
        noise = 0.0
        for i in range(round(RATE * (.24 if smash else .12))):
            t = i / RATE
            noise += .56 * (rng.uniform(-1, 1) - noise)
            click = noise * (1.4 * exp(-t / .0017) + (1.47 * exp(-t / .024) if smash else 0))
            body = sum(w * sin(f * t) * exp(-t / d) for f, d, w in modes)
            signal = (click + body) * (1 - exp(-t / .00014))
            hit.append(tanh(signal * .58) if smash else signal)
        place(frame, hit, level, pan)
        # Alternating wall reflections. Only the smash opens into a full gym.
        for delay, gain, direction in [(.017, .07, -.6), (.026, .05, .7)]:
            place(frame + delay * 60, hit, level * gain, direction)
        if smash:
            for delay, gain, direction in [(.067, .21, -.78), (.081, .14, .74),
                                           (.138, .054, -.41), (.163, .038, .52)]:
                place(frame + delay * 60, hit, level * gain, direction)

    # Three taps, launch, and a sliced serve.
    strike(16, .32, -.31)
    strike(55, .34, .24)
    strike(91, .36, .83)
    air(91, 120, .15, .78, -.64, 1850, .34)
    air(123, 158, .23, -.83, .74, 2450, .76)
    strike(158, .44, .54, paddle=True)

    # Drive, spin, and return.
    strike(209, .40, -.55, paddle=True)
    air(209, 234, .22, -.78, .82, 1750, .82)
    air(240, 320, .14, .54, -.39, 1030, .41, spin=True)
    air(355, 390, .23, -.71, .52, 1950, .63)

    # A falling rush stops dead at contact. The stack lifts in its wake.
    air(397, 421, .33, .29, 0, 620, .90)
    strike(421, 1, 0, paddle=True, smash=True)
    air(425, 460, .19, -.14, .22, 990, .32)

    # Paper flicks, then one tap and a quieter bounce.
    air(491, 511, .15, -.79, .46, 2700, .53)
    air(504, 529, .16, .78, -.69, 1380, .39)
    air(521, 545, .17, -.58, .67, 2080, .66)
    strike(565, .32, .22)
    strike(602, .17, -.12)

    # Leave headroom for the transient peaks after AAC encoding.
    scale = 23_000 / max(map(abs, mix))
    pcm = array('h', (round(x * scale) for x in mix))
    if sys.byteorder != 'little':
        pcm.byteswap()
    with wave.open(path, 'wb') as out:
        out.setparams((2, 2, RATE, 0, 'NONE', 'not compressed'))
        out.writeframes(pcm.tobytes())


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    render(sys.argv[1])
