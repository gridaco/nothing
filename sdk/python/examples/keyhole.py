"""Star Tide. Try --dawn to change the sky, or --still to lock the keyhole."""

from argparse import ArgumentParser
from pathlib import Path

from nothing.edit import Composition, Shot

import _keyhole_art as art
from _keyhole_art import FPS, FRAMES, SIZE
from _keyhole_sea import sea


KEYHOLE = (
    "M0 -357 C197 -357 357 -197 357 0 Q357 235 133 331 "
    "Q116 338 121 353 L273 709 Q285 739 253 739 L-253 739 "
    "Q-285 739 -273 709 L-121 353 Q-116 338 -133 331 "
    "Q-357 235 -357 0 C-357 -197 -197 -357 0 -357Z"
)


def tide(*, dawn=False, still=False):
    film = Composition(SIZE, SIZE, fps=FPS)
    film.place(Shot("cover", art.cover(), frames=FRAMES), start=0, duration=FRAMES)

    view = film.masked(KEYHOLE, at=(640, 448))
    if not still:
        art.cycle(view.mask.x, 640, 104, phase=-.65)
    sky = Shot("sky", art.sky(dawn=dawn), frames=FRAMES+12)
    ocean = Shot("ocean", sea(), frames=FRAMES)
    view.place(sky, start=0, duration=FRAMES, source_start=12, at=(16, 0))
    view.place(ocean, start=0, duration=FRAMES, at=(-12, 0))

    film.place(Shot("glints", art.glints(), frames=FRAMES), start=0, duration=FRAMES)
    return film


def save(folder, film, *, sound=False):
    files = film.files()
    folder.mkdir(parents=True)
    for name, data in files.items():
        (folder / name).write_bytes(data)
    if sound:
        from _keyhole_sound import record
        record(folder / "surf.wav")
    (folder / "composition.timeline").write_text(
        f"#timeline 0.9\ncomposition fps {FPS}/1 size {SIZE}x{SIZE}\n"
        'marker dip at 18f "Dip"\n'
        'marker jump at 34f "Jump"\n'
        'marker stars at 66f "Catch the stars"\n'
        'marker splash at 102f "Splash"\n'
        f"[0,{FRAMES}) V1 main.nothing\n"
        + (f"[0,{FRAMES}) A1 surf.wav\n" if sound else ""), encoding="utf-8")
    (folder / "thumbnail.nothing").write_text(
        f'<scene width="{SIZE}" height="{SIZE}" frame-rate="{FPS}">\n'
        '  <sequence href="./main.nothing" begin="0f" dur="1f" source-start="11/4s" />\n'
        '</scene>\n', encoding="utf-8")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--dawn", action="store_true", help="replace the night sky")
    parser.add_argument("--still", action="store_true", help="keep the opening centered")
    parser.add_argument("--sound", action="store_true", help="add surf and spray")
    args = parser.parse_args()
    save(args.folder, tide(dawn=args.dawn, still=args.still), sound=args.sound)
