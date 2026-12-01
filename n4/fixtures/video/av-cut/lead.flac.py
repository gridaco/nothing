"""Synthesize the left-channel tone that spans the editorial cut."""
from pathlib import Path

import numpy as np

from stems import RATE, write_flac


if __name__ == '__main__':
    # A three-second lead-in begins before the editorial cut and continues across it.
    t = np.arange(3 * RATE) / RATE
    envelope = (1 - np.exp(-18 * t)) * (1 - np.exp(-18 * (3 - t)))
    lead = 0.27 * envelope * np.sin(2 * np.pi * (144 * t + 7 * t * t))
    stem = np.zeros((2377 + len(lead), 2))
    stem[2377:, 0] = lead
    write_flac(Path(__file__).with_name('lead.generated.flac'), stem)
