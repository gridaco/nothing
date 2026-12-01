"""Render the six-second original cue for the liquid glass film (NumPy)."""
from pathlib import Path
import wave

import numpy as np


RATE = 48_000
DURATION = 6
TAU = 2 * np.pi


def ramp(t, start, end):
    u = np.clip((t - start) / (end - start), 0, 1)
    return u * u * (3 - 2 * u)


def pan(mono, where):
    angle = (where + 1) * np.pi / 4
    return np.column_stack((mono * np.cos(angle), mono * np.sin(angle)))


def bell(t, onset, frequency, strength, tail):
    local = np.maximum(t - onset, 0)
    attack = 1 - np.exp(-local * 100)
    return strength * attack * (
        np.sin(TAU * frequency * local) * np.exp(-local / tail)
        + .15 * np.sin(TAU * frequency * 2.73 * local) * np.exp(-3 * local / tail)
        + .07 * np.sin(TAU * frequency * 4.02 * local) * np.exp(-4 * local / tail)
    )


def render():
    t = np.arange(DURATION * RATE) / RATE
    joined = ramp(t, 1.55, 2.92) * (1 - ramp(t, 4.0, 5.16))
    light = ramp(t, 0.03, .95) * (1 - ramp(t, 4.95, 5.98))
    mix = np.zeros((len(t), 2))
    for root, sign in [(146.832, -1), (220., 1)]:
        frequency = root * (1 + sign * .0015 * (1 - joined) + .0006 * np.sin(2.1 * t))
        phase = TAU * np.cumsum(frequency) / RATE
        tone = .095 * light * (np.sin(phase) + .23 * np.sin(2 * phase + .3 * np.sin(.9 * t))
                               + .07 * np.sin(3 * phase))
        mix += pan(tone, sign * .56 * (1 - joined))

    # Two distant struck-glass voices meet on a softly bowed major sixth.
    for onset, pitch, level, tail, side in [
        (.07, 587.33, .11, 1.05, -.64), (.53, 880., .085, 1.18, .66),
        (1.80, 739.99, .09, 1.12, .1), (2.81, 493.88, .12, 1.38, 0),
        (4.57, 880., .058, .61, -.25), (5.04, 659.26, .115, .64, .61),
        (5.39, 440., .062, .62, -.55),
    ]:
        mix += pan(bell(t, onset, pitch, level, tail), side)
    dry = mix.copy()
    for seconds, level in [(.038, .17), (.095, .11), (.163, .085), (.267, .048)]:
        delay = round(seconds * RATE)
        mix[delay:] += level * dry[:-delay, ::-1]
    mix *= (1 - ramp(t, 5.68, 6.0))[:, None]
    gain = min(2.4, .73 / np.max(np.abs(mix)))
    return np.rint(32767 * gain * mix).astype("<i2")


if __name__ == "__main__":
    output = Path(__file__).resolve().parents[1] / "assets/accord.wav"
    with wave.open(str(output), "wb") as sound:
        sound.setparams((2, 2, RATE, RATE * DURATION, "NONE", ""))
        sound.writeframes(render().tobytes())
