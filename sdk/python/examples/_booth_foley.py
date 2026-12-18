"""Optional camera shutter, paper and tape effects for Miso. No recordings."""

from math import exp
from random import Random
from struct import pack
import wave


def record(path, *, shutter, frames):
    rng = Random(24)
    rate = 48000
    mix = [0.0] * (frames * rate // 24)

    def noise(frame, seconds, level, smoothing, *, attack=0.001):
        start = round(frame * rate / 24)
        low = 0
        sound = []
        for i in range(round(rate * seconds)):
            low += smoothing * (rng.uniform(-1, 1) - low)
            t = i / rate
            envelope = min(t / attack, 1) * exp(-5 * max(t-attack, 0) / (seconds-attack))
            sound.append(low * envelope)
        gain = level / max(map(abs, sound))
        for i, sample in enumerate(sound):
            mix[start+i] += sample * gain

    # The shutter blades open and the spring snaps them closed.
    for offset, level in [(0, .6), (.43, .37), (2.04, .75), (2.31, .29), (2.85, .12)]:
        noise(shutter + offset, .046, level, .82)
        noise(shutter + offset, .084, level * .72, .06)
    # A print slides out and lands, followed by a short strip of tape.
    noise(73, .44, .16, .11, attack=.206)
    noise(80, .13, .39, .035)
    for i in range(15):
        noise(90 + .22*i, .025, rng.uniform(.04, .17), .46)
    noise(94, .066, .26, .32)
    with wave.open(str(path), "wb") as out:
        out.setparams((1, 2, rate, 0, "NONE", "not compressed"))
        gain = 24576 / max(map(abs, mix))
        out.writeframes(pack(f"<{len(mix)}h", *(round(v * gain) for v in mix)))
