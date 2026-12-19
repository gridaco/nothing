"""Hand a route with changing geometry and independent markers to the reader."""

import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest
from xml.etree import ElementTree as ET

import nothing as n

CLI = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN")


@unittest.skipUnless(CLI, "set NOTHING_BIN to check the route")
class Handoff(unittest.TestCase):
    def test_extend_a_route_and_close_a_loop_at_the_same_cut(self):
        page = n.Scene(160, 120, fps=24)
        points = [(12, 60), (36, 38)]
        route = page.polyline(points)
        route.stroke("white", width=2)
        route.points.hold([(0, points), (12, [*points, (80, 60)])], fill="freeze")
        stop = route.at_vertex(1)
        stop.circle(at=(0, 0), r=4, fill="red")
        stop.vertex.hold([(0, 1), (12, 2)], fill="freeze")

        path = "M80 60 L112 28 L144 60 L112 92"
        loop = page.path(path)
        loop.stroke("white", width=2)
        loop.d.hold([(0, path), (12, path + " Z")], fill="freeze")
        dot = loop.attach()
        dot.circle(at=(0, 0), r=4, fill="white")
        dot.along.hold([(0, 0), (12, 1.25)], fill="freeze")

        with TemporaryDirectory() as tmp:
            file = Path(tmp) / "route.nothing"
            file.write_bytes(page.freeze().ncf())
            command = [CLI, "check", file]
            subprocess.run(command, stdout=subprocess.PIPE, check=True)

            # Interpolating the extra point would require a matching start point.
            invalid = ET.parse(file)
            invalid.find("shape/polyline/animate/key").set("ease", "linear")
            invalid.write(file)
            result = subprocess.run(command, capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("matching point counts", result.stderr)
