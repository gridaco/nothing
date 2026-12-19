"""Read the documented operations from an installed libnothing wheel."""

from importlib.metadata import version
from inspect import formatannotation, getdoc, getfile, signature
import json
from pathlib import Path
from runpy import run_path
import sys
from typing import TypeVar, get_args, get_origin, get_overloads, get_type_hints

# Labels in the Python harness can share one documented operation. Survey
# every member independently, including the two variants of a sequence.
TIMING = ("slip", "replace_window", "source_time")
REVIEWED = {
    "Scene": (("Scene",), ("freeze",)),
    "Track": (("track",), ("set_key",)),
    "Drawing": (("Drawing",), ("ncf",)),
    "Sequence": (("link", "inline"), TIMING),
    "Placement": (("use",), TIMING),
}


def reference():
    import nothing
    from nothing.animation import seconds
    from nothing.edit import Composition

    # Follow the author's route through the annotations. Track is a handle
    # returned by a binding, not a constructor exported from nothing.
    group = get_type_hints(nothing.Scene.group)["return"]
    channel = get_origin(get_type_hints(group.x.fget)["return"])
    track = get_type_hints(channel.linear)["return"]
    value, = get_args(track)
    if not isinstance(value, TypeVar):
        raise ValueError("Review the track value type returned by group.x.linear")
    aliases = {
        formatannotation(nothing.Drawing): "Drawing",
        formatannotation(get_type_hints(seconds)["return"]): "Seconds",
        formatannotation(value): "T",
    }

    def describe(owner, method):
        name = f"{owner}.{method.__name__}"
        help_text = getdoc(method)
        if not help_text:
            raise ValueError(f"Missing docstring for {name}")
        lines = []
        for variant in get_overloads(method) or [method]:
            sig = signature(variant, eval_str=True)
            receiver, *params = sig.parameters.values()
            if receiver.name != "self":
                raise ValueError(f"Expected an instance method for {name}")
            line = str(sig.replace(parameters=params))
            for internal, public in aliases.items():
                line = line.replace(internal, public)
            if "nothing." in line or "~_" in line:
                raise ValueError(f"Review the public spelling of {name}{line}")
            lines.append(f"{owner.lower()}.{method.__name__}{line}")
        source = Path(getfile(method)).relative_to(Path(nothing.__file__).parent)
        return {
            "name": name,
            "signature": "\n".join(lines),
            "help": help_text,
            "source": f"sdk/python/src/nothing/{source.as_posix()}",
        }

    def selected(owner, methods):
        if owner in direct:
            for method in methods:
                yield describe(owner, getattr(direct[owner], method))
            return
        # The linked and inline overloads return different handles. Only
        # document an edit once while both inherit the same implementation.
        parent, method = producers[owner]
        producer = getattr(parent, method)
        variants = get_overloads(producer) or [producer]
        receivers = [get_type_hints(call)["return"] for call in variants]
        for edit in methods:
            targets = {getattr(receiver, edit) for receiver in receivers}
            if len(targets) != 1:
                raise ValueError(
                    f"Review {owner}.{edit} for each {parent.__name__}.{method} overload"
                )
            entry = describe(owner, targets.pop())
            entry["help"] = f'Use the handle from `{parent.__name__}.{method}`. {entry["help"]}'
            yield entry

    direct = {"Scene": nothing.Scene, "Track": get_origin(track), "Drawing": nothing.Drawing}
    producers = {"Sequence": (nothing.Scene, "sequence"), "Placement": (Composition, "place")}
    return {
        "version": version("libnothing"),
        "entries": [
            entry for owner, (_, methods) in REVIEWED.items() for entry in selected(owner, methods)
        ],
    }


if __name__ == "__main__":
    if sys.argv[1:] == ["--surface"]:
        survey = run_path(str(Path(__file__).with_name("python_surface.py")))
        print(json.dumps(survey["surface"](REVIEWED)))
    elif not sys.argv[1:]:
        print(json.dumps(reference()))
    else:
        raise SystemExit("usage: python_api.py [--surface]")
