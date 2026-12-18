"""Keep a live bind and original image coordinates through local edits."""

from typing import get_type_hints
from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n


TRIANGLE = [(0, 0), (12, 0), (0, 8)]
GRID = [(0, 0), (12, 0), (0, 8), (12, 8)]


def mesh(owner):
    return owner.mesh("paper.png", points=TRIANGLE, triangles=[(0, 1, 2)])


def warp(owner, **options):
    return owner.warp(**({"columns": 1, "rows": 1, "width": 12, "height": 8} | options))


class SkinTests(TestCase):
    def test_live_type_hints_name_the_group_warp_and_binding_handles(self):
        scene = n.Scene(40, 40)
        bone = scene.group(name="pin")
        grid = warp(scene)
        paint = mesh(grid)
        binding = paint.skin(bone)
        self.assertIs(get_type_hints(scene.warp)["return"], type(grid))
        self.assertIs(get_type_hints(paint.skin)["return"], type(binding))
        for call in (paint.skin, binding.rebind, scene.polygon(TRIANGLE).skin):
            self.assertIs(get_type_hints(call)["bones"], type(bone))

    def test_curve_handles_implicit_lines_and_multiple_subpaths_have_their_own_rows(self):
        scene = n.Scene(40, 40, fps=24)
        a = scene.group(name="a")
        b = scene.group(name="b")
        path = a.path("M0 0 8 0 Q9 1 8 4z M2 2 C6 6 8 9 9 8Z")
        path.fill_rule.hold([(0, "nonzero"), (12, "evenodd")])
        rows = [[1, 0], [0.25, 0.75], [0, 1], [1, 0]] * 2
        bind = path.skin(a, b, weights=rows)
        rows[0][0] = 0
        first = scene.freeze()
        with self.assertRaisesRegex(ValueError, "8 weight rows"):
            bind.rebind(a, b, weights=rows[:-1])
        self.assertEqual(first, scene.freeze())
        bind.rebind(b)
        before = ET.fromstring(first.ncf()).find(".//path/skin")
        self.assertEqual(before.attrib, {
            "bones": "a b", "weights": "1 0 0.25 0.75 0 1 1 0 1 0 0.25 0.75 0 1 1 0",
        })
        after = ET.fromstring(scene.freeze().ncf()).find(".//path")
        self.assertEqual(after.find("skin").attrib, {"bones": "b"})
        self.assertEqual(after.find("animate").get("attributeName"), "fill-rule")

    def test_initial_and_revised_binds_validate_the_entire_weight_matrix_before_writing(self):
        scene = n.Scene(40, 40)
        a, b, c = (scene.group(name=name) for name in "abc")
        art = scene.polygon(TRIANGLE)
        bad = [
            ((), None), ((a, a), [(1, 0)] * 3), ((a, b), None), ((a, b), [(1, 0)] * 2),
            ((a,), [(1,), (1,), (0,)]), ((a,), [1, 1, 1]), ((a, b), "1 0 1 0 1 0"),
            ((a, b), [(1, 0), (1,), (0, 0, 1)]),
        ]
        for row in [(1.1, -0.1), (0, 0), (True, 0), ("1", 0), (float("nan"), 0),
                    (0, float("inf")), (0, 0.99899), (1.00101, 0)]:
            bad.append(((a, b), [(1, 0), (0, 1), row]))
        for create in (True, False):
            if create:
                write = art.skin
            else:
                write = art.skin(a, b, c, weights=[(.333, .333, .333)] * 3).rebind
            before = scene.freeze()
            for bones, weights in bad:
                with self.subTest(create=create, weights=weights), self.assertRaises((TypeError, ValueError)):
                    write(*bones, weights=weights)
                self.assertEqual(before, scene.freeze())
        with self.assertRaisesRegex(ValueError, "already"):
            art.skin(a)
        self.assertEqual(scene.freeze(), before)
        write(a, b, weights=[(1.001, 0), (0, .999), (.5005, .5005)])

    def test_bones_are_named_groups_on_the_same_clock_and_outside_shapes(self):
        scene = n.Scene(40, 40, fps=24)
        arm = scene.group(name="arm")
        ornament = arm.path("M1 0L4 4")
        bind = ornament.skin(arm)
        inner = scene.sequence(start=0, duration=12)
        joint = inner.content.group(name="local")
        inner.content.polyline(TRIANGLE).skin(joint)
        # A placement mask uses the parent clock.
        mesh(inner.mask()).skin(arm)
        attached = ornament.attached().group(name="attached")
        located = scene.group().locate(u=.5).group(name="located")
        foreign = n.Scene(40, 40).group(name="arm")
        bad = ["arm", foreign, scene.group(), ornament, mesh(scene), joint, attached, located]
        before = scene.freeze()
        for bone in bad:
            with self.subTest(bone=bone), self.assertRaises((TypeError, ValueError)):
                bind.rebind(bone)
            self.assertEqual(scene.freeze(), before)

    def test_singular_and_located_ancestors_are_refused_even_on_later_edits(self):
        scene = n.Scene(40, 40, fps=24)
        parent = scene.group(rotation=12)
        bone = parent.group(name="arm", scale=(-1, 1))
        flat = scene.group(scale=(1, 0), rotation=12)
        invalid = flat.group(name="flat", rotation=45)
        group = scene.group()
        path = group.path("M0 0 L1 1")
        with self.assertRaisesRegex(ValueError, "singular"):
            path.skin(invalid)
        with self.assertRaisesRegex(ValueError, "singular"):
            mesh(flat).skin(bone)
        with self.assertRaisesRegex(ValueError, "locator"):
            path.attached(along=0).polygon(TRIANGLE).skin(bone)
        path.attached().polygon(TRIANGLE).skin(bone)
        path.skin(bone)
        # Animated collapse is allowed. An inline placement sits outside the bind.
        bone.scale_x.linear([(0, -1), (12, 0)])
        inner = flat.sequence(start=0, duration=12).locate(u=.5)
        mesh(inner.content).skin(inner.content.group(name="other"))
        before = scene.freeze()
        for node in (parent, bone, group, path):
            with self.assertRaisesRegex(ValueError, "singular"):
                node.transform(scale=(0, 1), rotation=15)
            with self.assertRaisesRegex(ValueError, "locator"):
                node.locate(u=.5)
            self.assertEqual(before, scene.freeze())

    def test_only_absolute_paths_with_explicit_coordinate_pairs_can_be_skinned(self):
        scene = n.Scene(40, 40)
        bone = scene.group(name="bone")
        for data in ("m0 0", "M0 0 l1 1", "M0 0 H10", "M0 0 V5", "M0 0 T2 2",
                     "M0 0 S2 2 3 3", "M0 0 A4 4 0 0 1 4 4"):
            path = scene.path(data)
            with self.subTest(data=data), self.assertRaisesRegex(ValueError, "absolute"):
                path.skin(bone)
        self.assertNotIn(b"<skin", scene.freeze().ncf())
        scene.path("").skin(bone, weights=[])
        scene.polyline([]).skin(bone)

    def test_all_four_geometries_blend_targets_before_skin_and_refuse_tracks_in_either_order(self):
        scene = n.Scene(40, 40, fps=24)
        rig = scene.group()
        bone = rig.group(name="pin")
        morph = rig.morph("stretch")
        action = scene.action("hop", duration=12)
        action.play(start=0)
        for factory in (rig.polygon, rig.polyline, lambda points: mesh(rig), rig.path):
            path = factory == rig.path
            base = "M0 0 L12 0 L0 8" if path else TRIANGLE
            prop = "d" if path else "points"
            keys = [(0, base), (12, base)]
            keyed = factory(base)
            getattr(keyed, prop).hold(keys)
            with self.assertRaisesRegex(ValueError, "track"):
                keyed.skin(bone)
            art = factory(base)
            captured = getattr(art, prop)
            art.skin(bone, weights=[(1,), (1,), (1,)])
            with self.assertRaisesRegex(ValueError, "skinned"):
                captured.linear(keys, overlap=True)
            if prop == "points" and not hasattr(art, "set_points"):
                with self.assertRaisesRegex(ValueError, "skinned"):
                    action.hold(captured, keys)
            target = captured.target(morph, base)
            with self.assertRaises(ValueError):
                target.set("M4 4" if path else TRIANGLE[:2])
        root = ET.fromstring(scene.freeze().ncf())
        for kind in ("path", "polygon", "polyline", "mesh"):
            self.assertEqual(len(root.findall(f".//{kind}[skin]/morph-target")), 1)


