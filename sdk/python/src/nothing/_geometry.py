"""Typed geometry handles backed by ordinary NCF shape and geometry nodes."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, replace
from fractions import Fraction
from functools import partial
from typing import TypeVar, get_args, overload
from xml.etree import ElementTree as ET

from ._attachment import _Context, _Insertion, _check_id, _geometry_of, _locators
from ._batches import _batch, _pair_values
from ._choices import (
    BooleanOperation as _Operation, FillRule as _Rule, MaskKind, TextAnchor, TextDirection,
)
from ._constraints import _Chains, _GroupConstraints
from ._effects import _RectEffects
from ._mesh import _Clippable, _FixedPoints, _Meshes, _Warps
from ._morph import _Morphs
from ._path import _parse, _path_property
from ._properties import (
    _Clock, _HeldProperty, _Numbers, _Orient, _Point, _Points, _Property, _choice, _integer,
    _number, _orient, _pair, _progress,
)
from ._sequences import _Sequences
from ._skin import _Skinnable
from ._text import _Baseline, _Paragraph, _Span as _Span, _paragraph
from ._transform import _Blend, _Drawable, _transform_attrs
from .paint import Fill, _Painted, _fill

_Corner = float | None
_Corners = tuple[_Corner, _Corner, _Corner, _Corner] | _Numbers | list[_Corner] | list[int | None]
_CORNERS = ("top-left", "top-right", "bottom-right", "bottom-left")

_operation = partial(_choice, "boolean operation", options=get_args(_Operation))
_fill_rule = partial(_choice, "fill rule", options=get_args(_Rule))


def _encoded_points(points: _Points) -> tuple[str, int]:
    batch = _batch("points", points, form="(x, y) pairs")
    encoded = []
    for i, point in enumerate(batch):
        field = f"points[{i}]"
        x, y = _pair_values(f"{field} (x, y)", point)
        encoded.append(_number(f"{field}.x", x) + "," + _number(f"{field}.y", y))
    return " ".join(encoded), len(batch)


def _points(points: _Points) -> str:
    return _encoded_points(points)[0]


class _PointsProperty(_Property[_Points]):
    __slots__ = ()

    def _check_interval(self, left: str, right: str) -> None:
        if len(left.split()) != len(right.split()):
            raise ValueError("linear points keys require equal counts. Use hold to switch lists.")


@dataclass(frozen=True, slots=True, eq=False)
class _Shape(_Drawable[_Blend], _Painted, _Clippable):
    _root: ET.Element
    _timed: _Clock
    _operand: bool
    _closed: bool
    _context: _Context
    _source_mask: ET.Element | None = None

    @property
    def _geometry(self) -> ET.Element:
        return _geometry_of(self._root)

    @property
    def _children(self) -> _Context:
        return replace(self._context, host=self._geometry)

    def _check_locator(self) -> None:
        if self._operand:
            raise ValueError("a boolean operand cannot take a locator")

    def attached(
        self, *, u: float | None = None, v: float | None = None,
        along: float | None = None, vertex: float | None = None,
        orient: _Orient | None = None, behind: bool = False,
    ) -> _Attached:
        """Add shapes, groups or sequences here. Choose bounds, along or vertex.

        Use behind=True to paint beneath the host. The host stays editable.
        """
        self._check_attachment()
        if type(behind) is not bool:
            raise TypeError("behind must be a boolean")
        attrs = _locators(self._geometry, u, v, along, vertex, orient)
        return _Attached(self._root, self._timed, self._children, attrs, behind)

    def _check_attachment(self) -> None:
        if self._operand:
            raise ValueError("a boolean operand cannot host attached artwork")


@dataclass(frozen=True, slots=True)
class _Scalar:
    # Resolve a scalar track on the underlying geometry. Keep the unit and
    # meaning visible to help(type(shape).width) without accessing an instance.
    name: str
    __doc__: str
    length: bool = False

    @overload
    def __get__(self, obj: None, owner: type) -> _Scalar: ...

    @overload
    def __get__(self, obj: _Shape, owner: type) -> _Property[float]: ...

    def __get__(self, obj: _Shape | None, owner: type) -> _Property[float] | _Scalar:
        if obj is None:
            return self
        encode = partial(_number, self.name, length=self.length)
        return _Property(obj._geometry, obj._timed, self.name, encode)


class _Contour(_Shape):
    __slots__ = ()

    def attach(self, *, along: float = 0, orient: _Orient = "none") -> _Follower:
        """Attach a group by arc length. Use orient="auto" to face the tangent."""
        self._check_attachment()
        if self._geometry.tag == "path" and not _parse(self._geometry.attrib["d"]).single:
            raise ValueError("path attachments need a single contour")
        position = _progress("along", self._closed, along)
        group = ET.SubElement(self._root, "group", along=position, orient=_orient(orient))
        return _Follower(group, self._timed, self._children)


class _Box(_Contour):
    __slots__ = ()

    anchor_u = _Scalar("anchor-u", "Horizontal anchor as a fraction of width. Left is 0, center 0.5.")
    anchor_v = _Scalar("anchor-v", "Vertical anchor as a fraction of height. Top is 0, center 0.5.")
    offset_x = _Scalar("offset-x", "Local x of the selected anchor. Defaults to zero.")
    offset_y = _Scalar("offset-y", "Local y of the selected anchor. Defaults to zero.")


class _Circle(_Box):
    __slots__ = ()

    r = _Scalar("r", "Circle radius in local units, zero or greater.", length=True)


class _Ellipse(_Box):
    __slots__ = ()

    rx = _Scalar("rx", "Horizontal radius in local units, zero or greater.", length=True)
    ry = _Scalar("ry", "Vertical radius in local units, zero or greater.", length=True)


class _Rect(_Box, _RectEffects):
    __slots__ = ()

    width = _Scalar("width", "Unpainted width in local units, zero or greater.", length=True)
    height = _Scalar("height", "Unpainted height in local units, zero or greater.", length=True)
    radius = _Scalar("corner-radius", "Radius for corners without an override, in local units.", length=True)
    top_left_radius = _Scalar("corner-top-left-radius", "Top left radius in local units.", length=True)
    top_right_radius = _Scalar("corner-top-right-radius", "Top right radius in local units.", length=True)
    bottom_right_radius = _Scalar("corner-bottom-right-radius", "Bottom right radius in local units.", length=True)
    bottom_left_radius = _Scalar("corner-bottom-left-radius", "Bottom left radius in local units.", length=True)

    def circle(self, *, r: float, uv: _Point, fill: Fill | None = None) -> _Circle:
        """Attach a circle to a point on this rectangle's sampled bounds."""
        self._check_attachment()
        circle = ET.Element("circle", r=_number("r", r, length=True))
        shape = _shape(circle, fill, _pair(("u", "v"), uv))
        self._root.append(shape)
        return _Circle(shape, self._timed, False, True, self._children)


