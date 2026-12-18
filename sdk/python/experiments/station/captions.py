"""Single-speaker captions. Word times use local frames with an exclusive end."""

import itertools
from collections.abc import Sequence
from typing import NamedTuple


class Word(NamedTuple):
    id: str
    text: str
    start: int
    end: int


def paginate(
    words: Sequence[Word], *, break_before: Sequence[str] = ()
) -> tuple[tuple[Word, ...], ...]:
    """Split before selected word IDs. Keep exact input tokens, including spaces."""
    if not words:
        raise ValueError("expected a nonempty transcript")
    positions = {}
    previous_end = 0
    for index, word in enumerate(words):
        if not isinstance(word.id, str) or not word.id or word.id in positions:
            raise ValueError(f"missing or duplicate word ID at index {index}")
        if not isinstance(word.text, str) or not word.text.strip():
            raise ValueError(f"missing copy for {word.id!r}")
        if (
            type(word.start) is not int
            or type(word.end) is not int
            or not previous_end <= word.start < word.end <= 2**32 - 1
        ):
            raise ValueError(f"invalid or overlapping frame range for {word.id!r}")
        positions[word.id] = index
        previous_end = word.end

    cuts = [0]
    for name in break_before:
        if name not in positions or positions[name] <= cuts[-1]:
            raise ValueError(
                f"missing, first, repeated or out-of-order break at {name!r}"
            )
        cuts.append(positions[name])
    cuts.append(len(words))
    return tuple(tuple(words[a:b]) for a, b in itertools.pairwise(cuts))


def draw(scene, pages, *, at, font, size, weight, fill, active_fill):
    """Paint pre-paginated lines. During an internal pause, all ink is idle."""
    for page in pages:
        layer = scene.group(opacity=0)
        layer.opacity.hold([(page[0].start, 1), (page[-1].end, 0)], fill="freeze")
        line = layer.text(
            "", at=at, font=font, size=size, weight=weight, anchor="middle", fill=fill
        )
        for index, word in enumerate(page):
            # Trim only the displayed prefix. Keep the transcript intact.
            copy = word.text if index else word.text.lstrip()
            run = line.span(copy, fill=fill)
            run.fill.hold([(word.start, active_fill), (word.end, fill)], fill="freeze")
