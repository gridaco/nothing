"""Private input checks and capture rules. Streams have their own consumers."""

from collections import UserString
from collections.abc import Iterator, Mapping, Sequence, Set
from contextlib import contextmanager
from itertools import islice
from sys import maxsize
from typing import TypeVar

_T = TypeVar("_T")

# Never infer authored rows from characters, bytes, mapping keys or set members.
_ROW_EXCLUSIONS = (str, UserString, bytes, bytearray, memoryview, Mapping, Set)


def _mapping(name: str, values: Mapping[str, _T]) -> dict[str, _T]:
    """Read a reusable table once so validation and output use the same members."""
    if not isinstance(values, Mapping) or isinstance(values, Iterator):
        raise TypeError(f"{name} must be a reusable mapping with string keys")
    count = len(values)
    result: dict[str, _T] = {}
    for key, value in values.items():
        if not isinstance(key, str):
            raise TypeError(f"{name} keys must be strings")
        if key in result or len(result) == count:
            raise ValueError(f"{name} must be a stable mapping with unique keys")
        result[key] = value
    if len(result) != count:
        raise ValueError(f"{name} reports {count} items but yielded {len(result)}. Supply a stable mapping")
    return result


def _snapshot(name: str, values: Sequence[_T]) -> tuple[_T, ...]:
    """Capture a sequence admitted by the caller, before validating its elements."""
    if type(values) is tuple or type(values) is list:
        return tuple(values)
    if isinstance(values, Iterator):
        raise TypeError(f"{name} cannot be an iterator. Pass a list or tuple such as list(rows) "
                        "for a complete, finite input")
    count = len(values)
    # Avoid a second length hint and stop as soon as the count is disproved.
    items = tuple(islice(values, min(count + 1, maxsize)))
    if len(items) > count:
        raise ValueError(f"{name} reports {count} items but yielded more. Supply a stable sequence")
    if len(items) < count:
        raise ValueError(f"{name} reports {count} items but yielded {len(items)}. Supply a stable sequence")
    return items


def _batch(name: str, values: Sequence[_T], *, form: str = "") -> tuple[_T, ...]:
    """Authoring accepts lists and tuples, including their replayable subclasses."""
    if not isinstance(values, (list, tuple)):
        rows = f" of {form}" if form else ""
        raise TypeError(f"{name} must be a reusable list or tuple{rows}. "
                        "For a finite wrapper such as UserList, pass list(rows)")
    return _snapshot(name, values)


def _pair_values(name: str, values: Sequence[_T]) -> tuple[_T, _T]:
    pair = _batch(name, values, form="two items")
    if len(pair) != 2:
        raise TypeError(f"expected a pair for {name}")
    return pair


@contextmanager
def _item(name: str) -> Iterator[None]:
    """Keep the specific repair when a nested encoder has no index of its own."""
    try:
        yield
    except (TypeError, ValueError) as error:
        raise type(error)(f"{name}: {error}") from error
