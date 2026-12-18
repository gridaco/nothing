"""Painted triangle sources keep identity across clips and editable point tracks."""

from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds
from nothing.edit import Composition, Shot


def paint(owner, name=None, **options):
    values = {"href": "../art/Eye.PnG", "points": [(0, 0), (10, 0), (0, 8)],
              "triangles": [(0, 1, 2)], "name": name}
    return owner.mesh(**(values | options))


class MeshTests(TestCase):
    def test_a_clip_follows_its_named_source_without_copying_the_paint(self):
        page = n.Scene(64, 64, fps=25)
        eye = paint(page.group(), "white", opacity=0, at=(5, 6), blend_mode="screen", order=2)
        edge = paint(page, "edge")
        iris = paint(page)
        iris.clip(eye)
        page.group().clip(eye, edge, invert=True)
        page.circle(at=(20, 25), r=10).clip(edge, invert=False)
        source = [[0, 0], [10, 0], [0, 8]]
        stretch = eye.points.linear([(0, source), (25, [(0, 0), (20, 0), (0, 8)])])
        source[0][0] = 100
        eye.x.hold([(0, 5), (25, 6)])
        eye.y.linear([(0, 6), (25, 5)])
        eye.opacity.hold([(0, 1), (25, 0)])
        eye.order.linear([(0, 0), (25, 2)])
        eye.blend_mode.hold([(0, "normal"), (25, "multiply")])
        original = page.freeze()
        root = ET.fromstring(original.ncf())
        self.assertEqual(len(root.findall(".//mesh")), 3)
        white = root.find("group/mesh")
        self.assertEqual(white.attrib, {
            "href": "../art/Eye.PnG", "id": "white", "points": "0,0 10,0 0,8",
            "triangles": "0 1 2", "x": "5", "y": "6", "opacity": "0",
            "blend-mode": "screen", "order": "2",
        })
        self.assertEqual(set(white[0][0].attrib.values()), {"0", "0,0 10,0 0,8", "linear"})
        self.assertEqual([track.get("attributeName") for track in white],
                         ["points", "x", "y", "opacity", "order", "blend-mode"])
        self.assertEqual([clip.attrib for clip in root.iter("clip")], [
            {"by": "white"}, {"by": "white edge", "invert": "true"},
            {"by": "edge", "invert": "false"},
        ])
        self.assertEqual(set(root.findall("mesh")[1].attrib), {"points", "triangles", "href"})
        stretch.set_key(frame=25, value=[(0, 0), (32, 0), (0, 8)])
        self.assertEqual(page.freeze().ncf(), original.ncf().replace(b"20,0 0,8", b"32,0 0,8"))

    def test_points_are_a_fixed_count_even_on_held_keys_and_failed_revisions(self):
        page = n.Scene(32, 32, fps=24)
        edge = paint(page)
        before = page.freeze()
        p = [(0, 0), (10, 0), (0, 8)]
        for add in (edge.points.hold, edge.points.linear):
            with self.assertRaisesRegex(ValueError, "mesh.points key at frame 2"):
                add([(0, p), (2, p + [(3, 2)])])
            self.assertEqual(page.freeze(), before)
        track = edge.points.hold([(0, p), (2, p)])
        before = page.freeze()
        with self.assertRaisesRegex(ValueError, "3 points"):
            track.set_key(at=2, value=p[:2])
        self.assertEqual(page.freeze(), before)

    def test_invalid_textures_or_triangles_leave_the_name_available(self):
        page = n.Scene(16, 16)
        before = page.freeze()
        for options in (
            {"href": "/art.png"}, {"href": "https://host/x.png"}, {"href": "art/file:x.png"},
            {"href": "art.mp4"}, {"href": "x\x00.png"}, {"name": "a b"},
            {"points": [(0, 0)]}, {"points": [(0, 0), (float("nan"), 0), (0, 8)]},
            {"triangles": []}, {"triangles": [(0, 1)]}, {"triangles": [(0, 1, 3)]},
            {"triangles": [(0, 1, -1)]}, {"triangles": [(0, 1, True)]},
            {"triangles": [(0, 1, 2.0)]}, {"blend_mode": "pass-through"}, {"opacity": 2},
            {"order": float("inf")}, {"at": (False, 0)},
        ):
            with self.subTest(options=options), self.assertRaises((TypeError, ValueError)):
                paint(page, **({"name": "eye"} | options))
            self.assertEqual(page.freeze(), before)
        paint(page, "eye", triangles=[[2, 1, 0], [0, 1, 2]])

    def test_clip_sources_must_be_distinct_meshes_outside_masks_on_this_timeline(self):
        page = n.Scene(64, 64, fps=24)
        owner = paint(page, "owner")
        source = paint(page, "source")
        unnamed = paint(page)
        elsewhere = paint(n.Scene(64, 64), "source")
        one = page.sequence(start=2, duration=12)
        two = page.sequence(start=2, duration=12)
        inner = paint(one.content.group(), "inner")
        target = two.content.group()
        nested = paint(two.content, "nested")
        hidden = paint(one.mask(mode="alpha"), "hidden")
        mask_shape = target.mask().circle(at=(2, 2), r=1)
        before = page.freeze()
        for child, sources, options in [
            (owner, [], {}), (owner, [owner], {}), (owner, [unnamed], {}),
            (owner, [source, source], {}), (owner, [elsewhere], {}),
            (owner, [source, "hidden"], {}), (owner, [target], {}),
            (owner, [inner], {}), (target, [source], {}), (target, [inner], {}),
            (owner, [hidden], {}), (hidden, [source], {}), (mask_shape, [source], {}),
            (owner, [source], {"invert": 1}),
        ]:
            with self.subTest(sources=sources), self.assertRaises((TypeError, ValueError)):
                child.clip(*sources, **options)
            self.assertEqual(page.freeze(), before)
        owner.clip(source)
        target.clip(nested)
        before = page.freeze()
        with self.assertRaisesRegex(ValueError, "already has a clip"):
            owner.clip(source)
        self.assertEqual(page.freeze(), before)

    def test_document_ids_span_inline_timelines_and_mask_sources_but_actions_are_separate(self):
        page = n.Scene(64, 64, fps=24)
        page.action("eye", duration=1).play(start=0)
        page.camera("camera")
        group = page.group(name="group")
        paint(group, "eye")
        window = group.sequence(start=0, duration=12)
        paint(window.content, "inside")
        mask = window.mask()
        matte = paint(mask, "matte")
        mask.mode.hold([(0, "geometry"), (6, "luminance")])
        matte.x.linear([(0, 1), (seconds(1, 4), 10)])
        before = page.freeze()
        for name in ("camera", "group", "eye", "inside", "matte"):
            for add in (page.camera, lambda name: paint(window.content, name),
                        lambda name: page.group(name=name)):
                with self.subTest(name=name), self.assertRaisesRegex(ValueError, "duplicate"):
                    add(name)
                self.assertEqual(page.freeze(), before)
        with self.assertRaisesRegex(ValueError, "one mask"):
            paint(mask, "other")
        self.assertEqual(page.freeze(), before)
        paint(page, "other")

    def test_placed_shots_share_mask_names_only_inside_the_composition(self):
        page = n.Scene(80, 40, fps=24)
        paint(page, "edge")
        shot = Shot("card", page.freeze(), frames=24)
        film = Composition(80, 40, fps=24)
        left = film.place(shot, start=0, duration=12)
        right = film.masked("M0 0H10V10Z").place(shot, start=12, duration=12)
        paint(left.mask(), "edge")
        before = film.files()
        mask = right.mask(mode="alpha")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            paint(mask, "edge")
        self.assertEqual(film.files(), before)
        paint(mask, "second")
        self.assertEqual(ET.fromstring(film.files()["main.nothing"]).find(
            "group/sequence/mask/mesh").get("id"), "second")