class _Vertices(_Contour):
    __slots__ = ()

    @property
    def _vertices(self) -> int:
        raise NotImplementedError

    def at_vertex(self, index: int, *, orient: _Orient = "none") -> _Group:
        """Attach a group to one authored vertex, counting from zero."""
        self._check_attachment()
        vertex = _integer("vertex", index)
        if index >= self._vertices:
            raise ValueError(f"vertex index must be below {self._vertices}")
        group = ET.SubElement(self._root, "group", vertex=vertex, orient=_orient(orient))
        return _Group(group, self._timed, self._children)


class _Line(_Vertices):
    __slots__ = ()

    @property
    def _vertices(self) -> int:
        return 2

    x1 = _Scalar("x1", "Local x of the first endpoint.")
    y1 = _Scalar("y1", "Local y of the first endpoint.")
    x2 = _Scalar("x2", "Local x of the second endpoint.")
    y2 = _Scalar("y2", "Local y of the second endpoint.")


class _PointList(_Vertices, _Skinnable):
    __slots__ = ()

    @property
    def _vertices(self) -> int:
        return len(self._geometry.attrib["points"].split())

    @property
    def points(self) -> _Property[_Points]:
        """Interpolate equal-length lists. A hold may change the point count."""
        return _PointsProperty(self._geometry, self._timed, "points", _points)

    def set_points(self, points: _Points) -> None:
        """Move the same number of vertices. Attachments keep their vertex indices.

        Pass a list or tuple of (x, y) pairs. Each pair is a list or tuple
        of two numbers. Existing point tracks stay unchanged.
        The Sequence hint is broader than accepted inputs. Copy a UserList
        with list(points), or use [(x, y) for x, y in points] for iterator rows.
        """
        encoded, count = _encoded_points(points)
        if count != self._vertices:
            raise ValueError(f"set_points must keep the same number of vertices ({self._vertices})")
        self._geometry.set("points", encoded)


