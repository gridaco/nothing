"""Two Level 1 encodings of a rectangular table of absolute warp drawings."""

from itertools import product
from xml.etree.ElementTree import SubElement


AXES = (
    ("turn", {-1: "left", 0: "center", 1: "right"}),
    ("pitch", {-1: "down", 0: "level", 1: "up"}),
    ("blink", {0: "awake", 1: "blink"}),
)


def points(pairs):
    return " ".join(f"{x:g},{y:g}" for x, y in pairs)


def labels(address):
    return [names[i] for (_, names), i in zip(AXES, address)]


def differences(forms, address):
    """Recover each interaction by subtracting its lower-dimensional faces."""
    active = sum(i != 0 for i in address)
    result = forms[(0,) * len(address)]
    for subset in product(*[(0, i) if i else (0,) for i in address]):
        sign = (-1) ** (active - sum(i != 0 for i in subset))
        result = [(x + sign*u, y + sign*v)
                  for (x, y), (u, v) in zip(result, forms[subset])]
    return result


def encode(root, warp, forms, residual=False):
    """Install linear axis weights, their products and the target lists."""
    for source, stops in AXES[:len(next(iter(forms)))]:
        for stop, name in stops.items():
            if (residual and stop == 0) or root.find(f"morph[@id='{name}']") is not None:
                continue
            helper = SubElement(root, "morph", id=name)
            weights = " ".join(str(int(i == stop)) for i in stops)
            SubElement(helper, "drive", morph=source, weight=weights,
                       **{"weight-at": " ".join(map(str, stops))})

    for address, drawing in forms.items():
        factors = labels(address)
        if residual:
            if not any(address):
                warp.set("points", points(drawing))
                continue
            factors = [name for name, i in zip(factors, address) if i]
            drawing = differences(forms, address)
        name = "-".join(factors)
        if len(factors) > 1:
            helper = SubElement(root, "morph", id=name)
            SubElement(helper, "combine", by="product", morphs=" ".join(factors))
        SubElement(warp, "morph-target", morph=name, points=points(drawing))
