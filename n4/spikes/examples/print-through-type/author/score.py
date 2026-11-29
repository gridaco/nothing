"""Rebuild the eight-second print cue from original synthesized sounds (NumPy)."""
from pathlib import Path
import wave

import numpy as np


RATE = 48_000
rng = np.random.default_rng(1964)
mix = np.zeros((8 * RATE, 2))


def clock(length):
    return np.arange(round(length * RATE)) / RATE


def band_noise(length, low, high):
    n = round(length * RATE)
    frequencies = np.fft.rfftfreq(n, 1 / RATE)
    profile = np.exp(-((frequencies / high) ** 4))
    profile *= 1 - np.exp(-((frequencies / low) ** 4))
    noise = np.fft.irfft(np.fft.rfft(rng.normal(size=n)) * profile, n=n)
    return noise / max(np.std(noise), 1e-6)


def place(at, sound, level, pan=0):
    start = round(at * RATE)
    n = min(len(sound), len(mix) - start)
    if n <= 0:
        return
    angle = (pan + 1) * np.pi / 4
    # Taper truncated envelopes so that muted notes end like damped strings.
    sound = sound[:n].copy()
    fade = min(round(.006 * RATE), n)
    sound[-fade:] *= np.linspace(1, 0, fade)
    mix[start:start+n] += level * sound[:, None] * [np.cos(angle), np.sin(angle)]


def tine(note, length, damp):
    t = clock(length)
    hz = 440 * 2 ** ((note - 69) / 12)
    # A picked steel tine and a short-lived overtone from the pick contact.
    body = sum(np.sin(2*np.pi*hz*ratio*t) * amp * np.exp(-t*decay/damp)
               for ratio, amp, decay in [(1, 1, 1), (2.002, .39, 2), (3.994, .24, 5)])
    return body * (1 - np.exp(-t * 230))


def clack(at, level, pan=0, heavy=False):
    t = clock(.24)
    dry = band_noise(.24, 850, 6600) * np.exp(-t * 210)
    ring = sum(amp * np.sin(2*np.pi*hz*t) * np.exp(-t * decay)
               for hz, amp, decay in [(862, .48, 70), (1393, .32, 54), (2211, .16, 90)])
    place(at, (dry + ring) * (1 - np.exp(-t*1700)), level, pan)
    if heavy:
        t = clock(.35)
        low = np.sin(2*np.pi*64*t + 3.5*(1-np.exp(-t*60))) * np.exp(-t*19)
        place(at + .002, low, level * 1.5)


# A cut steel tongue over a round, palm-muted bass. The second phrase
# leaves a space for the press closing, then answers it at the release.
for at, note, sustain, gain in [
    (.025, 38, .20, .54), (.775, 45, .14, .33), (1.51, 41, .17, .43),
    (2.02, 38, .23, .52), (2.91, 48, .12, .33), (3.50, 43, .17, .43),
    (4.02, 36, .21, .53), (4.79, 43, .12, .33), (5.26, 45, .15, .40),
    (6.375, 38, .32, .53), (7.13, 45, .18, .30),
]:
    place(at, tine(note, .62, sustain), gain)

for at, notes, gain in [
    (.27, [57, 60, 65], .12), (1.14, [60, 65], .115), (2.27, [57, 62, 65], .15),
    (3.13, [62, 67], .11), (4.29, [55, 60, 64], .14),
    (5.13, [57, 62], .12), (6.39, [57, 62, 65, 69], .15),
]:
    for index, note in enumerate(notes):
        place(at + .013 * index, tine(note, .74, .18 + .018*index),
              gain, -.35 + .22*index)

for index, at in enumerate([.06, .515, 1.255, 1.50, 2.065, 2.52, 3.27, 3.52,
                            4.07, 4.52, 5.26, 5.50, 6.375, 6.89, 7.375]):
    strong = at in [5.50, 6.375]
    clack(at, .43 if strong else [.12, .25, .10, .17][index % 4],
          (-1)**index * .27, heavy=strong)

# Pawls rattle faster then coast to a stop. Paper friction bridges the
# 5.50 s clamp and 6.375 s release that closes the picture transition.
for start, span, direction in [(.07, .83, -1), (2.70, .74, 1), (4.86, .56, -1)]:
    pos = 0
    while pos < span:
        fraction = pos / span
        clack(start + pos, .052 * np.sin(np.pi * fraction) ** .7,
              direction * (.30 + .40 * fraction))
        pos += .023 + .032 * fraction + rng.uniform(-.003, .003)
for start, span, gain, pan in [(1.68, .29, .09, -.32), (3.72, .30, .085, .30),
                                (5.54, .82, .17, -.14), (7.48, .27, .055, .25)]:
    t = clock(span)
    bed = band_noise(span, 1100, 5800)
    creases = .53 + .47 * np.sin(2*np.pi*(7*t+9*t*t))**4
    place(start, bed * creases * np.sin(np.pi*t/span)**1.6, gain, pan)

# Three short room reflections keep the mechanical attacks distinct.
dry = mix.copy()
for seconds, gain in [(.017, .10), (.036, .064), (.079, .044)]:
    delay = round(seconds * RATE)
    mix[delay:] += gain * dry[:-delay, ::-1]
mix = np.tanh(1.35 * mix)
mix *= .83 / np.max(np.abs(mix))
dest = Path(__file__).resolve().parents[1] / 'assets' / 'score.wav'
dest.parent.mkdir(parents=True, exist_ok=True)
with wave.open(str(dest), 'wb') as wav:
    wav.setnchannels(2)
    wav.setsampwidth(2)
    wav.setframerate(RATE)
    wav.writeframes(np.round(mix * 32767).astype('<i2').tobytes())
