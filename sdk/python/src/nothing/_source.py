"""Ask a trusted Python function for samples on its own clock."""

from collections.abc import Callable, Mapping, Sequence, Set
from dataclasses import dataclass
from fractions import Fraction
from typing import Generic, TypeVar

from ._batches import _snapshot

_T = TypeVar("_T")


def _positive(name: str, value: int | Fraction) -> None:
    if type(value) not in (int, Fraction):
        raise TypeError(f"{name} must be an int or Fraction")
    if value <= 0:
        raise ValueError(f"{name} must be positive")


def _frames(frames: Sequence[int]) -> tuple[int, ...]:
    if not isinstance(frames, Sequence) or isinstance(
        frames, (str, bytes, bytearray, memoryview, Mapping, Set)
    ):
        raise TypeError("frames must be an ordered sequence of integers, such as a list or range")
    batch = _snapshot("frames", frames)
    if not batch:
        raise ValueError("request at least one frame")
    for i, frame in enumerate(batch):
        if type(frame) is not int:
            raise TypeError(f"frames[{i}] must be an integer frame index")
    return batch


@dataclass(frozen=True, slots=True, kw_only=True)
class Source(Generic[_T]):
    """Local source with a half-open duration in seconds and exact frames per second.

    duration — Positive length in seconds. Sample times must stay below this value.
    fps — Exact source frames per second.
    sample — Callback receiving exact local seconds as a Fraction for each requested frame.
    """

    duration: int | Fraction
    fps: int | Fraction
    sample: Callable[[Fraction], _T]

    def __post_init__(self) -> None:
        _positive("duration", self.duration)
        _positive("fps", self.fps)
        if not callable(self.sample):
            raise TypeError("sample must be callable")

    def request(self, *, frames: Sequence[int]) -> tuple[_T, ...]:
        """Pass a nonempty ordered sequence of integer frames, such as range or UserList.

        Save a finite iterator as a list first. The whole request is checked before
        calling sample once per frame, including repeats, in the requested order.
        """
        batch = _frames(frames)
        times = [Fraction(frame, self.fps) for frame in batch]
        for i, time in enumerate(times):
            if not 0 <= time < self.duration:
                raise ValueError(
                    f"frames[{i}] at frame {batch[i]} is outside [0, {self.duration}) seconds "
                    f"at {self.fps} fps"
                )
        results = []
        for time in times:
            results.append(self.sample(time))
        return tuple(results)