class _Path(_Vertices, _Skinnable):
    __slots__ = ()

    @property
    def _vertices(self) -> int:
        return _parse(self._geometry.attrib["d"]).vertices

    @property
    def d(self) -> _Property[str]:
        """Use linear for matching path commands or hold for different paths."""
        return _path_property(
            self._geometry, self._timed, operand=self._operand,
            requires_closed=lambda: _uses_geometry(self._source_mask),
        )

    @property
    def fill_rule(self) -> _HeldProperty[_Rule]:
        """Switch between nonzero and evenodd interiors on a held key."""
        return _HeldProperty(self._geometry, self._timed, "fill-rule", _fill_rule)


class _Text(_Shape, _Paragraph):
    """Editable copy, paragraph settings and nested styled spans."""

    __slots__ = ()


def _shape(geometry: ET.Element, fill: Fill | None, attrs: dict[str, str]) -> ET.Element:
    shape = ET.Element("shape", attrs)
    shape.append(geometry)
    if fill is not None:
        _fill(shape, fill)
    return shape


def _position(at: _Point) -> dict[str, str]:
    return _pair(("translate-x", "translate-y"), at)


def _box(geometry: ET.Element, anchor: _Point, offset: _Point) -> ET.Element:
    uv = _pair_values("anchor (u, v)", anchor)
    xy = _pair_values("offset (x, y)", offset)
    registration = _pair(("anchor-u", "anchor-v"), uv)
    position = _pair(("offset-x", "offset-y"), xy)
    # Preserve the existing rectangle and circle spellings at the defaults.
    if geometry.tag == "rect" or uv != (0.5, 0.5):
        geometry.attrib.update(registration)
    if xy != (0, 0):
        geometry.attrib.update(position)
    return geometry


_Handle = TypeVar("_Handle", bound=_Shape)


