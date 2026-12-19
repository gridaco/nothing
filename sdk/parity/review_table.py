"""Read the plain Markdown tables shared by the SDK reviews."""

import re


def table(text, header):
    """Read one plain Markdown table. Keep pipes out of cell text."""
    lines = text.splitlines()
    columns = header.count("|") - 1
    if lines.count(header) != 1:
        raise ValueError(f"expected one table headed {header}")
    start = lines.index(header) + 1
    if (
        start >= len(lines)
        or lines[start].count("|") != columns + 1
        or not re.fullmatch(r"\|[- |:]+\|", lines[start])
    ):
        raise ValueError(f"missing table separator after {header}")
    rows = []
    for line in lines[start + 1 :]:
        if not line.strip():
            break
        cells = [part.strip() for part in line[1:-1].split("|")]
        if (
            not line.startswith("|")
            or not line.endswith("|")
            or len(cells) != columns
            or not all(cells)
        ):
            raise ValueError(f"malformed row {line!r}")
        rows.append(cells)
    if not rows:
        raise ValueError(f"empty table {header}")
    return rows