class WarpTests(TestCase):
    def test_nested_grids_can_key_one_and_morph_the_other_without_copying_either_mesh(self):
        scene = n.Scene(40, 40, fps=24)
        rig = scene.group()
        morph = rig.morph("bend")
        outer = warp(rig, points=GRID, at=(0, 0))
        inner = warp(outer, points=GRID)
        bone = inner.group(name="tip")
        mesh(inner).skin(bone)
        mesh(inner.group())
        action = scene.action("lift", duration=12)
        action.play(start=0)
        keys = action.linear(outer.points, [(0, GRID), (12, GRID)])
        target = inner.points.target(morph, GRID)
        first = scene.freeze()
        with self.assertRaisesRegex(ValueError, "4 points"):
            keys.set_key(frame=12, value=TRIANGLE)
        with self.assertRaisesRegex(ValueError, "4 points"):
            target.set(TRIANGLE)
        with self.assertRaises(ValueError):
            inner.points.hold([(0, GRID), (12, GRID)])
        self.assertEqual(first, scene.freeze())
        keys.set_key(frame=12, value=TRIANGLE + [(12, 6)])
        target.set(TRIANGLE + [(11, 7)])
        root = ET.fromstring(scene.freeze().ncf())
        self.assertEqual(len(root.findall(".//mesh")), 2)
        grid = root.find("group/warp")
        self.assertEqual(grid.find("animate").get("action"), "lift")
        self.assertEqual(grid.find("animate/key[@frame='12']").get("value"), "0,0 12,0 0,8 12,6")
        self.assertEqual(grid.find("warp/morph-target").get("points"), "0,0 12,0 0,8 11,7")

    def test_validate_grid_shape_keys_and_required_bases_without_partial_writes(self):
        scene = n.Scene(40, 40, fps=24)
        rig = scene.group()
        morph = rig.morph("turn")
        before = scene.freeze()
        for options in [
            {"width": 0}, {"height": -1}, {"width": float("inf")}, {"at": (0, True)},
            {"columns": 0}, {"columns": True}, {"rows": 2.0}, {"rows": 65},
            {"points": TRIANGLE}, {"points": GRID, "columns": 2},
            {"points": TRIANGLE + [(0, float("nan"))]},
        ]:
            with self.subTest(options=options), self.assertRaises((TypeError, ValueError)):
                warp(rig, **options)
            self.assertEqual(scene.freeze(), before)
        warp(scene, columns=64, rows=64)
        identity = warp(rig)
        mesh(identity)
        grid = warp(rig, points=GRID)
        before = scene.freeze()
        with self.assertRaisesRegex(ValueError, "base"):
            identity.points.linear([(0, GRID), (12, GRID)])
        with self.assertRaisesRegex(ValueError, "base"):
            identity.points.target(morph, GRID)
        with self.assertRaisesRegex(ValueError, "4 points"):
            grid.points.hold([(0, GRID), (12, TRIANGLE)])
        self.assertEqual(scene.freeze(), before)

    def test_only_painted_content_inside_a_warp_even_through_nested_groups(self):
        scene = n.Scene(40, 40, fps=24)
        inline = scene.sequence(start=0, duration=12)
        grid = warp(inline.content)
        group = grid.group().group()
        mesh(warp(group))
        before = scene.freeze()
        self.assertFalse(hasattr(grid, "path"))
        self.assertFalse(hasattr(grid, "sequence"))
        self.assertFalse(hasattr(group.mask(), "warp"))
        with self.assertRaisesRegex(ValueError, "warp"):
            group.path("M1 1")
        with self.assertRaisesRegex(ValueError, "warp"):
            group.mask().polygon(TRIANGLE)
        with self.assertRaisesRegex(ValueError, "warp"):
            group.sequence("child.nothing", start=0, duration=4)
        self.assertEqual(scene.freeze(), before)