class _Shapes(_Insertion):
    """Scenes, groups and Boolean regions use the same shape constructors."""

    __slots__ = ()
    _root: ET.Element
    _timed: _Clock
    _operands = False

    def _check_shape_parent(self) -> None:
        if self._context.in_warp:
            raise ValueError("a shape cannot be inside a warp")

    def _add(
        self, handle: type[_Handle], geometry: ET.Element, fill: Fill | None,
        position: dict[str, str] | None = None, *, closed: bool = True,
    ) -> _Handle:
        self._check_shape_parent()
        if self._operands and geometry.tag in ("line", "polyline"):
            raise ValueError("a boolean operand requires a closed contour")
        shape = _shape(geometry, fill, position or {})
        self._insert(shape)
        source_mask = self._root if self._root.tag == "mask" else None
        return handle(shape, self._timed, self._operands, closed, self._context, source_mask)

    def circle(
        self, *, r: float, at: _Point, fill: Fill | None = None,
        anchor: _Point = (0.5, 0.5), offset: _Point = (0, 0),
    ) -> _Circle:
        """Place a circle at its anchor. Animate r to resize it."""
        circle = ET.Element("circle", r=_number("r", r, length=True))
        return self._add(_Circle, _box(circle, anchor, offset), fill, _position(at))

    def ellipse(
        self, *, at: _Point, rx: float, ry: float, fill: Fill | None = None,
        anchor: _Point = (0.5, 0.5), offset: _Point = (0, 0),
    ) -> _Ellipse:
        """Place an ellipse and key its horizontal and vertical radii separately."""
        ellipse = ET.Element(
            "ellipse", rx=_number("rx", rx, length=True), ry=_number("ry", ry, length=True)
        )
        return self._add(_Ellipse, _box(ellipse, anchor, offset), fill, _position(at))

    def rect(
        self,
        *,
        at: _Point,
        width: float,
        height: float,
        fill: Fill | None = None,
        anchor: _Point = (0.5, 0.5),
        offset: _Point = (0, 0),
        radius: float = 0,
        corners: _Corners = (None, None, None, None),
    ) -> _Rect:
        """Round corners clockwise from top left. None follows the shared radius."""
        rect = ET.Element(
            "rect",
            width=_number("width", width, length=True),
            height=_number("height", height, length=True),
        )
        _box(rect, anchor, offset)
        shared = _number("radius", radius, length=True)
        if radius:
            rect.set("corner-radius", shared)
        radii = _batch("corners", corners, form="four radii clockwise from the top left")
        if len(radii) != 4:
            raise TypeError("corners needs four radii clockwise from the top left")
        for position, value in zip(_CORNERS, radii):
            if value is not None:
                name = f"corner-{position}-radius"
                rect.set(name, _number(name, value, length=True))
        return self._add(_Rect, rect, fill, _position(at))

    def line(self, start: _Point, end: _Point, *, fill: Fill | None = None) -> _Line:
        """Make a straight segment. Add a stroke to paint it."""
        line = ET.Element("line", _pair(("x1", "y1"), start) | _pair(("x2", "y2"), end))
        return self._add(_Line, line, fill, closed=False)

    def polyline(self, points: _Points, *, fill: Fill | None = None) -> _PointList:
        """Make an open contour through a list or tuple of (x, y) pairs.

        Each pair is a list or tuple of two numbers. Call stroke on the
        returned contour to paint the line. Revise its vertices with set_points.
        The Sequence hint is broader than accepted inputs. Copy a UserList
        with list(points), or use [(x, y) for x, y in points] for iterator rows.
        """
        line = ET.Element("polyline", points=_points(points))
        return self._add(_PointList, line, fill, closed=False)

    def polygon(self, points: _Points, *, fill: Fill | None = None) -> _PointList:
        """Close a list or tuple of (x, y) pairs by joining the last point to the first.

        Each pair is a list or tuple of two numbers. Keep the handle for set_points.
        """
        polygon = ET.Element("polygon", points=_points(points))
        return self._add(_PointList, polygon, fill)

    def path(
        self, d: str, *, fill: Fill | None = None, fill_rule: _Rule = "nonzero",
    ) -> _Path:
        """Keep SVG path data editable. Use evenodd to cut holes by nesting."""
        parsed = _parse(d)
        if self._operands and not parsed.closed:
            raise ValueError("close every drawn subpath of a boolean operand with Z")
        path = ET.Element("path", d=d)
        if _fill_rule(fill_rule) != "nonzero":
            path.set("fill-rule", fill_rule)
        closed = parsed.single and parsed.commands.endswith("Z")
        return self._add(_Path, path, fill, closed=closed)

    def boolean(self, operation: _Operation, *, fill: Fill | None = None) -> _Boolean:
        """Combine regions. Add at least two closed shapes to the returned handle."""
        return self._add(_Boolean, ET.Element("boolean", type=_operation(operation)), fill)

    def text(
        self, copy: str, *, at: _Baseline | None = None, font: str, size: float,
        fill: Fill | None = None, weight: int | None = 400,
        anchor: TextAnchor | None = "start", direction: TextDirection | None = None,
        inline_size: float | None = None, line_height: float | None = None,
    ) -> _Text:
        """Place editable text at its first baseline. Copy preserves whitespace.

        Use inline_size for wrapping. Animate baseline_x and baseline_y in the
        text geometry or x and y on its shape. Add styled runs with span().
        """
        text = _paragraph(copy, at, font, size, weight, anchor, direction, inline_size, line_height)
        return self._add(_Text, text, fill)


class _Boolean(_Shape, _Shapes):
    """The result paints once. Its children contribute local geometry in order."""

    __slots__ = ()
    _operands = True

    def _insert(self, node: ET.Element) -> None:
        self._geometry.append(node)

    @property
    def operation(self) -> _HeldProperty[_Operation]:
        """Switch how the same operands combine, keeping subtraction order."""
        return _HeldProperty(self._geometry, self._timed, "type", _operation)


class _Groups(_Insertion):
    __slots__ = ()

    def group(
        self,
        *,
        at: _Point = (0, 0),
        scale: _Point = (1, 1),
        rotation: float = 0,
        opacity: float | None = 1,
        pivot: _Point | None = None,
        skew_x: float | None = None,
        blend_mode: _Blend | None = None,
        name: str | None = None,
        order: float | None = None,
    ) -> _Group:
        """Add a local coordinate system. Rotation is clockwise in degrees."""
        attrs = _transform_attrs(at, scale, rotation, 1 if opacity is None else opacity)
        if opacity is None:
            del attrs["opacity"]
        group = ET.Element("group", attrs)
        if name is not None:
            group.set("id", _check_id(self._context.scene, name))
        handle = _Group(group, self._timed, self._context)
        handle.transform(pivot=pivot, skew_x=skew_x, blend_mode=blend_mode, order=order)
        self._insert(group)
        return handle


