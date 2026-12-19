"""Validate NCF path data without rewriting the author's SVG commands."""

from __future__ import annotations

import re
from collections.abc import Callable
from dataclasses import dataclass
from xml.etree import ElementTree as ET

from ._properties import _Clock, _Property, _number

_ARITY = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7}
_REPEAT = {"M": "L", "m": "l"}
_NUMBER = re.compile(r"[+-]?(?:[0-9]*\.)?[0-9]+(?:[eE][+-]?[0-9]+)?")


def _skip(d: str, pos: int, *, comma: bool = False) -> int:
    """Only between numbers, allow one comma surrounded by optional whitespace."""
    while pos < len(d):
        if d[pos] == "," and comma:
            comma = False
        elif d[pos] not in " \t\r\n":
            break
        pos += 1
    return pos


@dataclass(frozen=True, slots=True)
class _PathData:
    # One verb per argument group. Relative coordinates retain their case.
    commands: str
    flags: str

    @property
    def skin_points(self) -> int:
        """Count all coordinate pairs, including curve handles and later subpaths."""
        count = 0
        for i, command in enumerate(self.commands, 1):
            if command == "Z":
                continue
            if command not in "MLQC":
                raise ValueError(
                    f"a skinned path uses absolute M, L, Q, C and Z only "
                    f"(command {i} is {command})"
                )
            count += _ARITY[command] // 2
        return count

    @property
    def single(self) -> bool:
        """A move or a command after a close starts another contour."""
        return bool(self.commands) and not re.search(r"[Mm]|Z.", self.commands[1:])

    @property
    def vertices(self) -> int:
        # Attachments count the starting point and each drawing endpoint.
        if not self.single:
            return 0
        return len(self.commands.removesuffix("Z"))

    @property
    def closed(self) -> bool:
        """Geometry masks and boolean operands require every drawn subpath closed."""
        return all(not part or part.endswith("Z") for part in re.split("[Mm]", self.commands))


def _parse(d: str) -> _PathData:
    if type(d) is not str:
        raise TypeError("path data must be a string")
    pos = _skip(d, 0)
    if pos < len(d) and d[pos] not in "Mm":
        raise ValueError("a nonempty path must start with M or m")
    commands = []
    flags = []
    repeat = ""
    while pos < len(d):
        if d[pos] in "Zz":
            commands.append("Z")
            repeat = ""
            pos = _skip(d, pos + 1)
            continue
        if d[pos].isascii() and d[pos].upper() in _ARITY:
            command = d[pos]
            pos = _skip(d, pos + 1)
        elif repeat and d[pos] in ",+-.0123456789":
            command = repeat
            pos = _skip(d, pos, comma=True)
        else:
            raise ValueError(f"expected a path command at character {pos}")

        verb = command.upper()
        for index in range(_ARITY[verb]):
            if index:
                pos = _skip(d, pos, comma=True)
            if verb == "A" and index in (3, 4):
                # Each flag consumes one digit even in compact data such as 0116.
                if pos == len(d) or d[pos] not in "01":
                    raise ValueError(f"expected arc flag 0 or 1 at character {pos}")
                flags.append(d[pos])
                pos += 1
            else:
                match = _NUMBER.match(d, pos)
                if match is None:
                    raise ValueError(f"expected a number for {command} at character {pos}")
                _number("path parameter", float(match.group()))
                pos = match.end()
        commands.append(command)
        repeat = _REPEAT.get(command, command)
        pos = _skip(d, pos)
    return _PathData("".join(commands), "".join(flags))


def _path(d: str) -> tuple[int, bool]:
    path = _parse(d)
    return path.vertices, path.closed


class _PathProperty(_Property[str]):
    __slots__ = ()

    def _check_interval(self, left: str, right: str) -> None:
        if _parse(left).commands != _parse(right).commands:
            raise ValueError(
                "linear or spline d keys require matching commands and coordinate modes. "
                "Use hold to switch paths."
            )


def _path_property(
    node: ET.Element, timed: _Clock, *, operand: bool = False,
    requires_closed: Callable[[], bool] | None = None,
) -> _Property[str]:
    def encode(d: str) -> str:
        parsed = _parse(d)
        if not parsed.closed and (operand or (requires_closed and requires_closed())):
            raise ValueError("close every drawn subpath of a geometry operand or mask with Z")
        return d

    return _PathProperty(node, timed, "d", encode)
