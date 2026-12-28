"""Internal two-point authoring experiment. The scene is the only binding store."""

from copy import copy
from dataclasses import dataclass, field
from difflib import unified_diff
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
from xml.sax.saxutils import quoteattr

from nothing.editor import ConcurrentEditError, Scene
from ._pin_math import AttachmentError, Motion, difference, locate, plus, solve
from ._source import Source

NS = "urn:nothing:mesh-point:1"
META = "{" + NS + "}"
XY = ("translate-x", "translate-y")
INTENT = ("host", "host-uv", "follower", "follower-uv", "content", "offset", "space")
FIELDS = set(INTENT) | {"topology", "output"}


def _pair(v):
    try:
        x, y = map(float, v.split(",") if isinstance(v, str) else v)
        if isfinite(x) and isfinite(y):
            return x, y
    except (TypeError, ValueError):
        pass
    raise AttachmentError(f"Expected a finite x,y pair, got {v!r}.")


def _numbers(pair):
    return tuple(format(v, ".15g") if v else "0" for v in _pair(pair))


def _digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def _owner(root, name, tag):
    matches = [n for n in root.iter(tag) if n.get("id") == name]
    if not name or len(matches) != 1:
        raise AttachmentError(f"Expected one {tag} named {name!r}, found {len(matches)}. Reselect the owner.")
    return matches[0]


def _drawing(node):
    return tuple(_pair(p) for p in node.get("points", "").split())


def _mesh_motion(node, uv):
    rest = _drawing(node)
    triangles = tuple(map(int, node.get("triangles", "").replace(",", " ").split()))
    pin = locate(rest, triangles, uv)
    placement = _pair((node.get("x", 0), node.get("y", 0)))
    shifts = {}
    for child in node:
        if child.tag == "skin" or child.get("attributeName") in ("points", "x", "y"):
            raise AttachmentError("Use unskinned, additive point targets with static placement.")
        if child.tag != "morph-target":
            continue
        if "x" in child.attrib or "y" in child.attrib:
            raise AttachmentError("Animated mesh placement is unsupported. Use point targets.")
        if "points" in child.attrib:
            name = child.get("morph")
            if float(child.get("at", "1")) != 1 or name in shifts:
                raise AttachmentError(f"Use one points target at 1 for {name!r}.")
            shifts[name] = pin.displacement(rest, _drawing(child))
    return Motion(plus(uv, placement), shifts), (node.get("href"), rest, triangles)


def _content_motion(group, host, follower):
    """Account once for motion already shared with the host.

    The content group's base translation and independent controls remain
    artist offsets. A later change to the shared rig requires review.
    """
    transforms = {"rotate", "skew-x", "scale-x", "scale-y", "pivot-x", "pivot-y"}
    if transforms.intersection(group.attrib):
        raise AttachmentError(f"{group.get('id')}: only content translations are supported.")
    base = _pair(tuple(group.get(k, 0) for k in XY))
    shared = {}
    for child in group:
        if (child.tag in ("aim", "follow", "locator") or
                child.get("attributeName") in transforms.union(XY) or
                (child.tag == "morph-target" and transforms.intersection(child.attrib))):
            raise AttachmentError(f"{group.get('id')}: unsupported transform. Select a translation-only group.")
        if child.tag == "morph-target" and set(XY).intersection(child.attrib):
            name = child.get("morph")
            if name not in host.deltas:
                continue
            if float(child.get("at", "1")) != 1:
                raise AttachmentError(f"{name}: translation in-betweens are unsupported.")
            target = _pair(tuple(child.get(k, v) for k, v in zip(XY, base)))
            shared[name] = difference(target, base)
            follower.deltas[name] = plus(follower.deltas.get(name, (0, 0)), shared[name])
    return shared


