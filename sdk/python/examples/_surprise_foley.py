"""Open Me! Original cardboard knocks, paper crackle and the lid whoosh."""

from io import BytesIO
from random import Random
from struct import pack
import wave


def paper_sounds():
    mix = [0.0] * (96 * 2000)

    def rustle(label, frame, duration, volume, brightness, peak=.04):
        rng = Random(label)
        offset = round(frame * 2000)
        count = round(duration * 2000)
        slow = fast = 0.
        for i in range(count):
            t = i / count
            strength = min(t/peak, (1-t)/(1-peak)) ** 2
            fast += brightness * (rng.uniform(-1, 1) - fast)
            slow += .32 * brightness * (fast - slow)
            mix[offset+i] += (fast-slow) * volume * strength

    for i, frame in enumerate((8, 16)):
        rustle(f"shuffle-{i}", frame, 5, .21, .23, .48)
        rustle(f"lid-{i}", frame+4.5, 2, .62, .035)
    rustle("lift", 18, 16, .76, .065, .46)
    rustle("pop", 24, 6, 1.44, .033, .11)
    rustle("tear", 23, 6, .27, .54, .38)
    for i in range(89):
        paper = Random(f"crackle-{i}")
        rustle(f"flutter-{i}", paper.uniform(25, 61), paper.uniform(.2, 2.8),
               paper.uniform(.016, .09), .76, .18)
    for frame, level in [(37, .41), (39, .29), (43, 1.34), (51, .6), (55, .21), (81, .42)]:
        rustle(f"box-{frame}", frame, 5, level, .026)
        rustle(f"edge-{frame}", frame, 1, level * .15, .43)
    rustle("wave", 53, 17, .35, .07, .42)
    rustle("rest", 70, 14, .27, .09, .61)
    result = BytesIO()
    with wave.open(result, "wb") as wav:
        wav.setparams((1, 2, 48000, 0, "NONE", ""))
        wav.writeframes(pack(f"<{len(mix)}h", *(round(v*30000) for v in mix)))
    return result.getvalue()
