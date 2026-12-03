"""Check the authored values and arithmetic in the moving-card specimen."""

from fractions import Fraction
from itertools import pairwise
from pathlib import Path
from xml.etree import ElementTree as ET


EXAMPLES = Path(__file__).resolve().parents[1] / "examples"


def key_segment(owner, name, frame, base, ease):
    """The specimen uses one frozen, two-key frame track per animated property."""
    tracks = owner.findall(f"animate[@attributeName='{name}']")
    if not tracks:
        return base, base, 0
    (track,) = tracks
    left, right = track.findall("key")
    first, last = int(left.attrib["frame"]), int(right.attrib["frame"])
    assert first < last and track.attrib["fill"] == "freeze"
    assert left.attrib["ease"] == ease
    if frame < first:
        return base, base, 0
    if frame >= last:
        return right.attrib["value"], right.attrib["value"], 0
    return left.attrib["value"], right.attrib["value"], Fraction(frame - first, last - first)


def lerp(a, b, u):
    return a + (b - a) * u


def scalar(owner, name, frame, default):
    a, b, u = key_segment(owner, name, frame, owner.get(name, default), "linear")
    return lerp(Fraction(a), Fraction(b), u)


def seconds(clock):
    assert clock.endswith("s")
    return Fraction(clock[:-1])


def placement_time(clock, rate):
    if clock.endswith("f"):
        return int(clock[:-1]) / rate
    return seconds(clock)


def stripe_positions(scene, picture, frame):
    board = scene.find("group")
    rate = Fraction(scene.attrib["frame-rate"])
    time = frame / rate
    source_rate = Fraction(picture.attrib["frame-rate"])
    stripe = picture.find("shape[animate]")
    rect = stripe.find("rect")
    positions = []
    for window in board.findall("group"):
        clip = window.find("sequence")
        assert (EXAMPLES / clip.attrib["href"]).resolve() == EXAMPLES / "card-picture.nothing"
        begin = placement_time(clip.attrib["begin"], rate)
        assert begin <= time < begin + placement_time(clip.attrib["dur"], rate)
        source_frame = source_rate * (seconds(clip.attrib["source-start"]) + time - begin)
        rect_width = scalar(rect, "width", source_frame, "0")
        x = scalar(rect, "offset-x", source_frame, "0") - rect_width * scalar(rect, "anchor-u", source_frame, "0.5")
        x += scalar(stripe, "translate-x", source_frame, "0")
        x += scalar(clip, "translate-x", frame, "0")
        aperture = window.find("mask[@type='geometry']/shape/rect")
        aperture_width = scalar(aperture, "width", frame, "0")
        left = scalar(aperture, "offset-x", frame, "0") - aperture_width * scalar(aperture, "anchor-u", frame, "0.5")
        right = left + aperture_width
        assert left <= x and x + rect_width <= right
        x += scalar(window, "translate-x", frame, "0")
        pivot = Fraction(board.attrib["pivot-x"])
        positions.append(pivot + scalar(board, "scale-x", frame, "1") * (x - pivot))
    return positions


def stripe_tip(board, frame):
    road = board.find("shape[polyline]")
    casing, stripe = road.findall("stroke")
    assert casing.find("trim") is None
    trim = stripe.find("trim")
    assert trim.attrib["start"] == "0"
    pairs = road.find("polyline").attrib["points"].split()
    points = [tuple(map(int, word.split(","))) for word in pairs]
    assert points == [(16, 174), (96, 174), (96, 134)]
    lengths = []
    for (x, y), (xx, yy) in pairwise(points):
        assert x == xx or y == yy  # The specimen has two axis-aligned legs.
        lengths.append(abs(xx - x) + abs(yy - y))
    distance = scalar(trim, "end", frame, "0") * sum(lengths)
    for (start, end), length in zip(pairwise(points), lengths):
        if distance <= length:
            return tuple(lerp(a, b, distance / length) for a, b in zip(start, end))
        distance -= length
    raise AssertionError("Trim end is beyond the road")


def status_copy(text, frame):
    (span,) = text.findall("span")
    base = (span.text or "") + "".join(node.tail or "" for node in span)
    word, _, _ = key_segment(span, "value", frame, base, "hold")
    return (text.text or "") + word + (span.tail or "")


def patch_once(source, old, new):
    """Each tested source range has a unique spelling in this specimen."""
    assert source.count(old) == 1
    before, _, after = source.partition(old)
    return before + new + after


def main():
    source = (EXAMPLES / "composition-card.nothing").read_bytes()
    scene = ET.fromstring(source)
    picture = ET.parse(EXAMPLES / "card-picture.nothing").getroot()
    assert scene.attrib["frame-rate"] == picture.attrib["frame-rate"] == "24"
    board = scene.find("group")
    text = board.find("shape/text")
    assert stripe_positions(scene, picture, 24) == [100, 272]
    assert stripe_tip(board, 12) == (76, 174)
    assert stripe_tip(board, 24) == (96, 134)
    assert stripe_tip(board, 12) == (76, 174)
    assert status_copy(text, 23) == "Status READY."
    assert status_copy(text, 24) == "Status WAIT."

    ink = text.find("span/fill/paint/solid")
    a, b, u = key_segment(ink, "color", 12, ink.attrib["color"], "linear")
    channels = zip(bytes.fromhex(a[1:]), bytes.fromhex(b[1:]))
    assert tuple(lerp(i, j, u) for i, j in channels) == (64, 144, 176, 255)
    assert [scalar(board, name, 60, "1") for name in ("scale-x", "scale-y", "opacity")] == [
        Fraction(9, 10), Fraction(9, 10), Fraction(1, 2)
    ]

    slipped = patch_once(source, b'source-start="1s"', b'source-start="1.25s"')
    assert stripe_positions(ET.fromstring(slipped), picture, 24) == [100, 278]
    revised = patch_once(source, b'value="WAIT"', b'value="HOLD"')
    revised_text = ET.fromstring(revised).find("group/shape/text")
    assert status_copy(revised_text, 23) == "Status READY."
    assert status_copy(revised_text, 24) == "Status HOLD."
    print("Moving card samples and byte-local edits pass.")


if __name__ == "__main__":
    main()