def _check_rig(root, content, wrapper):
    # A sibling solver can rotate a group with no authored transform.
    ids = {n.get("id") for n in (content, wrapper) if n is not None and n.tag == "group"}
    for node in root.iter():
        if node.tag in ("spring", "ik", "skin") and ids.intersection(node.get("bones", "").split()):
            raise AttachmentError(f"{node.tag} uses an attachment group as a bone. Choose a free group.")
        if wrapper is not None and node.tag == "pose":
            if wrapper.get("id") in node.get("parts", "").replace(",", " ").split():
                raise AttachmentError(f"{wrapper.get('id')}: remove the generated group from the pose.")


def _calculate(root, intent, wrapper=None):
    parents = {c: p for p in root.iter() for c in p}
    host, follower = (_owner(root, intent[role], "mesh") for role in ("host", "follower"))
    if host is follower:
        raise AttachmentError("Pick two different meshes.")
    content = follower
    if intent["content"] != intent["follower"]:
        content = _owner(root, intent["content"], "group")
        if parents[follower] is not content:
            raise AttachmentError(f"{intent['follower']} must be a direct child of {intent['content']}.")
    if wrapper is not None and parents[content] is not wrapper:
        raise AttachmentError(f"{intent['content']}: binding owner changed. Pick the points again.")
    common = parents[host]
    if common is not parents[wrapper if wrapper is not None else content] or common.tag not in (
            "group", "scene", "warp", "sequence"):
        raise AttachmentError(f"{intent['host']} and {intent['content']} must share one parent space.")
    ancestor = common
    warped = False
    while ancestor is not None:
        warped |= ancestor.tag == "warp"
        ancestor = parents.get(ancestor)
    if warped != (intent["space"] == "before-warp"):
        raise AttachmentError("Changed or unsupported warp space. Bind explicitly before a shared warp.")

    _check_rig(root, content, wrapper)
    motions, topology = [], []
    for role, node in (("host", host), ("follower", follower)):
        try:
            motion, surface = _mesh_motion(node, _pair(intent[role + "-uv"]))
        except ValueError as exc:
            raise AttachmentError(f"{intent[role]}: {exc}") from exc
        motions.append(motion)
        topology.append(surface)
    if content is not follower:
        topology.append(_content_motion(content, *motions))
    base, targets = solve(*motions, _pair(intent["offset"]))
    return content, _digest(topology), _numbers(base), {k: _numbers(v) for k, v in targets.items()}


def _bindings(root):
    seen = set()
    for node in root.iter():
        fields = {k[len(META):]: v for k, v in node.attrib.items() if k.startswith(META)}
        if not fields:
            continue
        if node.tag != "group" or fields.keys() != FIELDS:
            raise AttachmentError(f"{node.get('id')}: incomplete registration. Restore metadata or pick again.")
        if fields["follower"] in seen:
            raise AttachmentError(f"Multiple bindings for {fields['follower']}. Resolve the duplicate.")
        seen.add(fields["follower"])
        yield node, fields


def bindings(scene: Scene):
    """List both image selections and their owning groups, without inferring intent."""
    return {g.get("id"): {k: f[k] for k in INTENT} for g, f in _bindings(Source(scene.source).root)}


@dataclass(frozen=True)
class Preview:
    path: Path
    original: str = field(repr=False)
    source: str = field(repr=False)

    def diff(self):
        return "".join(unified_diff(self.original.splitlines(True), self.source.splitlines(True),
                                    self.path.name, self.path.name, n=1))

    def save(self, scene: Scene):
        """Check both the editor's pending revision and the SDK's saved baseline."""
        if (self.path != scene.path or self.original != scene.source or
                self.original.encode("utf-8") != scene._accepted):
            raise ConcurrentEditError("Attachment preview is stale. Preview the current scene again.")
        scene.source = self.source
        try:
            return scene.write()
        except Exception:
            scene.source = self.original
            raise


def _preview(scene, xml):
    # A diff must never omit pending work that Scene.write would also publish.
    if scene.source.encode("utf-8") != scene._accepted:
        raise ConcurrentEditError("Save or discard pending edits before previewing an attachment.")
    scene._check_revision()
    draft = copy(scene)
    draft.source = xml.result()
    draft.validate()
    return Preview(scene.path, scene.source, draft.source)