@dataclass(frozen=True, slots=True, eq=False)
class _Warp(_Groups, _Warps, _FixedPoints):
    _root: ET.Element
    _timed: _Clock
    _context: _Context


class _Drawables(_Shapes, _Sequences, _Groups):
    __slots__ = ("_root", "_timed", "_context")

    def __init__(self, root: ET.Element, timed: _Clock, context: _Context | None = None):
        self._root = root
        self._timed = timed
        self._context = context or _Context(root, root)


class _Container(_Drawables, _Warps, _Chains):
    __slots__ = ()


class _Group(_Container, _Drawable[_Blend], _Clippable, _GroupConstraints, _Morphs):
    """Child shapes share this transform, opacity and the enclosing scene clock."""

    __slots__ = ()

    @property
    def fps(self) -> Fraction | None:
        """Exact local frames per second, or None for an untimed group."""
        return None if self._timed is None else Fraction(self._timed)


_Follower = _Group


class _Attached(_Drawables):
    """A place to draw on a shape. The factory adds no intermediate group."""

    __slots__ = ("_attrs", "_behind")

    def __init__(
        self, root: ET.Element, timed: _Clock, context: _Context,
        attrs: dict[str, str], behind: bool,
    ):
        super().__init__(root, timed, context)
        self._attrs = attrs
        self._behind = behind

    def _insert(self, node: ET.Element) -> None:
        node.attrib.update(self._attrs)
        if self._behind:
            self._root.insert(list(self._root).index(self._context.host), node)
        else:
            self._root.append(node)


def _uses_geometry(mask: ET.Element | None) -> bool:
    return mask is not None and (
        mask.get("type") == "geometry"
        or mask.find("animate[@attributeName='type']/key[@value='geometry']") is not None
    )


def _check_geometry_mask(source: ET.Element) -> None:
    if source.tag == "mesh":
        return
    geometry = _geometry_of(source)
    if geometry.tag in ("line", "polyline"):
        raise ValueError("a geometry mask needs a closed source, text or a mesh")
    if geometry.tag == "path":
        values = [geometry.attrib["d"]]
        values.extend(key.attrib["value"] for key in geometry.iterfind("animate[@attributeName='d']/key"))
        if any(not _parse(value).closed for value in values):
            raise ValueError("close every drawn subpath of a geometry mask with Z")


def _check_masks(root: ET.Element) -> None:
    """Include masks assembled from independently authored composition layers."""
    for mask in root.iter("mask"):
        sources = [node for node in mask if node.tag in ("shape", "mesh")]
        if len(sources) != 1:
            raise ValueError("a mask requires exactly one source shape or mesh")
        if _uses_geometry(mask):
            _check_geometry_mask(sources[0])


class _Mask(_Shapes, _Meshes):
    """Build one source on the owner's clock. Publish only after it validates."""

    __slots__ = ("_root", "_timed", "_context", "_owner", "_check")

    def __init__(
        self, owner: ET.Element, timed: _Clock, context: _Context,
        mode: MaskKind, check: Callable[[], None],
    ):
        check()
        if owner.find("mask") is not None:
            raise ValueError("this drawable already has a mask")
        host = _geometry_of(owner) if owner.tag == "shape" else context.host
        self._owner = owner
        self._timed = timed
        self._context = replace(context, host=host, in_mask=True)
        self._check = check
        self._root = ET.Element("mask", type=_choice("mask mode", mode, get_args(MaskKind)))

    def _insert(self, node: ET.Element) -> None:
        self._check()
        if self._owner.find("mask") is not None:
            raise ValueError("only one mask and one source are allowed on this drawable")
        if _uses_geometry(self._root):
            _check_geometry_mask(node)
        self._root.append(node)
        self._owner.append(self._root)

    def _encode_mode(self, value: MaskKind) -> str:
        self._check()
        installed = self._owner.find("mask")
        if installed is not None and installed is not self._root:
            raise ValueError("another mask was installed on this drawable. Edit that mask instead.")
        mode = _choice("mask mode", value, get_args(MaskKind))
        if mode == "geometry":
            source = self._root.find("shape")
            if source is not None:
                _check_geometry_mask(source)
        return mode

    @property
    def mode(self) -> _HeldProperty[MaskKind]:
        """Switch between geometry, painted alpha and painted luminance."""
        return _HeldProperty(self._root, self._timed, "type", self._encode_mode)
