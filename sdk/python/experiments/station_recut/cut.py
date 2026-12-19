"""Two ways to bring the train in earlier. All times are film frames."""

from fractions import Fraction

from nothing.timeline import Timeline


SHOTS = (("crossing", 120), ("express", 90), ("sign", 60), ("window", 114), ("harbor", 120))
CHAPTERS = ("crossing", "window", "harbor")
ORIGINAL = ((0, 460), (6, 516), (40, 932), (51, 966), (59, 966))
EARLY = ((0, 460), (5, 516), (31, 932), (39, 966), (47, 966))


def assemble(sign_frames=60, *, sound=True):
    """Ordinary shot list. Place the fixed bookings first on purpose."""
    film = Timeline(1280, 720, fps=24, name="The Coast Line")
    film.marker("review", at=300, label="Check the doors")
    if sound:
        film.place("bed.wav", track="A1", start=0, duration=504)
        film.place("air.wav", track="A2", start=300, duration=12)

    rows = {}
    start = 0
    for name, frames in SHOTS:
        length = sign_frames if name == "sign" else frames
        rows[name] = film.place(name + ".nothing", start=start, duration=length)
        start += length
    rows["sign"].marker("check", at=48, label="Sign detail")
    rows["caption"] = film.place("caption.nothing", track="V2",
                                 start=rows["window"].start + 12, duration=72)
    return film, rows


def shorten(rows, frames):
    """Edit a private draft in track order. An error can leave it half edited."""
    sign = rows["sign"]
    shift = frames - sign.duration
    sign.crop(end=sign.start + frames)
    for name in ("window", "harbor", "caption"):
        row = rows[name]
        row.move(start=row.start + shift)


def chapters(film, rows):
    """Project ruler cues once the cuts are settled."""
    for name in CHAPTERS:
        film.marker(name, at=rows[name].start, label=name.title())
    return film


def hold(keys, *, old, new, tail):
    """Control for one linear, integer-frame track ending in a constant pose."""
    if not all(type(n) is int and n > 0 for n in (old, new, tail)) or tail >= min(old, new):
        raise ValueError("leave room for both the approach and the hold")
    boundary = old - tail
    times = [t for t, _ in keys]
    if (any(type(t) is not int for t in times) or times != sorted(set(times))
            or not times or times[0] != 0 or times[-1] != old - 1 or boundary not in times):
        raise ValueError("use increasing frame keys at zero, landing and last frame")
    if any(value != keys[-1][1] for t, value in keys if t >= boundary):
        raise ValueError("the ending must be still")
    scale = Fraction(new - tail, boundary)
    result = []
    for i, (t, value) in enumerate(keys):
        dest = round(t * scale) if t < boundary else t + new - old
        if result and dest == result[-1][0]:
            raise ValueError(f"keys {times[i-1]} and {t} both land on {dest}")
        result.append((dest, value))
    return tuple(result)
