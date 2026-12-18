"""Sample a JAnim timeline through today's nothing.Source.

Make both the JAnim example and sdk/python/src importable.
No editor session or file writer is needed.
"""

import nothing as n
from janim_station import Station


def from_janim(timeline):
    built = timeline.build()

    def picture(t):
        return built.capture(float(t), transparent=False)

    return n.Source(fps=24, duration=6, sample=picture)


if __name__ == "__main__":
    source = from_janim(Station())
    a, b, c = source.request(frames=[104, 12, 104])
    assert a.tobytes() == c.tobytes() != b.tobytes()
    print(a.size, "repeated frame 104 matched")
    try:
        source.request(frames=[144])
    except ValueError as error:
        print(error)
    else:
        raise AssertionError("The outgoing source exposed the cut frame")
