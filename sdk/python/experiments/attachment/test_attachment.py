"""Source handoff, ownership and refusal cases for the internal mesh-point trial."""

import os
from pathlib import Path
import re
import tempfile
import unittest
from unittest.mock import patch
from xml.etree import ElementTree as ET

from experiments.attachment import map_case, triangle
from nothing.editor import ConcurrentEditError, NativeError, Project
from experiments.attachment._attachment import AttachmentError, bind, bindings, rebind
from experiments.attachment._pin_math import Motion, locate, solve


BINARY = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or str(Path(__file__).resolve().parents[4] / "runtime/target/debug/nothing")


class GeometryTests(unittest.TestCase):
    def test_both_windings_carry_the_same_corner_motion(self):
        raw = ((0, 0), (12, 0), (0, 12))
        for tri in ((0, 1, 2), (1, 0, 2)):
            pin = locate(raw, tri, (3, 6))
            self.assertEqual(pin.weights, (.25, .25, .5))
            self.assertEqual(pin.displacement(raw, (*raw[:2], (-3, 8))), (-1.5, -2))

    def test_triangle_order_cannot_choose_between_overlapping_drawings(self):
        corners = ((0, 0), (1, 0), (0, 1), (1, 1))
        for indices, uv, reason in [
            ((0, 1, 2, 1, 3, 2), (.5, .5), "Ambiguous"),
            ((0, 1, 2, 2, 1, 0), (.2, .2), "Ambiguous"),
            ((0, 0, 2), (.2, .2), "Degenerate"),
            ((0, 1, 2), (.8, .8), "outside"),
            ((0, 1, 4), (.2, .2), "indices"),
        ]:
            with self.subTest(indices=indices), self.assertRaisesRegex(AttachmentError, reason):
                locate(corners, indices, uv)

    def test_absolute_targets_use_placement_and_both_displacements_once(self):
        # A shared translation cancels. A constant fitting morph needs no special name.
        host = Motion((8, 7), {"pan": (6, -1), "pose": (2, 3)})
        child = Motion((4, 2), {"pan": (6, -1), "pose": (3, -2), "curl": (3, 1)})
        self.assertEqual(solve(host, child, (-1, 2)),
                         ((3, 7), {"pan": (3, 7), "pose": (2, 12), "curl": (0, 6)}))


class HandoffTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        triangle.write(self.folder)
        self.file = self.folder / "start.nothing"

    def open(self, text=None):
        if text is not None:
            self.file.write_bytes(text.encode())
        return Project.open(self.file, n4=BINARY).scene(self.file.name)

    def register(self, text=None, **options):
        scene = self.open(text)
        proposal = bind(scene, triangle.HOST, triangle.FOLLOWER, **options)
        self.assertEqual(scene.source.encode(), self.file.read_bytes())
        self.assertTrue(proposal.save(scene))
        return self.open()

    def test_registration_preserves_crlf_comments_namespace_and_the_entire_illustration(self):
        source = (triangle.START.replace("<scene ", "<scene xmlns:pin='urn:artist' ")
                  .replace('<mesh id="charm"', """<!-- 손 · > -->\n    <mesh pin:host="original" id='charm'""")
                  .replace("\n", "\r\n"))
        saved = self.register(source).source
        prefix, rest = source.split("<mesh pin:host", 1)
        tail, end = rest.split("</mesh>", 1)
        self.assertTrue(saved.startswith(prefix))
        self.assertIn("<mesh pin:host" + tail + "</mesh>", saved)
        self.assertTrue(saved.endswith(end))
        self.assertNotIn("\n", saved.replace("\r\n", ""))
        self.assertEqual(ET.fromstring(saved).find(".//mesh[@id='charm']").get("{urn:artist}host"), "original")

    def test_rebind_twice_changes_only_generated_attributes_and_never_accumulates(self):
        original = self.register().source
        self.assertEqual(bindings(self.open())["attach-charm"]["host-uv"], "3,6")
        changed = triangle.edit(original).replace("pin:", "p:").replace("xmlns:pin", "xmlns:p")
        for drawing, x, y in [("-3,8", "-1.5", "-2"), ("2,10", "1", "-1")]:
            changed = changed.replace("12,0 -3,8", "12,0 " + drawing)
            scene = self.open(changed)
            proposal = rebind(scene)
            self.assertEqual(self.file.read_bytes(), changed.encode())
            self.assertIn(f'translate-x="{x}" translate-y="{y}"', proposal.diff())
            self.assertTrue(proposal.save(scene))
            def normalized(text):
                return re.sub(
                    r'p:output="[^"]+"|<morph-target morph="lean" translate-x="[^"]+" translate-y="[^"]+"',
                    "*", text)
            self.assertEqual(normalized(scene.source), normalized(changed))
            changed = scene.source
            self.assertIn("Keep this key brighter", changed)
            self.assertIn('value="1"', changed)
            same = self.open()
            with patch("nothing.editor.os.replace") as replace:
                self.assertFalse(rebind(same).save(same))
                replace.assert_not_called()
            self.assertEqual(self.file.read_bytes(), changed.encode())

    def test_a_moving_pin_and_static_artist_offset_survive_a_shared_pan(self):
        map_case.write(self.folder)
        scene = self.open()
        proposal = bind(scene, map_case.HOST, map_case.FOLLOWER, content="pin", offset=(3, -2))
        self.assertTrue(proposal.save(scene))
        changed = map_case.edit(scene.source).replace('<group id="pin">', '<group id="pin" translate-x="4">')
        scene = self.open(changed)
        rebind(scene).save(scene)
        saved = ET.fromstring(scene.source)
        group = saved.find(".//group[@id='attach-ticket']")
        self.assertEqual(group.get("translate-x"), "3")
        self.assertEqual(group.get("translate-y"), "-2")
        self.assertEqual(group.find("group").get("translate-x"), "4")
        self.assertEqual([(t.get("morph"), t.get("translate-x"), t.get("translate-y"))
                          for t in group.findall("morph-target")], [("fold", "-37", "14"), ("lift", "-5", "10")])
        self.assertIn('order="1"', scene.source)
        self.assertFalse(rebind(scene).save(scene))

    def test_shared_slider_already_moves_its_shadow_and_preserves_swing(self):
        map_case.write(self.folder)
        art = map_case.edit(self.open().source).replace('<group id="pin">', '''<group id="pin">
      <morph-target morph="fold" translate-x="-10"/>
      <mesh href="ticket.svg" order="-1" points="0,0 4,0 0,4" triangles="0 1 2" opacity="0.3"/>''')
        scene = self.open(art)
        bind(scene, map_case.HOST, map_case.FOLLOWER, content="pin").save(scene)
        self.assertIn('morph="fold" translate-x="-30" translate-y="16"', scene.source)
        self.assertIn(art[art.index('<group id="pin">'):art.index('    </group>')], scene.source)
        self.assertFalse(rebind(scene).save(scene))
        self.refuse(scene.source.replace('translate-x="-10"', 'translate-x="-7"'), "shared controls")

    def test_receiver_can_redraw_both_meshes_retime_lift_and_reformat(self):
        # Replay the edits and predictions of an independent agent given only the map and its media.
        map_case.write(self.folder)
        scene = self.open()
        bind(scene, map_case.HOST, map_case.FOLLOWER, content="pin").save(scene)
        edited = (scene.source
                  .replace('morph="fold" points="0,0 256,0', 'morph="fold" points="0,0 210,34')
                  .replace('morph="lift" points="0,0 160,0 160,64 0,64"',
                           'morph="lift" points="0,0 150,-50 170,10 20,60"')
                  .replace('frame="10" value="0"', 'frame="7" value="0"')
                  .replace('<morph id="lift"', '<!-- Overlap the fold. -->\n    <morph id="lift"')
                  .replace(' triangles="0 1 4', '\n          triangles="0 1 4'))
        scene = self.open(edited)
        expected = (edited.replace('morph="fold" translate-x="0" translate-y="0"',
                                   'morph="fold" translate-x="-23" translate-y="17"')
                    .replace('morph="lift" translate-x="0" translate-y="0"',
                             'morph="lift" translate-x="-8.5" translate-y="9.5"'))
        rebind(scene).save(scene)
        digest = r'pin:output="[0-9a-f]{64}"'
        self.assertEqual(re.sub(digest, "", scene.source), re.sub(digest, "", expected))
        self.assertFalse(rebind(scene).save(scene))

    def test_fitted_nonzero_basis_and_a_product_need_no_reserved_control_names(self):
        art = triangle.START.replace('<mesh id="fabric"', '''<morph id="rest" weight="1"/>
    <morph id="detail"><combine by="product" morphs="lean lean"/></morph>
    <mesh id="fabric" x="4"''').replace(
            '<morph-target morph="lean" points="0,0 12,0 0,12"/>', '''
      <morph-target morph="rest" points="1,2 13,2 1,14"/>
      <morph-target morph="detail" points="0,0 12,0 -3,8"/>''')
        saved = self.register(art)
        # Rest at x=4. The detail moves the selected point by (-1.5,-2).
        self.assertIn('morph="rest" translate-x="5" translate-y="2"', saved.source)
        self.assertIn('morph="detail" translate-x="2.5" translate-y="-2"', saved.source)
        self.assertFalse(rebind(saved).save(saved))

    def test_a_shared_warp_requires_explicit_local_space_and_independent_warps_are_refused(self):
        warp = '<warp x="0" y="0" width="20" height="20" columns="1" rows="1">'
        art = triangle.START.replace('<mesh id="fabric"', warp + '<mesh id="fabric"')
        art = art.replace('  </group>', '    </warp>\n  </group>')
        with self.assertRaisesRegex(AttachmentError, "warp space"):
            self.register(art)
        scene = self.register(art, before_warp=True)
        self.assertFalse(rebind(scene).save(scene))
        self.refuse(scene.source.replace('</mesh>', '</mesh></warp>' + warp, 1), "parent space")

    def refuse(self, text, reason):
        scene = self.open(text)
        with self.assertRaisesRegex(AttachmentError, reason):
            rebind(scene)
        self.assertEqual(self.file.read_bytes(), text.encode())
        self.assertEqual(scene.source, text)

    def test_foreign_edits_and_incomplete_registrations_do_not_become_sdk_output(self):
        saved = self.register().source
        for edit, reason in [
            (saved.replace('pin:host="fabric"', ''), "incomplete"),
            (saved.replace('pin:host-uv="3,6"', 'pin:host-uv="3,5"'), "registration changed"),
            (saved.replace('id="fabric"', 'id="missing"'), "fabric"),
            (saved.replace('id="charm"', 'id="missing"'), "charm"),
            (saved.replace('morph="lean" translate-x="0"', 'morph="lean" translate-x="8"'), "generated"),
            (saved.replace('id="attach-charm"', 'id="attach-charm" opacity="1"'), "generated"),
            (saved.replace('      <morph-target morph="lean" translate-x="0" translate-y="0"/>', ''), "generated"),
            (saved.replace('      <morph-target morph="lean" points="0,0 12,0 0,12"/>', ''), "controls"),
            (saved.replace('triangles="0 1 2"', 'triangles="0 2 1"', 1), "topology"),
            (saved.replace("0,0 3,0 0,3", "0,0 4,0 0,3"), "topology"),
            (saved.replace("0,0 3,0 0,3", "0,0 1,1 2,2"), "Degenerate"),
            (saved.replace('triangles="0 1 2"', 'triangles="0 1 2 2 1 0"', 1), "Ambiguous"),
            (saved.replace('    <mesh id="fabric"', '''    <spring bones="attach-charm" frequency="2" damping="0.2" reach="48"/>
    <mesh id="fabric"'''), "bone"),
            (re.sub(r'\s+(?:xmlns:pin|pin:[\w-]+)="[^"]*"', '', saved), "0 bindings"),
        ]:
            with self.subTest(reason=reason):
                self.refuse(edit, reason)

    def test_unique_binding_selection_is_required_when_two_followers_share_a_host(self):
        other = '<mesh id="second" href="half.png" points="0,0 3,0 0,3" triangles="0 1 2"/>'
        scene = self.register(triangle.START.replace('  </group>', other + '\n  </group>'))
        with self.assertRaisesRegex(AttachmentError, "already attached"):
            bind(scene, triangle.HOST, triangle.FOLLOWER)
        bind(scene, triangle.HOST, ("second", (1, 1))).save(scene)
        self.refuse(scene.source, "2 bindings")
        self.assertFalse(rebind(self.open(), follower="second").save(scene))

    def test_unrelated_coordinate_spaces_and_inbetweens_refuse_before_registration(self):
        art = triangle.START.replace('<mesh id="charm"', '<group id="art" rotate="15"><mesh id="charm"')
        art = art.replace('  </group>', '    </group>\n  </group>')
        scene = self.open(art)
        for owner, reason in [(None, "parent space"), ("art", "translations")]:
            with self.assertRaisesRegex(AttachmentError, reason):
                bind(scene, triangle.HOST, triangle.FOLLOWER, content=owner)
        self.assertEqual(self.file.read_bytes(), art.encode())
        art = triangle.START.replace('<morph-target morph="lean"', '''<morph-target morph="lean" at="0.5" points="0,0 12,0 0,10"/>
      <morph-target morph="lean"''')
        with self.assertRaisesRegex(AttachmentError, "target at 1"):
            self.register(art)
        self.assertEqual(self.file.read_bytes(), art.encode())

    def test_pending_and_concurrent_edits_cannot_hide_in_a_preview(self):
        scene = self.register()
        preview = rebind(scene)
        scene.source = triangle.edit(scene.source)
        with self.assertRaisesRegex(ConcurrentEditError, "pending"):
            rebind(scene)
        with self.assertRaisesRegex(ConcurrentEditError, "stale"):
            preview.save(scene)
        scene.write()
        patch = rebind(scene)
        winner = scene.source + "<!-- another author -->\n"
        self.file.write_bytes(winner.encode())
        with self.assertRaises(ConcurrentEditError):
            patch.save(scene)
        self.assertEqual(scene.source, patch.original)
        self.assertEqual(self.file.read_bytes(), winner.encode())
        newer = self.open()
        newer.source = patch.original
        with self.assertRaisesRegex(ConcurrentEditError, "stale"):
            patch.save(newer)
        self.assertEqual(self.file.read_bytes(), winner.encode())

    def test_candidate_is_validated_in_its_project_before_preview_and_again_on_save(self):
        scene = self.open()
        with patch.object(scene.project, "_run", side_effect=NativeError("bad candidate")):
            with self.assertRaises(NativeError):
                bind(scene, triangle.HOST, triangle.FOLLOWER)
        preview = bind(scene, triangle.HOST, triangle.FOLLOWER)
        with patch.object(scene.project, "_run", side_effect=NativeError("project changed")):
            with self.assertRaises(NativeError):
                preview.save(scene)
        self.assertEqual(self.file.read_bytes(), triangle.START.encode())
        self.assertEqual(scene.source, triangle.START)
