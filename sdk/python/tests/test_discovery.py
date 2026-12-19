"""The installed guide is itself the starter script."""

from contextlib import chdir, redirect_stdout
from io import StringIO
from pathlib import Path
import runpy
import sys
from tempfile import TemporaryDirectory
from textwrap import dedent
from unittest import TestCase
from unittest.mock import patch
from xml.etree import ElementTree as ET

import nothing


class DiscoveryTests(TestCase):
    def test_property_help_is_specific_to_the_declaring_handle(self):
        scene = nothing.Scene(160, 90, fps=24)
        oval = scene.ellipse(at=(30, 40), rx=10, ry=6)
        self.assertIn("Horizontal radius", type(oval).rx.__doc__)
        self.assertIn("Vertical radius", type(oval).ry.__doc__)
        self.assertIn("fraction of height", type(oval).anchor_v.__doc__)
        self.assertIn("translation", type(oval).x.__doc__)
        oval.ry.linear([(0, 6), (4, 12)])
        self.assertIn(b'attributeName="ry"', scene.freeze().ncf())

    def test_import_and_printed_guide_show_where_to_start_and_how_to_revise_spacing(self):
        intro = nothing.__doc__
        self.assertIn('metadata("libnothing")["Description"]', intro)
        self.assertIn("Scene", nothing.Drawing.__doc__)
        namespace = {}
        exec(dedent(intro.split("\n\n")[1]), namespace)
        scene = namespace["scene"]
        first = namespace["drawing"]
        self.assertIsInstance(first, nothing.Drawing)
        output = StringIO()
        with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
            runpy.run_module("nothing", run_name="__main__")
        guide = output.getvalue()
        self.assertIn("spacing=30", guide)
        self.assertIn("at=seconds(1, 2)", guide)
        snippet = "\n".join(
            s.strip() for s in guide.splitlines()
            if s.strip().startswith(("stroke = ", "brush = ", "brush.spacing."))
        )
        exec(snippet, namespace)
        self.assertNotIn(b"<brush", first.ncf())
        brush = ET.fromstring(scene.freeze().ncf()).find(".//brush")
        self.assertEqual(brush.get("spacing"), "60")
        self.assertEqual(brush.find("animate")[1].get("value"), "40")

    def test_route_help_distinguishes_authoring_pairs_from_frame_requests(self):
        scene = nothing.Scene(160, 90, fps=24)
        line = scene.polyline([(20, 60), (80, 30), (140, 60)])
        for method in (scene.polyline, line.set_points, line.x.linear, line.x.animate):
            with self.subTest(method=method.__name__):
                help_text = method.__doc__
                self.assertIn("list or tuple", help_text)
                self.assertIn("pair", help_text)
        self.assertIn("stroke", scene.polyline.__doc__)
        self.assertIn("set_key", line.x.linear.__doc__)
        self.assertIn('fill="freeze"', line.x.linear.__doc__)
        for method in (nothing.Source.request, nothing.render):
            self.assertIn("UserList", method.__doc__)
            self.assertIn("iterator", method.__doc__)

    def test_printed_rig_examples_run_and_revise_the_halfway_target(self):
        output = StringIO()
        with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
            runpy.run_module("nothing", run_name="__main__")
        guide = output.getvalue()
        scene = nothing.Scene(200, 120, fps=24)
        for start, end in (("face = scene.group()", "Try drive_angle"),
                           ("goal = scene.group(", "Try group.aim")):
            snippet = guide[guide.index(start):guide.index(end)]
            exec("\n".join(line.strip() for line in snippet.splitlines()), {"scene": scene})
        root = ET.fromstring(scene.freeze().ncf())
        self.assertEqual(root.find(".//morph-target[@at='0.5']").get("translate-x"), "110")
        self.assertEqual(root.find("ik").get("bones"), "upper lower")
        self.assertEqual(root.find("ik/animate").get("attributeName"), "mix")

    def test_printed_animation_attachment_and_placement_examples_run_on_a_new_scene(self):
        output = StringIO()
        with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
            runpy.run_module("nothing", run_name="__main__")
        guide = output.getvalue()
        scene = nothing.Scene(320, 180, fps=24)
        for start, end in (
            ("from nothing.animation import Spline", "Add a second track"),
            ("ticket = scene.rect", "Set order on a named group"),
            ("from nothing.animation import seconds", "Keep gain static"),
        ):
            code = guide[guide.index(start):guide.index(end)]
            exec("\n".join(line.strip() for line in code.splitlines()), {"scene": scene})
        root = ET.fromstring(scene.freeze().ncf())
        track = root.find("animate")
        self.assertEqual(track.get("repeatCount"), "2")
        self.assertEqual(track[0].get("ease"), "spline")
        self.assertEqual(track[1].attrib, {"time": "1/2s", "value": "#FFCE62FF", "ease": "hold"})
        self.assertEqual(root.find("shape/shape/animate").get("attributeName"), "v")
        self.assertEqual(root.find("sequence").get("source-start"), "1/2s")
        self.assertEqual(root.find("sequence/animate").get("attributeName"), "gain")
        self.assertIsNotNone(root.find("sequence/mask/shape/circle"))

    def test_printed_polyline_example_reaches_the_bend_at_frame_eight_after_a_reroute(self):
        self.assertIn("nothing.recipes.vertex_progress", nothing.__doc__)
        output = StringIO()
        with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
            runpy.run_module("nothing", run_name="__main__")
        guide = output.getvalue()
        start = guide.index("from nothing.recipes import vertex_progress")
        code = guide[start:guide.index("Recompute both tracks", start)]
        snippet = "\n".join(line.strip() for line in code.splitlines())
        for endpoint, bend in [(70, "0.6"), (90, "0.5")]:
            scene = nothing.Scene(160, 120, fps=24)
            exec(snippet.replace("(90, 70)", f"(90, {endpoint})"), {"scene": scene})
            host = ET.fromstring(scene.freeze().ncf()).find("shape")
            for path in ("stroke/trim/animate[@attributeName='end']", "group/animate[@attributeName='along']"):
                keys = host.find(path)
                self.assertEqual([(k.get("frame"), k.get("value")) for k in keys],
                                 [("0", "0.0"), ("8", bend), ("24", "1.0")])

    def test_printed_mask_and_matte_examples_work_on_fresh_films(self):
        from nothing.edit import Composition, Shot

        output = StringIO()
        with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
            runpy.run_module("nothing", run_name="__main__")
        drawing = nothing.Scene(640, 360, fps=24, background="white").freeze()
        for name, mode in (("opening", "geometry"), ("view", "luminance")):
            film = Composition(640, 360, fps=24)
            snippet = "\n".join(
                line.strip() for line in output.getvalue().splitlines()
                if line.strip().startswith((name + " = ", name + "."))
            )
            exec(snippet, {"film": film, "a": Shot("a", drawing, frames=54),
                           "b": Shot("b", drawing, frames=30)})
            root = ET.fromstring(film.files()["main.nothing"])
            self.assertEqual(root.find("group/mask").get("type"), mode)
            self.assertEqual(root.find("group/sequence").get("href"), "./a.nothing")

    def test_printed_exposure_sheet_keeps_the_partial_hold_on_a_cut(self):
        output = StringIO()
        with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
            runpy.run_module("nothing", run_name="__main__")
        self.assertIn("nothing.exposure.Sheet", nothing.__doc__)
        snippet = "\n".join(
            line.strip() for line in output.getvalue().splitlines()
            if line.strip().startswith(("from nothing.exposure ", "sheet = ", "assert sheet."))
        )
        namespace = {}
        exec(snippet, namespace)
        sheet = namespace["sheet"]
        self.assertEqual(sheet.spans(start=3), ((3, 4, "B"), (7, 1, "C")))

    def test_printed_action_example_retimes_just_the_second_hop(self):
        output = StringIO()
        with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
            runpy.run_module("nothing", run_name="__main__")
        self.assertIn("Scene.action", nothing.__doc__)
        guide = output.getvalue()
        self.assertIn('placement.delay("hop", frames=6)', guide)
        scene = nothing.Scene(160, 120, fps=24)
        snippet = "\n".join(
            line.strip() for line in guide.splitlines()
            if line.strip().startswith(("hop = ", "hop.", "again = ", "again.start"))
        )
        exec(snippet, {"scene": scene, "ball": scene.group(at=(20, 90))})
        root = ET.fromstring(scene.freeze().ncf())
        self.assertEqual(root.find("group/animate").get("action"), "hop")
        self.assertEqual([p.get("begin") for p in root.findall("action/play")], ["4f", "30f"])

    def test_printed_guide_uses_two_keys_for_one_persistent_word_change(self):
        output = StringIO()
        with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
            runpy.run_module("nothing", run_name="__main__")
        guide = output.getvalue()
        self.assertIn("line.value.hold", guide)
        self.assertIn("One change takes two keys", guide)
        self.assertIn("line.size.linear", guide)
        # Run the printed instructions against a fresh line as a reader would.
        scene = nothing.Scene(640, 180, fps=24)
        line = scene.text("Next stop ", at=(40, 90), font="Arial", size=36, fill="white")
        snippet = "\n".join(
            s.strip() for s in guide.splitlines()
            if s.strip().startswith(("word = line.span(", "word.value.hold(", "word.size.linear("))
        )
        exec(snippet, {"line": line})
        text = ET.fromstring(scene.freeze().ncf()).find("shape/text")
        self.assertEqual("".join(text.itertext()), "Next stop Hill")
        copy = text.find("span/animate[@attributeName='value']")
        self.assertEqual(copy.get("fill"), "freeze")
        self.assertEqual([key.attrib for key in copy], [
            {"frame": "0", "value": "Hill", "ease": "hold"},
            {"frame": "24", "value": "Pier"},
        ])
        size = text.find("span/animate[@attributeName='font-size']")
        self.assertEqual(size[1].get("value"), "48")

    def test_guide_prints_a_recuttable_film_and_never_overwrites(self):
        with TemporaryDirectory() as root, chdir(root):
            output = StringIO()
            with patch.object(sys, "argv", ["nothing"]), redirect_stdout(output):
                runpy.run_module("nothing", run_name="__main__")
            self.assertFalse(list(Path.cwd().iterdir()))
            self.assertEqual(set(nothing.__all__), {"Scene", "Drawing", "Source", "render"})
            self.assertIn("python -m nothing", nothing.__doc__)
            source = output.getvalue()
            self.assertIn("import nothing as n", source)
            self.assertIn("nothing.timeline.Timeline", nothing.__doc__)
            self.assertIn("from nothing.timeline import Timeline", source)
            self.assertNotIn("#timeline", source)
            self.assertIn("nothing.recipes", source)
            self.assertIn("nothing.timing", source)
            self.assertIn("nothing.typography.measure", nothing.__doc__)
            self.assertIn("from nothing.typography import measure", source)
            self.assertIn("Pass entry=", source)
            self.assertIn("line.draw(scene", source)
            self.assertIn("line.follow(route", source)
            self.assertIn("nothing.edit", nothing.__doc__)
            self.assertIn("nothing.edit.controls", nothing.__doc__)
            self.assertIn('controls("bird-hop.nothing")', source)
            self.assertIn("from nothing.edit import Composition, Shot", source)
            self.assertIn("film.dissolve(left, right, frames=12)", source)
            self.assertIn("film.files()", source)
            self.assertIn("Scene.camera", nothing.__doc__)
            self.assertIn('scene.camera("wide")', source)
            self.assertIn("scene.cut(to=close, at=12)", source)
            self.assertIn("scene.polyline", source)
            self.assertIn("route.attach", source)
            self.assertIn("nothing export --strict", source)

            def build(cut):
                folder = Path(str(cut))
                folder.mkdir()
                with chdir(folder):
                    script = Path("short.py")
                    script.write_text(source.replace("cut = 48", f"cut = {cut}"), encoding="utf-8")
                    runpy.run_path(str(script), run_name="__main__")
                    project = Path("on-my-way")
                    index = project / "composition.timeline"
                    self.assertEqual(index.read_text().splitlines(), [
                        "#timeline 0.9", "composition fps 24/1 size 640x360",
                        f"[0,{cut}) V1 way.nothing", f"[{cut},72) V1 bed.nothing",
                    ])
                    art = [(project / name).read_bytes() for name in ("way.nothing", "bed.nothing")]
                    self.assertEqual([ET.fromstring(a).find(".//text").text for a in art],
                                     ["On my way!", "Still in bed."])
                    index.write_text("local edit")
                    with self.assertRaises(FileExistsError):
                        runpy.run_path(str(script), run_name="__main__")
                    self.assertEqual(index.read_text(), "local edit")
                    return art

            self.assertEqual(build(48), build(36))
