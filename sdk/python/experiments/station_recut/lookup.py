"""Exact picture uses in one supplied, complete Nothing inspection.

The native report supplies definition IDs from the same read as the placements.
Paths and answers belong to that snapshot. This calculation cannot prove
completeness, reopen missing media, or determine pixel visibility.
"""

from nothing.animation import seconds


def _query(report, definition, at):
    if report is None:
        raise RuntimeError("inspection report unavailable")
    if definition not in report.definition_ids:
        raise KeyError(f"unknown definition {definition!r}")
    return seconds(at)


def find(report, definition, at):
    """Invert unit-speed placement windows at exact source seconds."""
    tick = _query(report, definition, at).value * report.fps
    if tick.denominator != 1:
        return ()
    hits = []
    for use in report.uses(definition):
        if not use.enabled or not use.track.startswith("V"):
            continue
        # Inspection has already clipped the parents and adjusted the head.
        frame = use.start + tick.numerator - use.source_start
        if use.start <= frame < use.end:
            hits.append((frame, use.path))
    return tuple(sorted(hits))


def enumerate_hits(report, definition, at):
    """Forward control using the SDK's mapper at every active project frame."""
    target = _query(report, definition, at)
    return tuple(sorted(
        (frame, use.path)
        for frame in range(report.duration)
        for use in report.placements
        if use.source == definition and use.enabled and use.track.startswith("V")
        and use.start <= frame < use.end and use.source_time(frame) == target
    ))
