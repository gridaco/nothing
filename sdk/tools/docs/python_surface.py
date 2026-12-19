"""Private coverage inventory. Follow wheel annotations without constructing a drawing."""

from importlib import import_module
from inspect import (
    Parameter, formatannotation, getattr_static, getdoc, getfile, isclass, isfunction, signature,
)
from pathlib import Path
import re
from runpy import run_path
from typing import Never, get_args, get_origin, get_overloads, get_type_hints

PYTHON = Path(__file__).resolve().parents[2] / "python"
SURVEY = run_path(str(PYTHON / "experiments/inspect_surface.py"))

# These are result descriptions, never additional imports. Keep the harness
# paths as inventory IDs. For readers, prefer a producer that works directly.
LABELS = {
    "link": "LinkedSequence", "inline": "InlineSequence", "use": "Placement",
    "view": "HeldChannel", "targetable": "TargetableChannel", "pending": "PendingScene",
    "row": "TimelineRow", "content": "InlineContent", "piece": "TextPiece",
    "follower": "TextFollower", "measure": "MeasuredLine", "report": "Inspection",
    "stack": "MaskedStack", "target": "MorphTarget", "polygon": "PointList",
}

ROUTES = {
    "Project": "nothing.editor.Project.open(…)", "Drawing": "scene.freeze()",
    "group": "scene.group(…)", "span": "scene.text(…).span(…)",
    "link": 'scene.sequence("shot.nothing", …)', "inline": "scene.sequence(…)",
    "content": "scene.sequence(…).content", "occurrence": "nothing.delivery.inspect(…).placements[i]",
    "use": "composition.place(…)", "row": "timeline.place(…)", "stack": "composition.masked(…)",
    "path-mask": "composition.masked(…).mask", "track": "group.x.linear(…)",
    "parameter": "nothing.edit.controls(…).parameters[name]", "targetable": "group.x",
    "target": "group.x.target(…)", "attachment": "scene.rect(…).attached(…)",
    "stroke": "scene.path(…).stroke(…)", "brush": "scene.path(…).stroke(…).brush(…)",
    "layer": "shape.add_paint(…)", "stop": "layer.stops[i]",
    "interval": "plan.at(…)[name]", "piece": "line.draw(…)[i]", "follower": "line.follow(…)[i]",
}


def result_name(label):
    return LABELS.get(label, label.title().replace("-", ""))


def example(label, path):
    if label in ROUTES:
        return ROUTES[label]
    for root, variable in (
        ("nothing.Scene.", "scene."), ("nothing.recipes.during().", "group."),
        ("nothing.editor.Project.", "project."),
    ):
        if path.startswith(root):
            path = variable + path.removeprefix(root)
            break
    return path.replace("()", "(…)") if "(" in path or label[0].islower() else path + "(…)"


def acquisition(route, roots):
    """Resolve an acquisition in the review index, independently of traversal order."""
    root, *steps = route.split(" → ")
    value = roots[root]
    path = root
    if isfunction(value):
        value = get_type_hints(value)["return"]
        path += "()"
    for step in steps:
        name, *options = step.rstrip(")").split(" (")
        owner = get_origin(value) or value
        attr = getattr_static(owner, name, None)
        path += "." + name
        if isfunction(attr):
            call = attr
            if options and options[0].startswith("overload "):
                # The review names two Scene.sequence variants. The one
                # requiring href is the link, regardless of declaration order.
                option = options.pop(0)
                if path != "nothing.Scene.sequence" or option not in ("overload 1", "overload 2"):
                    raise ValueError(f"Choose a stable overload discriminator for {route}")
                link = option == "overload 1"
                variants = [
                    fn for fn in get_overloads(attr)
                    if (signature(fn).parameters["href"].default is Parameter.empty) == link
                ]
                if len(variants) != 1:
                    raise KeyError(step)
                call = variants[0]
                path += "()[link]" if link else "()[inline]"
            else:
                path += "()"
            value = get_type_hints(call)["return"]
        elif isinstance(attr, property):
            value = get_type_hints(attr.fget)["return"]
        else:
            value = get_type_hints(owner)[name]
        if options:
            i = int(options[0].removeprefix("type argument "))
            value = get_args(value)[i - 1]
            path += f"[type {i}]"
    return get_origin(value) or value, path


def identities(roots):
    # Keep the reviewed paths stable when a new operation starts returning
    # an existing handle. A base wheel can lack any of today's producers.
    result = {}
    labels, _ = SURVEY["reviewed"]()
    for label, route in labels.items():
        try:
            owner, path = acquisition(route, roots)
        except (KeyError, IndexError, AttributeError):
            continue
        result[owner] = (label, path)
    return result


def declaration(obj):
    """Classify the public declaration and capture authored help only."""
    if isinstance(obj, property):
        return "property", formatannotation(get_type_hints(obj.fget)["return"]), getdoc(obj) or ""
    if isinstance(obj, (classmethod, staticmethod)):
        sig = call_signature(obj.__func__, isinstance(obj, classmethod))
        return type(obj).__name__, sig, getdoc(obj) or ""
    if isfunction(obj):
        help_text = getdoc(obj) or ""
        retired = help_text.startswith("Retired.") and get_type_hints(obj).get("return") is Never
        return "retired" if retired else "method", call_signature(obj, True), help_text
    # Scalar descriptors have a distinct overload for reading an instance.
    variants = get_overloads(type(obj).__get__)
    results = (get_type_hints(fn)["return"] for fn in variants)
    values = [result for result in results if result is not type(obj)]
    if len(values) != 1:
        raise ValueError(f"Review descriptor {type(obj)}")
    # Older wheels used one implementation docstring for every descriptor.
    # Only an explanation on this particular instance counts as member help.
    text = getdoc(obj) if obj.__doc__ != type(obj).__doc__ else None
    return "property", formatannotation(values[0]), text or ""


