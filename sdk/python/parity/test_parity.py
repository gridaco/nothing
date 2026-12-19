"""Run from runtime/ with the wheel installed. Set NOTHING_BIN to include reader checks."""

import os
from copy import deepcopy
from difflib import unified_diff
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from typing import get_args, get_type_hints
import unittest
from xml.etree import ElementTree as ET

import nothing as n
from nothing.animation import seconds

import choices
from examples import examples
from report import REPORT, observations, read_model, report, rules

CLI = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")


class Inventory(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.model = read_model()
        cls.including_trials = read_model(include_trials=True)
        cls.files = examples()

    def test_reviewed_observations_and_format(self):
        previous = REPORT.read_text(encoding="utf-8").splitlines(keepends=True)
        current = report(self.model, self.files, including_trials=self.including_trials).splitlines(keepends=True)
        diff = "".join(unified_diff(previous, current, "reviewed", "observed", n=1))
        if diff:
            self.fail("Review the NCF or SDK change before running report.py --write\n" + diff)

    def test_checked_in_python_choices_follow_resolved_owners(self):
        self.assertEqual(choices.OUTPUT.read_text(encoding="utf-8"), choices.source(self.model),
                         "Review the change, run choices.py --write and rebuild the package")
        candidate = deepcopy(self.model)
        candidate["group"]["fields"]["blend-mode"]["values"].remove("pass-through")
        with self.assertRaisesRegex(ValueError, "DrawableBlend"):
            choices.source(candidate)
        candidate = deepcopy(self.model)
        candidate["sequence"]["fields"]["orient"]["values"].remove("auto")
        with self.assertRaisesRegex(ValueError, "Facing"):
            choices.source(candidate)

    def test_every_resolved_operation_keeps_a_public_example(self):
        self.assertSetEqual(set(rules(self.model)), observations(self.model, self.files))

    def test_trial_fields_on_existing_owners_stay_visible_and_uncredited(self):
        profile = rules(self.model).keys()
        full = rules(self.including_trials).keys()
        self.assertLess(profile, full)
        self.assertIn(("field", "camera.zoom"), profile)
        for key in [("element", "plane"), ("child", "scene/plane"),
                    ("field", "scene.meters-per-unit"), ("field", "camera.projection")]:
            self.assertIn(key, full - profile)

    def test_an_ordinary_track_does_not_cover_the_same_morph_target(self):
        xml = self.files["resize.nothing"]
        root = ET.fromstring(xml)
        del root.find(".//rect/morph-target").attrib["height"]
        revised = {**self.files, "resize.nothing": ET.tostring(root)}
        seen = observations(self.model, revised)
        self.assertIn(("track", "rect.height"), seen)
        self.assertIn(("morph", "rect.width"), seen)
        self.assertEqual(set(rules(self.model)) - seen, {("morph", "rect.height")})

    def test_installed_signatures_offer_the_same_choices_as_the_writer(self):
        page = n.Scene(120, 90, fps=24)
        edge = page.line((10, 40), (100, 40))
        ink = edge.stroke("red", width=3)
        group = page.group()
        driver = group.morph("expression")
        for method, argument, owner, field in [
            (edge.stroke, "cap", "stroke", "stroke-linecap"),
            (edge.stroke, "join", "stroke", "stroke-linejoin"),
            (ink.brush, "type", "brush", "type"),
            (page.path, "fill_rule", "path", "fill-rule"),
            (page.boolean, "operation", "boolean", "type"),
            (page.text, "direction", "text", "direction"),
            (edge.mask, "mode", "mask", "type"),
            (edge.attached, "orient", "shape", "orient"),
            (page.mesh, "blend_mode", "mesh", "blend-mode"),
            (driver.combine, "by", "combine", "by"),
            (group.follow, "axis", "follow", "axis"),
            (page.ik, "bend", "ik", "bend"),
        ]:
            with self.subTest(field=f"{owner}.{field}"):
                hint = get_type_hints(method)[argument]
                if type(None) in get_args(hint):
                    hint, = (option for option in get_args(hint) if option is not type(None))
                self.assertEqual(list(get_args(hint)), self.model[owner]["fields"][field]["values"])

    def test_owner_and_operation_matter_even_with_identical_names(self):
        page = n.Scene(120, 90, fps=24)
        panel = page.rect(at=(60, 45), width=10, height=20, fill="white")
        panel.width.linear([(0, 10), (24, 65)])
        original = page.freeze().ncf()
        moved = original.replace(b'attributeName="width"', b'attributeName="height"')
        first, second = (observations(self.model, {"card.nothing": xml}) for xml in (original, moved))
        self.assertEqual(first - second, {("track", "rect.width")})
        self.assertEqual(second - first, {("track", "rect.height")})
        self.assertIn(("field", "rect.height"), first)
        seen = observations(self.model, self.files)
        self.assertNotIn(("field", "span.value"), seen)
        self.assertIn(("track", "span.value"), seen)

    def test_unchanged_spellings_can_still_change_the_contract(self):
        candidate = deepcopy(self.model)
        blend = candidate["group"]["fields"]["blend-mode"]
        cap = candidate["stroke"]["fields"]["stroke-linecap"]
        slot = next(s for s in candidate["stroke"]["slots"] if "brush" in s["children"])
        blend["defaultValue"] = "pass-through"
        cap["keys"] = "Hold"
        slot["occurs"] = "0..1"
        old = rules(candidate)
        blend["defaultValue"] = "normal"
        del cap["keys"]
        slot["occurs"] = "0..*"
        new = rules(candidate)
        self.assertEqual({k for k in old if old[k] != new.get(k)}, {
            ("field", "group.blend-mode"), ("track", "stroke.stroke-linecap"),
            ("child", "stroke/brush"),
        })

    def test_regeneration_refuses_a_target_on_the_wrong_owner(self):
        files = {"bad.nothing": b'<scene><animate attributeName="width"/></scene>'}
        with self.assertRaisesRegex(ValueError, "scene.width"):
            report(self.model, files, including_trials=self.including_trials)

    def test_coverage_alone_cannot_detect_a_slipped_matte(self):
        main = self.files["main.nothing"]
        matte = ET.fromstring(main).find("group/mask/shape/sequence")
        self.assertEqual(matte.get("source-start"), "2/3s")  # 16 frames at 24 fps
        slipped = {**self.files, "main.nothing": main.replace(b'"2/3s"', b'"0s"')}
        self.assertNotEqual(slipped, self.files)
        self.assertEqual(observations(self.model, self.files), observations(self.model, slipped))


class Handoff(unittest.TestCase):
    def test_an_in_between_can_be_repaired_without_changing_the_endpoints_or_the_blink(self):
        page = n.Scene(160, 90, fps=24)
        head = page.group()
        turn = head.morph("turn", min=-1, max=1)
        blink = head.morph("blink")
        turn.weight.linear([(0, -1), (18, 1)])
        blink.weight.linear([(0, 0), (9, 1), (12, 0)])
        eye = head.ellipse(at=(80, 45), rx=14, ry=20, fill="white")
        eye.ry.target(blink, 1)
        eye.rx.target(turn, 6)
        stop = eye.rx.target(turn, 11, at=.5)
        first = page.freeze().ncf()
        with self.assertRaises(ValueError):
            stop.set(-3)
        self.assertEqual(page.freeze().ncf(), first)
        stop.set(9)
        revised = page.freeze().ncf()
        self.assertNotEqual(first, revised)
        self.assertEqual(first.replace(b'rx="11"', b'rx="9"'), revised)

    def test_rebind_changes_weights_without_moving_the_mesh_or_its_correction(self):
        page = n.Scene(80, 40, fps=24)
        rig = page.group()
        base, tip = rig.group(name="root"), rig.group(name="tip")
        move = rig.morph("move")
        tip.x.target(move, 8)
        decal = rig.mesh("tip.svg", points=[(0, 0), (40, 10), (0, 20)], triangles=[(0, 1, 2)])
        decal.points.target(move, [(0, 0), (35, 5), (0, 20)])
        binding = decal.skin(base, tip, weights=[(1, 0), (1, 0), (1, 0)])
        first = page.freeze().ncf()
        with self.assertRaises(ValueError):
            binding.rebind(base, tip, weights=[(1, 0), (0, 0), (1, 0)])
        self.assertEqual(page.freeze().ncf(), first)
        binding.rebind(base, tip, weights=[(1, 0), (0, 1), (1, 0)])
        before, after = ET.fromstring(first), ET.fromstring(page.freeze().ncf())
        rows = [tree.find(".//skin").attrib.pop("weights") for tree in (before, after)]
        self.assertNotEqual(*rows)
        self.assertEqual(ET.tostring(before), ET.tostring(after))

    def test_half_a_second_and_frame_twelve_coincide_only_at_24_fps(self):
        for fps in (24, 30):
            page = n.Scene(120, 90, fps=fps)
            dot = page.circle(at=(30, 45), r=6, fill="red")
            half = seconds(1, 2)
            keys = [(12, 30), (half, 72)]
            if fps == 24:
                before = page.freeze().ncf()
                with self.assertRaisesRegex(ValueError, "1/2s.*24 fps"):
                    dot.x.linear(keys, fill="freeze")
                self.assertEqual(before, page.freeze().ncf())
                continue
            motion = dot.x.linear(keys, fill="freeze")
            before = page.freeze().ncf()
            motion.set_key(at=half, value=84)
            after = page.freeze().ncf()
            self.assertIn(b'frame="12" value="30"', after)
            self.assertIn(b'time="1/2s" value="84"', after)
            self.assertEqual(before.replace(b'value="72"', b'value="84"'), after)

    def test_an_invalid_height_edit_does_not_move_the_baseline_or_change_width(self):
        page = n.Scene(120, 90, fps=24)
        bar = page.rect(at=(60, 78), width=16, height=10, anchor=(.5, 1), fill="white")
        bar.width.linear([(0, 16), (12, 24)])
        rise = bar.height.linear([(0, 10), (12, 46)])
        before = page.freeze().ncf()
        with self.assertRaisesRegex(ValueError, r"rect\.height.*12"):
            rise.set_key(frame=12, value=-1)
        self.assertEqual(page.freeze().ncf(), before)
        rise.set_key(frame=12, value=68)
        after = page.freeze().ncf()
        self.assertNotEqual(after, before)
        self.assertEqual(after, before.replace(b'value="46"', b'value="68"'))
        rect = ET.fromstring(after).find("shape/rect")
        self.assertEqual(float(rect.attrib["anchor-v"]), 1)
        self.assertEqual([track.get("attributeName") for track in rect], ["width", "height"])

    def test_a_failed_revision_preserves_the_previous_width_and_height(self):
        page = n.Scene(120, 90, fps=24)
        panel = page.rect(at=(60, 45), width=10, height=20, fill="white")
        width = panel.width.linear([(0, 10), (24, 65)])
        before = page.freeze()
        with self.assertRaisesRegex(ValueError, "width"):
            width.set_key(frame=24, value=-1)
        self.assertEqual(page.freeze().ncf(), before.ncf())
        width.set_key(frame=24, value=72)
        changed = page.freeze().ncf()
        self.assertNotEqual(changed, before.ncf())
        self.assertEqual(changed, before.ncf().replace(b'value="65"', b'value="72"'))
        self.assertEqual(ET.fromstring(changed).find("shape/rect").get("height"), "20")

    @unittest.skipUnless(CLI, "set NOTHING_BIN to check the delivered documents")
    def test_reader_accepts_the_whole_edit_and_rejects_a_duplicate_instant(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            files = examples()
            for name, data in files.items():
                (folder / name).write_bytes(data)
            command = [CLI, "check", folder / "main.nothing"]
            for name in files:
                if name.endswith(".nothing"):
                    with self.subTest(name=name):
                        subprocess.run([*command[:2], folder / name], stdout=subprocess.PIPE, check=True)
            ticket = folder / "ticket.nothing"
            height = files[ticket.name].replace(b'attributeName="width"', b'attributeName="height"', 1)
            self.assertNotEqual(height, files[ticket.name])
            ticket.write_bytes(height)
            subprocess.run(command, stdout=subprocess.PIPE, check=True)
            bad = files[ticket.name].replace(b'frame="8"', b'time="0s"', 1)
            self.assertNotEqual(bad, files[ticket.name])
            ticket.write_bytes(bad)
            result = subprocess.run(command, capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("preceding key", result.stderr)
