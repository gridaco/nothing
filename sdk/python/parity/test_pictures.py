"""Rebuild selected format cases from scratch and compare the native pictures."""

from fractions import Fraction
import json
import os
from pathlib import Path
from shutil import copyfile
import struct
import subprocess
from tempfile import TemporaryDirectory
import unittest
import wave

import nothing as n
from nothing import paint
from nothing.delivery import inspect
from nothing.animation import Spline, seconds
from nothing.timeline import Timeline


CASES = Path(__file__).resolve().parents[3] / "ncf/conformance"
INK = "#14120FFF"


def pictures(source, frames, output):
    subprocess.run([os.environ["N4_BIN"], "render", source, "--strict",
                    "--frames", ",".join(map(str, frames)), "--out", output],
                   stdout=subprocess.PIPE, check=True)
    receipt = json.loads((output / "receipt.json").read_bytes())
    return [(output / item["file"]).read_bytes() for item in receipt["frames"]]


@unittest.skipUnless(os.environ.get("N4_BIN"), "set N4_BIN on a Metal host")
class Pictures(unittest.TestCase):
    def test_an_earlier_disabled_track_can_outlast_the_last_row(self):
        film = Timeline(64, 36, fps=24)
        film.place("quiet.wav", track="A2", start=0, duration=72)
        film.track("A2", enabled=False)
        film.place("card.nothing", start=6, duration=18)
        card = n.Scene(64, 36, fps=24, background="red").freeze()
        self.assertEqual((film.duration, film.placements[-1].end), (72, 24))
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for name, data in film.files(drawings={"card.nothing": card}).items():
                (folder / name).write_bytes(data)
            with wave.open(str(folder / "quiet.wav"), "wb") as audio:
                audio.setnchannels(2)
                audio.setsampwidth(2)
                audio.setframerate(48_000)
                audio.writeframes(bytes(3 * 48_000 * 4))
            self.assertEqual(inspect(folder, executable=os.environ["N4_BIN"]).duration, 72)
            gap, start, last, cut, tail = pictures(folder, [5, 6, 23, 24, 71], folder / "out")
            self.assertTrue(gap == cut == tail and start == last and start != gap)
            result = subprocess.run(
                [os.environ["N4_BIN"], "render", folder, "--strict", "--frames", "72",
                 "--out", folder / "end"], capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("outside the source's picture interval", result.stderr)

    def test_fractional_cut_preserves_a_short_flash_between_scene_frames(self):
        # The brief flash lies between source frames 1 and 2 at 30 fps.
        # Rounding to either neighbor would miss it on the first film frame.
        scene = n.Scene(64, 36, fps=30, background="white")
        scene.background.hold([(seconds(1, 25), "red"), (seconds(1, 20), "white")])
        parent = Timeline(64, 36, fps=Fraction(24_000, 1001))
        child = Timeline(64, 36, fps=parent.fps)
        outer = parent.place("child", start=4, duration=2, source_start=1)
        inner = child.place("beam.nothing", start=0, duration=3)
        cue = inner.source_time(outer.source_time(4))
        self.assertEqual(cue, seconds(1001, 24_000))
        with TemporaryDirectory() as tmp:
            folder = Path(tmp) / "film"
            for name, data in parent.files(drawings={"beam.nothing": scene.freeze()},
                                           timelines={"child": child}).items():
                path = folder / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            frames = pictures(folder, [5, 4, 5], Path(tmp) / "frames")
            for i, color in enumerate(("white", "red")):
                page = n.Scene(64, 36, background=color)
                expected, = n.render(page.freeze(), frames=[0], executable=os.environ["N4_BIN"])
                self.assertTrue(frames[i] == expected, f"wrong exposure at {5-i}")
            self.assertEqual(frames[0], frames[2])

    def test_route_marker_follows_the_new_vertex_on_the_cut(self):
        page = n.Scene(160, 120, fps=24)
        old = [(12, 60), (36, 38)]
        new = [*old, (80, 60)]
        route = page.polyline(old)
        route.stroke("white", width=2)
        route.points.hold([(0, old), (12, new)], fill="freeze")
        stop = route.at_vertex(1)
        marker = stop.vertex.hold([(0, 1), (11, 1), (12, 2)], fill="freeze")
        stop.circle(at=(0, 0), r=4, fill="red")
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "route.nothing"
            path.write_bytes(page.freeze().ncf())
            actual = pictures(path, [12, 11, 12], Path(tmp) / "out")
            for i, points in enumerate((new, old)):
                control = n.Scene(160, 120)
                control.polyline(points).stroke("white", width=2)
                control.circle(at=points[-1], r=4, fill="red")
                expected, = n.render(control.freeze(), frames=[0], executable=os.environ["N4_BIN"])
                self.assertTrue(actual[i] == expected, "marker slipped off the last stop")
            self.assertTrue(actual[0] == actual[2])
            # A one-frame lead refers to a vertex that does not yet exist.
            approved = page.freeze()
            marker.set_key(frame=11, value=2)
            path.write_bytes(page.freeze().ncf())
            subprocess.run([os.environ["N4_BIN"], "check", path], check=True, capture_output=True)
            neighbors = pictures(path, [10, 12], Path(tmp) / "neighbors")
            self.assertTrue(neighbors == actual[1:])
            result = subprocess.run(
                [os.environ["N4_BIN"], "render", path, "--strict", "--frames", "11",
                 "--out", Path(tmp) / "early"], capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("vertex is outside the open contour", result.stderr)
            self.assertRegex(result.stderr, r"route.nothing:\d+:\d+ <group>")
            self.assertIn("frame 11", result.stderr)
            marker.set_key(frame=11, value=1)
            self.assertEqual(page.freeze(), approved)
            path.write_bytes(page.freeze().ncf())
            self.assertTrue(pictures(path, [12, 11, 12], Path(tmp) / "retry") == actual)

    def test_standalone_output_rounds_up_only_the_pixel_extent(self):
        drawing = n.Scene(120.25, 96.5, background="white").freeze()
        png, = n.render(drawing, frames=[0], executable=os.environ["N4_BIN"])
        self.assertEqual(struct.unpack(">II", png[16:24]), (121, 97))

    def test_one_reference_resolves_its_camera_in_two_viewports(self):
        card = n.Scene(fps=24, background="white")
        camera = card.camera("pan", center=(12, None))
        camera.center_y.hold([(4, 16), (8, 32)])
        card.circle(at=(12, 16), r=6, fill="red")
        frames = [4, 0, 8, 4]
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "card.nothing").write_bytes(card.freeze().ncf())
            for width, height in [(160, 90), (90, 160)]:
                page = n.Scene(width, height, fps=24)
                page.sequence("card.nothing", start=0, duration=12)
                path = folder / "parent.nothing"
                path.write_bytes(page.freeze().ncf())
                actual = pictures(path, frames, folder / str(width))
                # Without a center-y base the point stays at y=16 until the key.
                for i, y in enumerate((height // 2, 16)):
                    reference = n.Scene(width, height, background="white")
                    reference.circle(at=(width // 2, y), r=6, fill="red")
                    expected, = n.render(reference.freeze(), frames=[0], executable=os.environ["N4_BIN"])
                    self.assertTrue(actual[i] == expected, f"wrong center at {width} on frame {frames[i]}")
                self.assertTrue(actual[0] == actual[3])
                self.assertTrue(actual[1] == actual[2])

    def compare(self, page, fixture, frames, artwork=None):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            path = folder / "scene.nothing"
            path.write_bytes(page.freeze().ncf())
            if artwork:
                copyfile(CASES / artwork, folder / Path(artwork).name)
            expected = pictures(CASES / (fixture + ".nothing"), frames, folder / "format")
            actual = pictures(path, frames, folder / "python")
            self.assertEqual(len(expected), len(frames))
            for frame, a, b in zip(frames, expected, actual, strict=True):
                self.assertTrue(a == b, f"{fixture} differs at frame {frame}")
            if len(set(frames)) > 1:
                self.assertGreater(len(set(expected)), 1, "control should change")

    def test_fractional_anchor_and_fixed_gap_diverge_during_growth(self):
        page = n.Scene(112, 48, fps=24)
        for y, u, dx in [(4, 1.25, 0), (28, 1, -8)]:
            bar = page.rect(at=(96, y), width=32, height=16, anchor=(u, 0),
                            offset=(dx, 0), fill="#FF8040FF")
            bar.width.linear([(0, 32), (8, 64)], fill="freeze")
        self.compare(page, "boxed-geometry/clearance", [8, 0, 4, 8])

    def test_local_gradient_beside_an_ordered_paint_stack(self):
        page = n.Scene(208, 64, fps=24)
        ramp = paint.linear((24, 32), (80, 32), [(0, "#193661FF"), (1, "#4ABCC0FF")])
        badge = page.rect(at=(0, 0), anchor=(0, 0), offset=(8, 8), width=88, height=48,
                          radius=12, fill=ramp)
        badge.stroke("#122947FF", width=2)
        page.rect(at=(0, 0), anchor=(0, 0), offset=(112, 8), width=88, height=48,
                  radius=12, fill=["#193661FF", "#4ABCC080"])
        self.compare(page, "gradient-paint-stack", [0])

    def test_image_at_native_size_matches_the_reference_card_and_its_flat_mesh(self):
        page = n.Scene(128, 48, fps=24, background="white")
        postcard = paint.image("./card.jpg")
        for x in (32, 96):
            page.rect(at=(x, 24), width=64, height=48, fill=postcard)
        self.compare(page, "still-images/03-boundaries", [0], "still-images/card.jpg")

    def test_backdrop_sits_behind_fill_and_in_front_of_earlier_content(self):
        page = n.Scene(64, 32, fps=24, background="#000000FF")
        page.rect(at=(0, 0), anchor=(0, 0), offset=(20, 0), width=4, height=32, fill="white")
        pane = page.rect(at=(0, 0), anchor=(0, 0), offset=(10, 6), width=40, height=18, radius=3, fill="#3080C030")
        pane.backdrop_blur(3)
        pane.drop_shadow("red", dx=4, dy=2)
        page.rect(at=(0, 0), anchor=(0, 0), offset=(28, 0), width=2, height=32, fill="#FFFF00FF")
        self.compare(page, "backdrop/panel", [0])

    def test_filtered_pass_through_uses_an_isolated_input_even_at_zero(self):
        page = n.Scene(64, 32, fps=24, background="#0000FFFF")
        page.rect(at=(0, 0), anchor=(0, 0), offset=(32, 0), width=32, height=32, fill="white")
        first, second = page.group(), page.group()
        second.transform(blend_mode="pass-through")
        second.blur(0).sigma.linear([(0, 0), (4, 4)], fill="freeze")
        for group, y, height in [(first, 2, 6), (second, 14, 12)]:
            stripe = group.rect(at=(0, 0), anchor=(0, 0), offset=(8, y), width=48, height=height, fill="#FFFF00FF")
            stripe.transform(blend_mode="multiply")
        self.compare(page, "blending/source-filter", [4, 0, 2, 4])

    def test_switch_from_strip_to_scatter_on_the_same_line(self):
        page = n.Scene(300, 80, fps=24)
        line = page.line((20, 40), (220, 40))
        line.transform(at=(40, 0))
        brush = line.stroke(INK, width=20).brush("./box.svg", spacing=100)
        brush.type.hold([(0, "stretch"), (5, "scatter")], fill="freeze")
        self.compare(page, "brush-strokes/11-held-type", [5, 4, 0, 5], "brush-strokes/assets/box.svg")

    def test_seeded_variation_across_two_contours(self):
        page = n.Scene(260, 280, fps=24)
        ink = page.path("M60 80H160M60 200H160").stroke(INK, width=40)
        brush = ink.brush("./tip.svg", type="scatter", spacing=100)
        brush.size_variation.linear([(0, 0), (10, .75)], fill="freeze")
        brush.angle_variation.linear([(10, 0), (20, 90)], fill="freeze")
        brush.seed.hold([(21, 1701), (24, 4294967295), (28, 1701)])
        self.compare(page, "brush-strokes/16-seed-controls", [24, 0, 8, 15, 21, 28, 24], "brush-strokes/assets/tip.svg")

    def test_profile_scales_png_ink(self):
        page = n.Scene(240, 80, fps=24)
        ink = page.line((20, 40), (220, 40)).stroke(INK, width=40)
        ink.brush("./steps.png", widths=(.5, 1))
        self.compare(page, "brush-strokes/profile/03-tone", [0], "brush-strokes/tonal/assets/steps.png")

    def test_a_lap_past_the_seam(self):
        page = n.Scene(200, 200, fps=24)
        ink = page.circle(at=(100, 100), r=50).stroke(INK, width=20, end=1.25)
        ink.brush("./rise.svg")
        self.compare(page, "brush-strokes/loop/01-overlap", [0], "brush-strokes/loop/assets/rise.svg")

    def test_progressive_reveal_with_protected_bristles(self):
        page = n.Scene(380, 120, fps=24)
        stroke = page.line((40, 60), (340, 60)).stroke(INK, width=60, end=.04)
        stroke.end.linear([(0, .04), (4, .2), (24, 1)], fill="freeze")
        stroke.brush("./bristles.svg", type="stretch-progressive", slice=(0, 20))
        self.compare(page, "brush-strokes/17-progressive", [12, 0, 4, 24, 12], "brush-strokes/assets/bristles.svg")

    def test_eased_points_carry_a_rotating_bar_a_disc_and_a_dot(self):
        page = n.Scene(640, 360, fps=24, background="#101216FF")
        a, b = [(100, 300), (100, 100)], [(100, 300), (420, 180)]
        pole = page.polyline(a)
        pole.points.animate([(12, a), (48, b)], ease=Spline(.4, 0, .2, 1), fill="freeze")
        pole.stroke("#8A93A6FF", width=2)
        tip = pole.attached(vertex=1, orient="auto")
        bar = tip.rect(at=(0, 0), anchor=(0, 0), offset=(0, -10), width=80, height=20,
                       radius=6, fill="#4F8BFFFF")
        disc = bar.attached(u=1, v=.5).circle(at=(0, 0), r=26, fill="#FFC23DFF")
        disc.attached(along=.25).circle(at=(0, 0), r=7, fill="#FF5A36FF")
        self.compare(page, "attached-drawables/19-nested-hosts", [30, 0, 12, 16, 48, 30])

    def test_parent_vertex_and_source_translation_use_different_clocks(self):
        page = n.Scene(640, 360, fps=24, background="#101216FF")
        route = page.polyline([(80, 260), (320, 100), (560, 260)])
        route.stroke("#8A93A6FF", width=2)
        jump = route.attached(vertex=1).sequence(start=seconds(1, 2), duration=seconds(3, 2))
        jump.vertex.linear([(24, 1), (36, 2)], fill="freeze")
        dot = jump.content.circle(at=(0, 0), r=20, fill="#FF5A36FF")
        dot.y.linear([(0, 0), (12, -60)], fill="freeze")
        base = route.attached().sequence(start=0, duration=seconds(2))
        flag = base.content.circle(at=(0, 0), r=8, fill="#5AD1A6FF")
        flag.locate(u=1, v=1)
        self.compare(page, "attached-drawables/17-sequence", [30, 0, 11, 12, 18, 47, 30])

    def test_paint_order_ties_change_inside_the_sequence_one_frame_later(self):
        page = n.Scene(96, 48, fps=24, background="white")
        page.rect(at=(0, 0), offset=(40, 24), width=64, height=32, fill="red")
        clip = page.sequence(start=2, duration=5, source_start=seconds(1, 24))
        clip.order.linear([(2, -1), (6, 1)], fill="freeze")
        blue = clip.content.rect(at=(0, 0), offset=(56, 24), width=64, height=32, fill="#0000FFFF")
        blue.transform(order=100)
        stripe = clip.content.rect(at=(0, 0), offset=(76, 24), width=16, height=32, fill="#00FF00FF")
        stripe.transform(order=99)
        stripe.order.linear([(0, 99), (8, 101)], fill="freeze")
        self.compare(page, "draw-order/02-scopes", [5, 1, 2, 3, 4, 6, 5])

    def test_overlaps_repeats_and_release_at_exact_boundaries(self):
        page = n.Scene(144, 64, fps=24, background="white")
        wave = page.action("wave", duration=8)
        wave.play(start=4)
        wave.play(start=seconds(2, 3), rate=2, repeat=2, fill="freeze")
        one, two = page.group(), page.group()
        one.x.linear([(0, 0), (24, 24)], fill="freeze")
        wave.linear(one.x, [(0, 40), (8, 120)], fill="freeze", overlap=True)
        one.x.hold([(7, 12), (9, 12)], overlap=True)
        one.path("M0 8 L12 8 L12 20 L0 20 Z", fill="#000000FF")
        wave.linear(two.x, [(2, 40), (4, 60)], repeat=3)
        two.path("M0 36 L12 36 L12 48 L0 48 Z", fill="#000000FF")
        self.compare(page, "performances/01-actions", [20, 4, 6, 7, 9, 12, 16, 19, 24, 20])

    def test_fades_resolve_against_the_underlying_motion(self):
        page = n.Scene(96, 48, fps=24, background="white")
        reach = page.action("reach", duration=12)
        reach.play(start=4, fade_in=4, fade_out=4)
        hand, mark = page.group(), page.group(opacity=0)
        reach.hold(hand.x, [(0, 60), (12, 60)])
        hand.x.linear([(0, 0), (24, 24)], fill="freeze", overlap=True)
        hand.path("M0 8 L10 8 L10 16 L0 16 Z", fill="#000000FF")
        reach.hold(mark.opacity, [(0, 1), (12, 0)])
        mark.path("M40 28 L56 28 L56 40 L40 40 Z", fill="#000000FF")
        self.compare(page, "performances/04-interruption", [14, 3, 4, 6, 8, 12, 16, 14])

    def test_only_a_placement_backdrop_blurs_its_earlier_neighbor(self):
        page = n.Scene(32, 32, fps=24, background="#000000FF")
        page.rect(at=(0, 0), anchor=(0, 0), width=32, height=16, fill="white")
        page.sequence("window.nothing", at=(0, 10), start=0, duration=2)
        pane = page.sequence("window.nothing", at=(16, 10), start=1, duration=1)
        pane.mask().rect(at=(0, 0), anchor=(0, 0), width=12, height=12)
        pane.backdrop_blur(2)
        self.compare(page, "backdrop/scopes", [1, 0, 1], "backdrop/window.nothing")

    def test_clip_reads_invisible_mesh_ink_across_group_boundaries(self):
        page = n.Scene(64, 64, fps=24, background="#3388AAFF")
        points = [(0, 0), (20, 0), (20, 20), (0, 20)]
        faces = [(0, 1, 2), (0, 2, 3)]
        skin = page.mesh("half.png", name="skin", points=points, triangles=faces, at=(10, 20), opacity=0)
        swatch = page.rect(at=(0, 0), width=60, height=60, offset=(30, 30),
                           fill=paint.solid("red", blend_mode="multiply"))
        swatch.transform(blend_mode="pass-through")
        swatch.clip(skin)
        edge = page.mesh("half.png", name="edge", points=points, triangles=faces, at=(10, 42), opacity=0)
        layer = page.group(at=(4, 0), opacity=.5)
        layer.clip(edge)
        band = layer.group().rect(at=(0, 0), width=48, height=20, offset=(24, 52), fill="red")
        band.transform(blend_mode="screen")
        self.compare(page, "clips/03-pass-through", [0], "clips/half.png")

    def test_released_inner_size_returns_to_the_moving_parent(self):
        def title(*, override):
            page = n.Scene(160, 80, fps=24, background=INK)
            line = page.text("A", at=(10, 52), font="Arial", size=18, fill="white")
            run = line.span("B", weight=700)
            run.size.linear([(0, 16), (12, 28)], fill="freeze")
            letter = run.span("C", fill="red")
            if override:
                letter.size.hold([(4, 40), (8, 40)])
            return page

        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            frames = [8, 3, 4, 7, 12, 8]
            results = []
            for name, override in [("normal", False), ("accent", True)]:
                source = folder / (name + ".nothing")
                source.write_bytes(title(override=override).freeze().ncf())
                results.append(pictures(source, frames, folder / name))
            base, accent = results
            self.assertEqual(len(set(base)), 5)
            self.assertEqual([f for f, a, b in zip(frames, base, accent, strict=True) if a != b],
                             [4, 7])

    def test_held_modes_match_independently_authored_static_masks(self):
        def matte(mode=None):
            page = n.Scene(64, 48, fps=24, background=INK)
            layer = page.group()
            mask = layer.mask(mode=mode or "alpha")
            mask.circle(at=(32, 24), r=16, fill="#FF000080")
            if mode is None:
                mask.mode.hold([(0, "alpha"), (4, "luminance"), (8, "geometry")], fill="freeze")
            layer.rect(at=(32, 24), width=64, height=48, fill="white")
            return page.freeze().ncf()

        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            source = folder / "card.nothing"
            controls = []
            for mode in ("alpha", "luminance", "geometry"):
                source.write_bytes(matte(mode))
                controls.extend(pictures(source, [0], folder / mode))
            self.assertEqual(len(set(controls)), 3)
            source.write_bytes(matte())
            frames = [8, 3, 4, 7, 0, 8]
            result = pictures(source, frames, folder / "animated")
            self.assertTrue(result == [controls[f // 4] for f in frames])


    def test_in_between_on_one_field_leaves_the_other_curve_linear(self):
        page = n.Scene(200, 100, fps=24, background="white")
        rig = page.group()
        stretch = rig.morph("stretch")
        stretch.weight.hold([(0, .25), (1, .5), (2, .75), (3, 1), (4, 1.25), (5, -.125)],
                            fill="freeze")
        path = rig.path("M20 20L60 20L60 80L20 80Z", fill="#000000FF")
        path.d.target(stretch, "M20 20L140 20L140 80L20 80Z")
        path.d.target(stretch, "M20 20L120 20L120 80L20 80Z", at=.5)
        bar = rig.rect(at=(0, 0), offset=(20, 86), width=20, height=8, anchor=(0, 0),
                       fill="#000000FF")
        bar.width.target(stretch, 100)
        bar.offset_x.target(stretch, 60)
        bar.width.target(stretch, 80, at=.5)
        self.compare(page, "shape-keys/04-inbetween", [1, 0, 2, 3, 4, 5, 1])

    def test_joint_angle_corrects_a_skinned_path(self):
        page = n.Scene(200, 100, fps=24, background="white")
        upper = page.group(name="upper")
        lower = upper.group(name="fore", pivot=(100, 30))
        lower.rotation.hold([(0, 0), (1, 45), (2, 90), (3, 120), (4, -45)], fill="freeze")
        arm = page.group()
        elbow = arm.morph("elbow")
        elbow.drive_angle(upper, lower, [(0, 0), (90, 1)])
        bar = arm.path("M40 20L100 20L160 20L160 40L100 40L40 40Z", fill="#000000FF")
        bar.skin(upper, lower, weights=[(1, 0), (.5, .5), (0, 1), (0, 1), (.5, .5), (1, 0)])
        bar.d.target(elbow, "M40 20L100 10L160 20L160 40L100 40L40 40Z")
        self.compare(page, "correctives/03-elbow", [2, 4, 0, 1, 3, 2])

    def test_corrective_reads_solved_ik_even_without_rotation_keys(self):
        page = n.Scene(200, 100, fps=24, background="white")
        hips = page.group(name="hips")
        thigh = hips.group(name="thigh", pivot=(60, 20))
        thigh.path("M54 20L66 20L66 50L54 50Z", fill="#000000FF")
        shin = thigh.group(name="shin", pivot=(60, 50))
        shin.path("M54 50L66 50L66 80L54 80Z", fill="#000000FF")
        goal = page.group(name="foot", pivot=(60, 80))
        goal.x.hold([(0, 0), (1, 30), (2, 0)], fill="freeze")
        goal.y.hold([(0, 0), (1, -30), (2, -8.038476)], fill="freeze")
        hips.ik((thigh, shin), tip=(60, 80), target=goal, bend="cw")
        dial = page.group()
        knee = dial.morph("knee")
        knee.drive_angle(thigh, shin, [(-90, 1), (0, 0)])
        bar = dial.path("M150 70L160 70L160 90L150 90Z", fill="#000000FF")
        bar.d.target(knee, "M150 70L190 70L190 90L150 90Z")
        self.compare(page, "ik/06-corrective", [1, 0, 2, 1])

    def test_skinned_mesh_points_inside_a_warp(self):
        page = n.Scene(112, 40, fps=24, background="white")
        rig = page.group()
        pull = rig.morph("pull")
        pull.weight.linear([(0, 0), (4, 1)], fill="freeze")
        root, tip = rig.group(name="fixed"), rig.group(name="tip")
        tip.x.target(pull, 8)
        grid = rig.warp(width=56, height=40, columns=1, rows=1,
                        points=[(0, 0), (112, 0), (0, 40), (112, 40)])
        tile = grid.mesh("half.png", at=(8, 10), points=[(0, 0), (20, 0), (20, 20), (0, 20)],
                         triangles=[(0, 1, 2), (0, 2, 3)])
        tile.points.target(pull, [(0, 0), (32, 0), (32, 20), (0, 20)])
        tile.skin(root, tip, weights=[(1, 0), (0, 1), (0, 1), (1, 0)])
        self.compare(page, "painted-meshes/05-skinned", [2, 1, 0, 4, 2], "painted-meshes/half.png")

    def test_morph_and_bone_springs_can_seek_back_into_a_step(self):
        for using_morph in (False, True):
            page = n.Scene(200, 100, fps=24, background="white")
            base = page.group(name="base")
            bob = base.group(name="bob", pivot=(100, 20))
            bob.path("M94 20L106 20L106 80L94 80Z", fill="#000000FF")
            if using_morph:
                head = base.morph("head", min=0, max=1)
                head.weight.hold([(0, 0), (1, 1), (48, 1)], fill="freeze")
                swing = base.morph("swing")
                base.morph_spring([swing], inputs=[head.input(x=24)],
                                  frequency=2, damping=.2, reach=48)
                bob.rotation.target(swing, 1)
                case = "physics/01-step"
            else:
                base.x.hold([(0, 0), (1, 24), (48, 24)], fill="freeze")
                base.spring([bob], frequency=2, damping=.2, reach=48)
                case = "springs/01-step"
            self.compare(page, case, [8, 0, 1, 5, 14, 24, 8])

    def test_sequence_delay_and_constant_parameter_share_one_performance(self):
        page = n.Scene(200, 100, fps=24, background="white")
        page.sequence("step.nothing", start=0, duration=48)
        twin = page.sequence("step.nothing", at=(100, 0), start=0, duration=48)
        twin.delay("step", frames=6)
        twin.parameter("blink", 1)
        self.compare(page, "performances/02-pair", [8, 0, 1, 6, 7, 22, 8],
                     "performances/placed/step.nothing")

    def test_pose_crossfades_both_parts_of_a_single_choice(self):
        page = n.Scene(120, 60, fps=24, background="white")
        rig = page.group()
        arm = rig.morph("arm")
        arm.weight.hold([(0, 0), (24, 1), (48, 2)], fill="freeze")
        a, b, tip, c = [rig.group(name=name) for name in ("a", "b", "b-tip", "c")]
        a.rect(at=(30, 30), width=40, height=40, fill="red")
        b.rect(at=(50, 30), width=40, height=40, fill="#0000FFFF")
        tip.rect(at=(90, 30), width=20, height=20, fill="#0000FFFF")
        c.rect(at=(108, 30), width=16, height=40, fill="#000000FF")
        rig.pose(arm, parts=[a, (b, tip), c], fade=seconds(1, 2))
        self.compare(page, "poses/01-fade", [30, 0, 23, 24, 36, 48, 30])


    def test_repeated_operands_preserve_product_and_minimum(self):
        page = n.Scene(200, 100, fps=24, background="white")
        rig = page.group()
        p, q = rig.morph("p"), rig.morph("q")
        p.weight.hold([(0, 1), (1, .5), (2, 1.5), (3, 1), (4, .25)], fill="freeze")
        q.weight.hold([(0, .5), (1, .5), (2, .5), (3, 1), (4, 1.5)], fill="freeze")
        both, low, squared = rig.morph("pq"), rig.morph("low"), rig.morph("pp")
        both.combine([p, q], by="product")
        low.combine([p, q], by="min")
        squared.combine([p, p], by="product")
        for y, control in [(5, both), (40, low), (75, squared)]:
            bar = rig.path(f"M20 {y}L60 {y}L60 {y+20}L20 {y+20}Z", fill="#000000FF")
            bar.d.target(control, f"M20 {y}L140 {y}L140 {y+20}L20 {y+20}Z")
        self.compare(page, "correctives/05-combine", [4, 0, 1, 2, 3, 4])

    def test_helpers_read_the_solved_ankle_and_follow_on_selected_axes(self):
        page = n.Scene(200, 144, fps=24, background="white")
        hips = page.group(name="hips")
        hips.x.linear([(0, 0), (1, 10)], fill="freeze")
        thigh = hips.group(name="thigh", pivot=(60, 20))
        shin = thigh.group(name="shin", pivot=(60, 50))
        ankle = shin.group(name="ankle", pivot=(60, 80))
        ankle.path("M60 80L68 80L68 86L60 86Z", fill="#000000FF")
        foot = page.group(name="foot", pivot=(60, 80))
        foot.x.linear([(0, 0), (1, 40)], fill="freeze")
        foot.y.linear([(0, 0), (1, -30)], fill="freeze")
        hips.ik((thigh, shin), target=foot, tip=(60, 80), bend="cw")
        floor = page.group(pivot=(60, 92), rotation=90)
        shadow = floor.group(name="shadow", pivot=(60, 92), rotation=-90)
        shadow.follow(ankle, axis="x")
        shadow.path("M50 90L70 90L70 96L50 96Z", fill="#000000FF")
        ball = page.group(name="ball", pivot=(140, 30))
        ball.x.linear([(0, 30), (1, 0)], fill="freeze")
        ball.y.linear([(0, 0), (1, 30), (2, 0)], fill="freeze")
        torso = page.group(name="torso", pivot=(140, 30))
        torso.rotation.linear([(0, 0), (1, 90)], fill="freeze")
        arrow = torso.group(pivot=(140, 30), rotation=30)
        arrow.aim(ball)
        arrow.path("M140 30L160 30L160 36L140 36Z", fill="#000000FF")
        hand = page.group(name="hand", pivot=(20, 124))
        hand.x.linear([(0, -10), (1, 0), (3, 40), (4, 50)], fill="freeze")
        hand.y.linear([(1, 0), (2, -20), (3, 0)], fill="freeze")
        cup = page.group(name="cup", pivot=(20, 124))
        cup.x.hold([(0, 0), (3, 40)], fill="freeze")
        cup.follow(hand, mix=0).mix.hold([(1, 1), (3, 0)], fill="freeze")
        cup.path("M20 124L32 124L30 136L22 136Z", fill="#000000FF")
        self.compare(page, "performances/03-helpers", [2, 0, 1, 3, 4, 2])

    def test_delaying_wrens_waves_preserves_the_existing_foot_plant(self):
        original = CASES.parents[1] / "n4/examples/wren/wren.nothing"
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            copyfile(original, folder / "wren.nothing")
            scene = n.Scene(720, 1080, fps=24)
            actor = scene.sequence("./wren.nothing", start=0, duration=288)
            actor.delay("wave", seconds=seconds(1, 4))
            edit = folder / "retake.nothing"
            edit.write_bytes(scene.freeze().ncf())
            frames = [210, 26, 94, 210]
            first = pictures(original, frames, folder / "original")
            after = pictures(edit, frames, folder / "delayed")
            self.assertTrue(first[1] == after[1])
            self.assertTrue(first[0] != after[0] and first[2] != after[2])
            self.assertTrue(after[0] == after[-1])
            self.assertEqual(original.read_bytes(), (folder / "wren.nothing").read_bytes())
