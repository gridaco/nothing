"""Build two identical cuts. Change only the support position before both trims."""

from pathlib import Path
import sys

from nothing.timeline import Timeline

FIXTURE = Path(__file__).resolve().parents[4] / "ncf/conformance/springs/01-step.nothing"


def cut(heads=(24, 4)):
    film = Timeline(200, 100, fps=24)
    uses = []
    for track, head in zip(("V1", "V2"), heads, strict=True):
        uses.append(
            film.place("swing.nothing", track=track, start=0, duration=25, source_start=head)
        )
    return film.index(), uses


def build(root):
    step = FIXTURE.read_bytes()
    start = b'frame="0" value="0"'
    if step.count(start) != 1:
        raise ValueError("expected one support sample at frame zero")
    rest = step.replace(start, b'frame="0" value="24"')
    root.mkdir(parents=True)
    for name, data in (("step", step), ("rest", rest)):
        project = root / name
        project.mkdir()
        (project / "composition.timeline").write_bytes(cut()[0])
        (project / "swing.nothing").write_bytes(data)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
