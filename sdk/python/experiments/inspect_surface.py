"""List a wheel's declared exports and check signatures on the routes to their results.

Run with python -IB ../sdk/python/experiments/inspect_surface.py from runtime/.
The development harness compares this inventory with its review index.
No constructors, properties or drawing operations are called.
Paths identify one annotation route to a result, not executable expressions.
"""

from collections import Counter, deque
from importlib import import_module
from importlib.metadata import version
from inspect import getattr_static, isclass, isfunction, signature
from pathlib import Path
from pkgutil import iter_modules
from typing import get_args, get_origin, get_overloads, get_type_hints

import nothing


def exports():
    modules = [nothing]
    for _, name, _ in iter_modules(nothing.__path__):
        if not name.startswith("_"):
            modules.append(import_module(f"nothing.{name}"))
    for module in modules:
        for name in module.__all__:
            yield f"{module.__name__}.{name}", getattr(module, name)


def receivers(roots, *, calls=None):
    """Yield each receiver class with its annotation route and static member names."""
    pending = deque(roots)
    seen = set()
    while pending:
        route, obj = pending.popleft()
        if isfunction(obj):
            if calls is not None:
                calls.add(obj)
            overloads = get_overloads(obj)
            for i, fn in enumerate(overloads or [obj], 1):
                label = f" (overload {i})" if overloads else ""
                pending.append((route + label, get_type_hints(fn).get("return")))
        elif get_origin(obj) is not None:
            pending.append((route, get_origin(obj)))
            for i, arg in enumerate(get_args(obj), 1):
                pending.append((f"{route} (type argument {i})", arg))
        elif isclass(obj) and obj.__module__.startswith("nothing.") and obj not in seen:
            if issubclass(obj, BaseException):
                # The error names are exported. Their members come from Python.
                continue
            seen.add(obj)
            hints = get_type_hints(obj)
            names = []
            for name in sorted(set(dir(obj)) | hints.keys()):
                if name.startswith("_"):
                    continue
                attr = getattr_static(obj, name, None)
                if name in hints:
                    value = hints[name]
                elif isinstance(attr, property):
                    value = get_type_hints(attr.fget)["return"]
                elif isinstance(attr, (classmethod, staticmethod)):
                    value = attr.__func__
                elif isfunction(attr):
                    value = attr
                elif type(attr).__module__.startswith("nothing."):
                    # Include scalar descriptors without reading an instance.
                    value = None
                elif attr is tuple.count or attr is tuple.index:
                    # Named tuple results inherit these utilities from Python.
                    continue
                else:
                    raise ValueError(f"Review how to inspect {route} → {name}")
                names.append(name)
                pending.append((f"{route} → {name}", value))
            yield route, obj, names


def results(roots, *, calls=None, include_empty=False):
    """Follow declared return types, optionally including opaque SDK values."""
    for route, _, names in receivers(roots, calls=calls):
        if names or include_empty:
            yield route, names


def reviewed():
    """Read the index. Expand shared contracts once per named receiver."""
    receivers = {}
    expected = Counter()
    index = Path(__file__).resolve().parents[1] / "harness/surface.md"
    for line in index.read_text(encoding="utf-8").splitlines():
        if not line.startswith("| ") or line.startswith(("| Label |", "| Owners |", "| ---")):
            continue
        fields = [part.strip() for part in line.strip("|").split("|")]
        if len(fields) == 2:
            label, route = fields
            if not label or not route or label in receivers or route in receivers.values():
                raise ValueError(f"Missing or duplicate receiver in {line}")
            receivers[label] = route
        else:
            owners, names, review = fields
            if not owners or not names or "](" not in review:
                raise ValueError(f"Missing review in {line}")
            for owner in owners.split():
                module = owner == "nothing" or owner.startswith("nothing.")
                route = owner if module else receivers[owner]
                expected.update((route, name) for name in names.split())
    return receivers, expected


def constructors(roots):
    """Count SDK constructors. Exception classes inherit the interpreter's signature."""
    return {obj for _, obj in roots if isclass(obj) and not issubclass(obj, BaseException)}


def check_signatures(calls):
    """Include runtime implementations even when overloads describe the return types."""
    overloaded = 0
    for call in calls:
        signature(call)
        if isclass(call):
            # Named tuples declare their constructor fields on __new__.
            call = call.__new__ if call.__init__ is object.__init__ else call.__init__
        get_type_hints(call)
        variants = get_overloads(call)
        if variants:
            overloaded += 1
        for variant in variants:
            signature(variant)
            get_type_hints(variant)
    return overloaded


if __name__ == "__main__":
    roots = list(exports())
    print(f"libnothing {version('libnothing')} · {len(roots)} exports")
    for name, _ in roots:
        print(name)
    calls = constructors(roots)
    survey = list(results(roots, calls=calls))
    overloaded = check_signatures(calls)
    print(f"{len(calls)} distinct callables with resolved signatures, {overloaded} overloaded")
    names = {name for _, members in survey for name in members}
    print(f"\n{len(survey)} types with {len(names)} distinct member names")
    print("Members by first annotated route (inherited names can repeat)")
    for path, members in survey:
        print(f"{path} — {', '.join(members)}")