def call_signature(fn, bound=False):
    """Read actual defaults from the implementation, also for overloaded calls."""
    implementation = signature(fn, eval_str=True)
    target = fn
    if isclass(fn):
        target = fn.__new__ if fn.__init__ is object.__init__ else fn.__init__
    lines = []
    variants = get_overloads(target)
    for variant in variants or [fn]:
        sig = signature(variant, eval_str=True)
        # Nested forward references in aliases (e.g. the parts of a pose)
        # survive inspect.signature's top-level eval_str pass.
        hints = get_type_hints(target if isclass(variant) else variant, include_extras=True)
        parameters = list(sig.parameters.values())
        if bound or (isclass(fn) and variants):
            parameters = parameters[1:]
        for index, param in enumerate(parameters):
            default = param.default
            if default is Ellipsis:
                default = implementation.parameters[param.name].default
            parameters[index] = param.replace(
                annotation=hints.get(param.name, param.annotation), default=default
            )
        result = sig.return_annotation
        if result is not None and not isclass(variant):
            result = hints.get("return", result)
        lines.append(str(sig.replace(parameters=parameters, return_annotation=result)))
    return "\n".join(sorted(lines))


def display(sig, types):
    """Render public exports and review labels, never machine-dependent addresses."""
    def seconds(match):
        n, d = match.groups()
        return f"seconds({n})" if d == "1" else f"seconds({n}, {d})"

    if re.search(r" at 0x[0-9a-fA-F]+>", sig):
        raise ValueError(f"Review a non-reproducible default in {sig}")
    sig = re.sub(r"_Seconds\(value=Fraction\((\d+), (\d+)\)\)", seconds, sig)
    sig = re.sub(
        r"\bnothing(?:\.\w+)+", lambda m: types.get(m[0], m[0].split(".")[-1].lstrip("_")), sig
    )
    sig = sig.replace("typing.", "").replace("NoneType", "None").replace("<omitted>", "...")
    return re.sub(r"~_(\w+)", r"\1", sig)


def field_note(owner, name):
    """Report the defining class's help separately from per-member docstrings."""
    for line in (getdoc(owner) or "").splitlines():
        field, _, note = line.partition(" — ")
        if field.strip() == name:
            return note
    return None


def specialize(sig, owner):
    """Resolve inherited blend modes and the alternative mask types on a stack."""
    if "~" not in sig:
        return sig
    for cls in owner.__mro__:
        for base in vars(cls).get("__orig_bases__", ()):
            parameters = getattr(get_origin(base), "__parameters__", ())
            for parameter, value in zip(parameters, get_args(base)):
                sig = sig.replace(formatannotation(parameter), formatannotation(value))
    for parameter in getattr(owner, "__parameters__", ()):
        if parameter.__constraints__:
            choices = " | ".join(map(formatannotation, parameter.__constraints__))
            sig = sig.replace(formatannotation(parameter), choices)
    return sig


def surface(reviewed):
    exports = sorted(SURVEY["exports"](), key=lambda pair: pair[0])
    roots = dict(exports)
    ids = identities(roots)
    types = {
        formatannotation(cls): result_name(label) for cls, (label, _) in ids.items()
    }
    types.update({formatannotation(cls): name for name, cls in exports if isclass(cls)})
    references = {
        (label, method): owner + "." + method
        for owner, (labels, methods) in reviewed.items()
        for label in labels for method in methods
    }
    rows = []

    def add(identifier, kind, sig, help_text, *, owner, source, acquire=None, note=None, reference=None):
        row = dict(
            id=identifier, kind=kind, signature=display(sig, types), help=help_text,
            exported=acquire is None, owner=owner,
            source="sdk/python/src/nothing/" + Path(getfile(source)).name,
        )
        if acquire:
            row["acquire"] = acquire
        if note:
            row["note"] = note
        if reference:
            row["reference"] = reference
        rows.append(row)

    for name, obj in exports:
        module, _, symbol = name.rpartition(".")
        if isclass(obj) and issubclass(obj, BaseException):
            add(name, "exception", obj.__base__.__name__, getdoc(obj) or "", owner=module, source=obj)
        elif isclass(obj) or isfunction(obj):
            kind = "class" if isclass(obj) else "function"
            add(name, kind, call_signature(obj), getdoc(obj) or "", owner=module, source=obj)
        else:
            source = import_module(module)
            add(name, "type", formatannotation(obj), "", owner=module, source=source,
                note=field_note(source, symbol))

    for route, owner, names in SURVEY["receivers"](exports):
        label, path = ids.get(owner, (None, route.replace(" → ", ".")))
        fields = get_type_hints(owner)
        for name in names:
            defining = next(
                c for c in owner.__mro__ if name in vars(c) or name in vars(c).get("__annotations__", {})
            )
            note = None
            if name in fields:
                details = ("field", formatannotation(fields[name]), "")
                note = field_note(defining, name)
            else:
                kind, sig, help_text = declaration(getattr_static(owner, name))
                details = (kind, specialize(sig, owner), help_text)
            add(path + "." + name, *details, reference=references.get((label, name)),
                owner=result_name(label) if label else path, source=defining,
                acquire=example(label, path) if label else path, note=note)
    return sorted(rows, key=lambda row: row["id"])