def _attributes(items):
    return " ".join(f"{name}={quoteattr(value)}" for name, value in items)


def _stamp(owner, fields, base, targets):
    # The last generated values, not a hash of the artist's drawings or XML formatting.
    return _digest([owner, {k: fields[k] for k in FIELDS - {"output"}}, base, targets])


def bind(scene: Scene, host, follower, *, content=None, offset=(0, 0), before_warp=False):
    """Preview a new open wrapper. Each selection is (mesh ID, (image x, image y))."""
    xml = Source(scene.source)
    fields = {"host": host[0], "host-uv": ",".join(_numbers(host[1])),
              "follower": follower[0], "follower-uv": ",".join(_numbers(follower[1])),
              "content": content or follower[0], "offset": ",".join(_numbers(offset)),
              "space": "before-warp" if before_warp else "shared"}
    if any(f["follower"] == follower[0] for _, f in _bindings(xml.root)):
        raise AttachmentError(f"{follower[0]} is already attached. Use rebind.")
    node, fields["topology"], base, targets = _calculate(xml.root, fields)
    owner = "attach-" + follower[0]
    if any(n.get("id") == owner for n in xml.root.iter()):
        raise AttachmentError(f"Group ID {owner} is occupied. Resolve the collision first.")
    fields["output"] = _stamp(owner, fields, base, targets)
    # A local declaration must not shadow host metadata in the wrapped subtree.
    prefix = "pin"
    while prefix + ":" in scene.source or "xmlns:" + prefix in scene.source:
        prefix += "_"
    attrs = [("id", owner), *zip(XY, base), ("xmlns:" + prefix, NS)]
    opening = "<group " + _attributes(attrs)
    for keys in (INTENT, ("topology",), ("output",)):
        opening += "\n  " + _attributes((prefix + ":" + k, fields[k]) for k in keys)
    opening += ">"
    for name, pair in targets.items():
        opening += "\n  <morph-target " + _attributes([("morph", name), *zip(XY, pair)]) + "/>"
    xml.wrap(node, opening, "</group>")
    return _preview(scene, xml)


def rebind(scene: Scene, follower=None):
    """Recover a selected binding from this scene and preview replacement values."""
    xml = Source(scene.source)
    choices = [(node, f) for node, f in _bindings(xml.root)
               if follower is None or f["follower"] == follower]
    if len(choices) != 1:
        raise AttachmentError(f"Found {len(choices)} bindings. Select one follower or restore registration metadata.")
    g, fields = choices[0]
    owner = g.get("id")
    nodes = {t.get("morph"): t for t in g.findall("morph-target")}
    base = tuple(g.get(k) for k in XY)
    actual = {key: tuple(t.get(k) for k in XY) for key, t in nodes.items()}
    if (len(g) != len(nodes) + 1 or
            any(k not in ("id", *XY) and not k.startswith("{") for k in g.attrib) or
            any(len(t) or any(k not in ("morph", *XY) and not k.startswith("{") for k in t.attrib)
                for t in nodes.values()) or
            _stamp(owner, fields, base, actual) != fields["output"]):
        raise AttachmentError(f"{owner}: generated translations or registration changed. "
                              "Restore the generated group or resolve the manual edit first.")
    _, topology, base, targets = _calculate(xml.root, fields, g)
    if topology != fields["topology"] or targets.keys() != nodes.keys():
        raise AttachmentError(f"{owner}: texture, topology or shared controls changed. Reselect the attachment.")
    for key, value in zip(XY, base):
        xml.set_attribute(g, key, value)
    for name, values in targets.items():
        for key, value in zip(XY, values):
            xml.set_attribute(nodes[name], key, value)
    xml.set_attribute(g, META + "output", _stamp(owner, fields, base, targets))
    return _preview(scene, xml)
