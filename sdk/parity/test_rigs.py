"""Revise a single rig relationship and keep the rest of the drawing editable."""

from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds
from nothing.edit import controls
from semantic_case import Control, SemanticCase, native_override


class RigEdits(SemanticCase):
    def check_change(
        self, scene: n.Scene, first: n.Drawing, before: bytes, owner: str, changes: dict[str, str],
        control: Control, *, frame: int = 6,
    ) -> None:
        """Apply the expected field edits to the original document independently."""
        expected = ET.fromstring(before)
        node, = expected.findall(owner)
        node.attrib.update(changes)
        revised = scene.freeze()
        self.assertEqual(first.ncf(), before)
        self.assertNotEqual(revised.ncf(), before)
        self.assertEqual(ET.canonicalize(revised.ncf()), ET.canonicalize(ET.tostring(expected)))
        self.check_drawing(revised, frame=frame, control=control)

    def test_morphs(self) -> None:
        """Widen the far eye halfway through a turn. Keep its height and final size."""
        scene = n.Scene(100, 80, fps=24)
        face = scene.group()
        turn = face.morph("turn", min=0, max=1)
        turn.weight.linear([(0, 0), (12, 1)], fill="freeze")
        eye = face.ellipse(at=(60, 34), rx=9, ry=13, fill="red")
        eye.rx.target(turn, 4)
        eye.ry.target(turn, 9)
        midway = eye.rx.target(turn, 6, at=.5)
        eye.ry.target(turn, 11, at=.5)
        first = scene.freeze()
        before = first.ncf()
        stop = ".//ellipse/morph-target[@morph='turn'][@at='0.5']"
        middle, = ET.fromstring(before).findall(stop)
        self.assertEqual((middle.get("rx"), middle.get("ry")), ("6", "11"))
        with self.assertRaisesRegex(ValueError, r"rx.*turn.*0\.5"):
            midway.set(-1)
        self.assertEqual(scene.freeze().ncf(), before)
        midway.set(7)
        reference = n.Scene(100, 80, fps=24)
        reference.ellipse(at=(60, 34), rx=7, ry=11, fill="red")
        self.check_change(scene, first, before, stop, {"rx": "7"}, (reference.freeze().ncf(), 0))

    def test_deformation(self) -> None:
        """Let a ribbon follow a moving tip. The curve handle follows halfway."""
        scene = n.Scene(128, 80, fps=24)
        rig = scene.group()
        pin = rig.group(name="pin")
        tip = scene.group(name="tip")
        tip.y.linear([(0, 0), (12, -8)], fill="freeze")
        ribbon = scene.path("M10 30 Q64 50 110 30")
        ribbon.stroke("red", width=4)
        bind = ribbon.skin(pin)
        first = scene.freeze()
        before = first.ncf()
        skin, = ET.fromstring(before).findall(".//path/skin")
        self.assertEqual(skin.attrib, {"bones": "pin"})
        weights = [(1, 0), (.5, .5), (0, 1)]
        foreign = n.Scene(128, 80, fps=24).group(name="tip")
        with self.assertRaisesRegex(ValueError, r"bones\[1\].*scene"):
            bind.rebind(pin, foreign, weights=weights)
        self.assertEqual(scene.freeze().ncf(), before)
        with self.assertRaisesRegex(ValueError, r"weights\[2\].*sum"):
            bind.rebind(pin, tip, weights=[(1, 0), (.5, .5), (.25, .25)])
        self.assertEqual(scene.freeze().ncf(), before)
        bind.rebind(pin, tip, weights=weights)
        # At 6 the tip is four units up. The half-weighted handle moves two.
        reference = n.Scene(128, 80, fps=24)
        reference.path("M10 30 Q64 48 110 26").stroke("red", width=4)
        control = (reference.freeze().ncf(), 0)
        self.check_change(scene, first, before, ".//path/skin",
                          {"bones": "pin tip", "weights": "1 0 0.5 0.5 0 1"}, control)

        # Nothing evaluates the rest map after morphs. The authored scale alone is valid.
        fold = rig.morph("fold", weight=1)
        width = pin.scale_x.target(fold, 0)
        collapsed = scene.freeze()
        invalid = collapsed.ncf()
        stop = ".//group[@id='pin']/morph-target[@morph='fold']"
        target, = ET.fromstring(invalid).findall(stop)
        self.assertEqual(target.get("scale-x"), "0")
        if native_override() is not None:
            self.check_files(invalid, {}, refusal='the rest map of group "pin" is singular')
        width.set(.5)
        self.check_change(scene, collapsed, invalid, stop, {"scale-x": "0.5"}, control)

    def test_constraints(self) -> None:
        """Strengthen a catch on its action clock while preserving the elbow correction."""
        scene = n.Scene(128, 100, fps=24)
        rig = scene.group()
        upper = rig.group(name="upper", at=(36, 20))
        fore = upper.group(name="fore", at=(0, 30))
        upper.line((0, 0), (0, 30)).stroke("white", width=6)
        fore.line((0, 0), (0, 30)).stroke("white", width=6)
        goal = rig.group(name="goal", at=(66, 50))
        arm = rig.ik([upper, fore], tip=(0, 30), target=goal, bend="cw", mix=0)
        catch = scene.action("catch", duration=16)
        blend = catch.linear(arm.mix, [(0, 0), (8, .5), (16, 1)])
        catch.play(start=12)
        bend = rig.morph("bend")
        bend.drive_angle(upper, fore, [(-90, 1), (0, 0)])
        fore.circle(at=(0, 0), r=4, fill="red").r.target(bend, 6)
        first = scene.freeze()
        before = first.ncf()
        with self.assertRaisesRegex(ValueError, "mix.*frame 8"):
            blend.set_key(frame=8, value=2)
        self.assertEqual(scene.freeze().ncf(), before)
        blend.set_key(frame=8, value=.75)
        key = "group/ik/animate[@action='catch'][@attributeName='mix']/key[@frame='8']"
        reference = ET.fromstring(before)
        ik, = reference.findall("group/ik")
        mix, = ik.findall("animate")
        ik.remove(mix)
        ik.set("mix", "0.75")
        self.check_change(scene, first, before, key, {"value": "0.75"}, (ET.tostring(reference), 0), frame=20)

    def test_response(self) -> None:
        """Assign sway to a spring. Keep tilt available for direction after the retry."""
        scene = n.Scene(160, 80, fps=24)
        rig = scene.group()
        tilt = rig.morph("tilt", min=-1, max=1)
        tilt.weight.hold([(0, 0), (1, 1), (24, 0)], fill="freeze")
        sway = rig.morph("sway", min=-1, max=1)
        rig.circle(at=(50, 60), r=4, fill="red").x.target(sway, 74)
        first = scene.freeze()
        before = first.ncf()
        inputs = [tilt.input(x=24, y=-4, angle=12)]
        with self.assertRaisesRegex(ValueError, r"resets\[1\].*1/2s"):
            rig.morph_spring([sway], inputs=inputs, frequency=2, damping=.2, reach=48, scale=-.5,
                             resets=[12, seconds(1, 2)])
        self.assertEqual(scene.freeze().ncf(), before)
        rig.morph_spring([sway], inputs=inputs, frequency=2, damping=.2, reach=48, scale=-.5,
                         resets=[12, seconds(3, 4)])
        revised = scene.freeze()
        self.assertEqual(first.ncf(), before)
        self.assertEqual(set(controls(first).parameters), {"tilt", "sway"})
        self.assertEqual(set(controls(revised).parameters), {"tilt"})
        expected = ET.fromstring(before)
        owner, = expected.findall("group")
        spring = ET.SubElement(owner, "spring", morphs="sway", resets="12f 3/4s",
                               frequency="2", damping="0.2", reach="48", scale="-0.5")
        ET.SubElement(spring, "input", morph="tilt", x="24", y="-4", angle="12")
        ET.indent(expected)
        self.assertEqual(ET.canonicalize(revised.ncf()), ET.canonicalize(ET.tostring(expected)))
        self.check_drawing(revised, frame=12, control=(before, 0))

    def test_poses(self) -> None:
        """Move a highlight to the other pose. Its membership grants it paint order."""
        scene = n.Scene(100, 80, fps=24)
        rig = scene.group()
        blink = rig.morph("blink")
        blink.weight.hold([(0, 0), (12, 1)], fill="freeze")
        eye = rig.group(name="eye")
        lid = rig.group(name="lid")
        glint = rig.group(name="glint", opacity=None)
        eye.circle(at=(50, 30), r=10, fill="red")
        lid.rect(at=(50, 30), width=20, height=4, fill="red")
        glint.circle(at=(51, 29), r=2, fill="white")
        pose = rig.pose(blink, parts=[(eye, glint), lid], fade=0)
        glint.transform(order=1)
        first = scene.freeze()
        before = first.ncf()
        with self.assertRaisesRegex(ValueError, "order.*composite"):
            pose.set_parts([eye, lid])
        self.assertEqual(scene.freeze().ncf(), before)
        pose.set_parts([eye, (lid, glint)])
        reference = n.Scene(100, 80, fps=24)
        reference.rect(at=(50, 30), width=20, height=4, fill="red")
        reference.circle(at=(51, 29), r=2, fill="white")
        self.check_change(scene, first, before, "group/pose[@morph='blink']",
                          {"parts": "eye lid,glint"}, (reference.freeze().ncf(), 0), frame=12)
