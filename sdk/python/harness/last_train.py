"""Outside author control. Only documented calls, no installed recipe helpers.

The caller supplies the clock that created these handles. For a complete,
known scene, controls(scene.freeze()).fps also works. Neither proves ownership.
"""

from nothing import Scene, paint

WHITE = "#FFFFFFFF"
GOLD = "#FFB741FF"


def _edges(frames):
    previous = -1
    for frame in frames:
        # Leave room for the final frame in the unsigned frame count.
        if type(frame) is not int or not previous < frame < 2**32 - 1:
            raise ValueError("expected increasing scene frames with room for the last picture")
        previous = frame


def highlight(line, literal, start, end=None, *, fps, idle=WHITE, active=GOLD):
    """Append the literal separator and word together, keeping the span editable."""
    _edges([start] if end is None else [start, end])
    paint.solid(active)
    paint.solid(idle)
    if start == 0 and end is None:
        return line.span(literal, fill=active)
    if fps is None:
        raise ValueError("a timed word requires a scene fps")
    keys = [(0, idle), (start, active)] if end is None else [(start, active), (end, idle)]
    span = line.span(literal, fill=idle)
    span.fill.hold(keys, fill="freeze")
    return span


def visible_child(parent, openings, *, fps, at=(0, 0)):
    """Open one gate for separated intervals. The final opening may stay open."""
    keys = []
    for start, end in openings:
        if keys and keys[-1][1] == 1:
            raise ValueError("only the last opening can omit its end")
        keys.append((start, 1))
        if end is not None:
            keys.append((end, 0))
    if not keys:
        raise ValueError("expected at least one opening")
    _edges([frame for frame, _ in keys])
    if len(keys) == 1:
        if keys[0][0] == 0:
            return parent.group(at=at)
        keys.insert(0, (0, 0))
    if fps is None:
        raise ValueError("timed visibility requires a scene fps")
    gate = parent.group(at=at, opacity=0)
    gate.opacity.hold(keys, fill="freeze")
    return gate


def sign(*, openings=((4, 12), (16, 28)), full=20, active=GOLD):
    """Build a candidate from the brief. Only return a finished drawing."""
    fps = 24
    scene = Scene(480, 144, fps=fps, background="#102038FF")
    gate = visible_child(scene.group(), openings, fps=fps)
    line = gate.text("Last", at=(32, 85), font="Avenir Next", size=52, weight=700, fill=WHITE)
    line.opacity.linear([(4, 0), (full, 1), (26, 1), (30, 0)], fill="freeze")
    highlight(line, " train", 8, 18, active=active, fps=fps)
    return scene.freeze()
