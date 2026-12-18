"""Move the second play in a received scene. Call scene.write() separately."""

from xml.etree import ElementTree as ET


def retime_second(scene, action, *, expected, start):
    """Check both original starts in source order, then patch the second.

    This recipe handles two plays with integer frame starts. Deliberately
    refuse a different schedule, including another spelling in seconds.
    """
    if (len(expected) != 2 or expected[0] == expected[1]
            or any(type(t) is not int or t < 0 for t in (*expected, start))):
        raise ValueError("supply two distinct expected starts and a new frame")
    root = ET.fromstring(scene.source)
    matches = [(i, node) for i, node in enumerate(root)
               if node.tag == "action" and node.get("id") == action]
    if len(matches) != 1:
        raise ValueError(f"expected one action named {action!r}")
    i, gesture = matches[0]
    plays = [(j, play.get("begin")) for j, play in enumerate(gesture) if play.tag == "play"]
    if [time for _, time in plays] != [f"{t}f" for t in expected]:
        raise ValueError(f"review the current {action!r} schedule before retiming it")
    scene.set_attribute([i, plays[1][0]], "begin", f"{start}f")
