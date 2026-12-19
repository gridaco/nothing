"""Rig edits use complete input batches, even when handed a list subclass."""

from collections import UserList, namedtuple
from unittest import TestCase

from nothing import Scene
from nothing.animation import seconds

from _batches import Cursor, Replay, Short


class RigInputs(TestCase):
    def setUp(self):
        self.scene = Scene(64, 64, fps=24)
        self.rig = self.scene.group()
        self.a = self.rig.group(name="a")
        self.b = self.a.group(name="b", at=(12, 0))
        self.c = self.rig.group(name="c")
        self.turn = self.rig.morph("turn")
        self.tilt = self.rig.morph("tilt")
        self.swing = self.rig.morph("swing")
        self.settings = dict(frequency=2, damping=.3, reach=12)

    def test_a_partial_batch_never_publishes_a_shorter_rig(self):
        rig, a, b, c = self.rig, self.a, self.b, self.c
        source, output = self.turn, self.tilt
        controls = [source.input(), source.input(x=4)]
        pose = rig.pose(source, parts=[a, b])
        binding = rig.polyline([(0, 0), (12, 0)]).skin(a)
        before = self.scene.freeze()
        for field, rows, edit in (
            ("curve", [(0, 0), (1, 1)], lambda x: output.drive_weight(source, x)),
            ("curve", [90, 1], lambda x: output.drive_angle(a, b, [(0, 0), x])),
            ("morphs", [source, source], lambda x: output.combine(x, by="min")),
            ("parts", [a, b], pose.set_parts),
            ("parts", [b, c], lambda x: pose.set_parts([a, x])),
            ("weights", [(1, 0), (0, 1)], lambda x: binding.rebind(a, b, weights=x)),
            ("weights", [0, 1], lambda x: binding.rebind(a, b, weights=[(1, 0), x])),
            ("bones", [a, b], lambda x: rig.ik(x, tip=(12, 0), target=c, bend="cw")),
            ("bones", [a, b], lambda x: rig.spring(x, **self.settings)),
            ("frequency", [1, 2], lambda x: rig.spring([a, b], frequency=x, damping=.3, reach=12)),
            ("resets", [0, 6], lambda x: rig.spring([a, b], resets=x, **self.settings)),
            ("morphs", [output, self.swing], lambda x: rig.morph_spring(x, inputs=controls, **self.settings)),
            ("inputs", controls, lambda x: rig.morph_spring([output], inputs=x, **self.settings)),
        ):
            with self.subTest(field=field, rows=rows):
                cursor = Cursor(rows)
                next(cursor)
                with self.assertRaisesRegex(TypeError, field):
                    edit(cursor)
                self.assertEqual(cursor.position, 1)
                self.assertEqual(self.scene.freeze(), before)

        binding.rebind(a, b, weights=Replay([(1, 0), Replay([0, 1])]))
        pose.set_parts(Replay([a, UserList([b, c])]))
        Pair = namedtuple("Pair", "angle weight")
        output.drive_angle(a, b, Replay([Pair(0, 0), Replay([90, 1])]))
        rig.morph_spring([self.swing], inputs=Replay(controls), **self.settings)
        rig.spring(Replay([a, b]), frequency=Replay([1, 2]), damping=.3,
                   reach=12, resets=Replay([0, seconds(1, 4)]))
        saved = self.scene.freeze().ncf()
        for fragment in (b'weights="1 0 0 1"', b'parts="a b,c"', b'angle="0 90" weight="0 1"',
                         b'frequency="1 2"', b'resets="0f 1/4s"'):
            self.assertIn(fragment, saved)
        self.assertEqual(saved.count(b"<input "), 2)

    def test_a_refusal_names_the_field_and_row_and_leaves_the_target_available(self):
        rig, a, b = self.rig, self.a, self.b
        control, target = self.turn, self.tilt
        art = rig.polyline([(0, 0), (12, 0)])
        before = self.scene.freeze()
        for error, field, edit in (
            (TypeError, "curve", lambda: target.drive_weight(control, UserList([(0, 0), (1, 1)]))),
            (ValueError, "curve", lambda: target.drive_weight(control, Short([(0, 0), (1, 1)]))),
            (ValueError, r"curve\[1\].*degrees", lambda: target.drive_angle(a, b, [(0, 0), (190, 1)])),
            (TypeError, r"morphs\[1\]", lambda: target.combine([control, 1], by="min")),
            (TypeError, "parts", lambda: rig.pose(control, parts=UserList([a, b]))),
            (ValueError, r"parts\[1\]\[1\]", lambda: rig.pose(control, parts=[a, (b, a)])),
            (TypeError, r"weights\[1\]\[1\]", lambda: art.skin(a, b, weights=[(1, 0), (0, False)])),
            (ValueError, r"weights\[1\]", lambda: art.skin(a, b, weights=[(1, 0), Short([0, 1])])),
            (TypeError, "bones", lambda: rig.spring(UserList([a]), **self.settings)),
            (ValueError, r"bones\[1\]", lambda: rig.spring([a, self.c], **self.settings)),
            (ValueError, r"reach\[1\]", lambda: rig.spring([a, b], frequency=2, damping=.3, reach=[8, 0])),
            (TypeError, "resets", lambda: rig.spring([a], resets=UserList([0]), **self.settings)),
            (ValueError, r"resets\[1\]", lambda: rig.spring([a], resets=[6, seconds(1, 4)], **self.settings)),
            (TypeError, r"inputs\[1\]", lambda: rig.morph_spring([target], inputs=[control.input(), 1],
                                                                  **self.settings)),
        ):
            with self.subTest(field=field), self.assertRaisesRegex(error, field):
                edit()
            self.assertEqual(self.scene.freeze(), before)
        target.drive_weight(control, [(0, 0), (1, 1)])
        self.assertIn(b'weight-at="0 1"', self.scene.freeze().ncf())
