"""Editable NCF control for the station study. No proposed SDK calls."""

from pathlib import Path
import sys
from xml.sax.saxutils import escape

NAVY, WHITE, GOLD, MINT = "#102335FF", "#FFF4DCFF", "#FFBB55FF", "#83E7CCFF"
WORDS = (("a", "Next", 48, 56), ("b", " stop,", 56, 66),
         ("c", " East", 66, 78), ("d", " Harbor.", 84, 108))


def keys(prop, pairs, ease="linear"):
    rows = [f'<animate attributeName="{prop}" fill="freeze">']
    for index, (frame, value) in enumerate(pairs):
        interpolation = f' ease="{ease}"' if index < len(pairs) - 1 else ""
        rows.append(f'<key frame="{frame}" value="{value}"{interpolation}/>')
    return "".join([*rows, "</animate>"])


def fill(color, track=""):
    return f'<fill><paint><solid color="{color}">{track}</solid></paint></fill>'


def text(copy, x, y, size, color=WHITE, anchor="middle"):
    return (f'<shape><text x="{x}" y="{y}" font-family="Arial" font-weight="700" '
            f'font-size="{size}" text-anchor="{anchor}">{copy}</text>{fill(color)}</shape>')


def title(name, value, first, x, color):
    fade = keys("opacity", [(first, 0), (first + 8, 1), (40, 1), (46, 0)])
    return (f'<group id="{name}" opacity="0">\n    {fade}\n    '
            f'{text(value, x, 184, 82, color)}\n  </group>')


def caption(words):
    begin, end = words[0][2], words[-1][3]
    visibility = keys("opacity", [(begin, 1), (end, 0)], "hold")
    spans = []
    for name, copy, start, stop in words:
        active = keys("color", [(start, GOLD), (stop, WHITE)], "hold")
        display = copy if spans else copy.lstrip()
        spans.append(f'<span cue:word="{name}">{escape(display)}{fill(WHITE, active)}</span>')
    # Whitespace between spans would be displayed. Keep the original tokens in WORDS.
    line = text("".join(spans), 640, 601, 52)
    return (f'<group id="page-{words[0][0]}" opacity="0">\n    {visibility}\n    '
            f'{line}\n  </group>')


def line(path, width, color):
    return (f'<shape><path d="{path}"/><stroke stroke-width="{width}" stroke-linecap="round">'
            f'<paint><solid color="{color}"/></paint></stroke></shape>')


def dot(x, y, r, color):
    return f'<shape><circle offset-x="{x}" offset-y="{y}" r="{r}"/>{fill(color)}</shape>'


def station(revised):
    word, start, end, page_two = ("QUAY", 12, 300, "c") if revised else ("HARBOR", 8, 400, "d")
    cut = next(i for i, token in enumerate(WORDS) if token[0] == page_two)
    stop_marks = "".join(dot(x, 0, 16, MINT) + dot(x, 0, 10, NAVY)
                         for x in range(-400, 401, 200))
    route = keys("translate-x", [(24, -400), (96, end)])
    badge = '<rect offset-y="-62" width="78" height="50" corner-radius="10"/>'
    zoom = [(24, 1), (96, 1.1)]
    return f'''<scene width="1280" height="720" frame-rate="24" background="{NAVY}" xmlns:cue="urn:station:study">
  {title("heading", "EAST", 0, 515 if revised else 452, WHITE)}
  {title("destination", word, start, 760, MINT)}
  <group id="stage" translate-x="640" translate-y="400">
    {keys("scale-x", zoom)}
    {keys("scale-y", zoom)}
    {line("M-476 0H476", 8, MINT)}
    {stop_marks}
    <group id="train" translate-x="-400">
      {route}
      {dot(0, 0, 24, NAVY)}{dot(0, 0, 18, GOLD)}
      <shape>{badge}{fill(GOLD)}</shape>
      {text("07", 0, -51, 32, NAVY)}
    </group>
  </group>
  {caption(WORDS[:cut])}
  {caption(WORDS[cut:])}
</scene>
'''


if __name__ == "__main__":
    root = Path(sys.argv[1])
    for name in ("base", "revised"):
        folder = root / name
        folder.mkdir(parents=True)
        (folder / "station.nothing").write_text(station(name == "revised"), encoding="utf-8")
        (folder / "composition.timeline").write_text(
            '#timeline 0.9\ncomposition fps 24/1 size 1280x720\n'
            'marker arrive at 96f "Arrival"\n[0,144) V1 station.nothing\n')
        # The same source in two trims. Frame 88 sees local 80 on the second pass.
        recut = folder / "recut"
        recut.mkdir()
        (recut / "station.nothing").write_bytes((folder / "station.nothing").read_bytes())
        (recut / "composition.timeline").write_text(
            '#timeline 0.9\ncomposition fps 24/1 size 1280x720\n'
            '[0,72) V1 station.nothing\n[72,120) V1 station.nothing in 64\n')
    (root / "composition.timeline").write_text(
        '#timeline 0.9\ncomposition fps 24/1 size 1280x720\n'
        '[0,144) V1 base/station.nothing\n[144,288) V1 revised/station.nothing\n')
