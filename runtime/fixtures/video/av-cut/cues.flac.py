"""Synthesize the three right-channel chirps used as sync marks."""
from pathlib import Path

import numpy as np

from stems import RATE, write_flac


if __name__ == '__main__':
    samples = 10 * RATE
    head = RATE // 30
    cue = np.zeros((samples + head, 2))
    # A short chirp has one unambiguous correlation peak even after perceptual coding.
    t = np.arange(960) / RATE
    click = 0.75*np.hanning(len(t))*np.sin(2*np.pi*(450*t + 0.5*125000*t*t))
    for frame in (24,150,267):
        i = head + frame * (RATE//30)
        cue[i:i+len(t), 1] = click
    write_flac(Path(__file__).with_name('cues.generated.flac'), cue)
