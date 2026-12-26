"""Check the license notices that go into the native npm runtime."""

import json
from pathlib import Path
from tempfile import TemporaryDirectory
import tomllib
from unittest import TestCase

from runtime_notices import copy_runtime_notices


TOOLS = Path(__file__).resolve().parent
RUNTIME = TOOLS.parents[1]


class RuntimeNoticeTests(TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.packages, self.nodes = [], []

    def crate(self, name, uses=(), source="a registry", folder=None):
        folder = folder or self.root / name
        folder.mkdir(exist_ok=True)
        self.packages.append({
            "id": name, "name": name, "version": "1.0.0", "license": "MIT", "license_file": None,
            "source": source, "manifest_path": str(folder / "Cargo.toml"),
        })
        self.nodes.append({"id": name, "deps": [
            {"pkg": other, "dep_kinds": [{"kind": kind}]} for other, kind in uses
        ]})
        return folder

    def collect(self, pins):
        def download(downloads, name, url, sha256):
            (downloads / name).write_text(f"From {url}")
            return downloads / name

        pins_file = self.root / "pins.json"
        pins_file.write_text(json.dumps(pins))
        metadata = {"packages": self.packages, "resolve": {"nodes": self.nodes}}
        with TemporaryDirectory() as folder:
            out = Path(folder)
            copy_runtime_notices(metadata, out, pins_file, self.root, download, "some-computer")
            return {
                file.relative_to(out).as_posix(): file.read_text(encoding="utf-8")
                for file in out.rglob("*") if file.is_file()
            }

    def test_our_font_search_brings_the_license_of_the_code_it_follows(self):
        self.crate(
            "nothing-engine", [("nothing-installed-fonts", None)],
            source=None, folder=RUNTIME / "engine",
        )
        self.crate(
            "nothing-installed-fonts", source=None, folder=RUNTIME / "engine/installed-fonts",
        )
        files = self.collect({})
        self.assertEqual(files.keys(), {"cargo-dependencies.txt", "nothing-installed-fonts/NOTICE.md"})
        self.assertIn(
            "Redistributions in binary form must reproduce the above copyright",
            files["nothing-installed-fonts/NOTICE.md"],
        )

    def test_every_crate_in_the_program_needs_a_notice(self):
        self.crate(
            "nothing-engine", [("shapes", None), ("bare", None), ("compiler", "build")], source=None,
        )
        (self.crate("shapes") / "LICENSE-MIT").write_text("For shapes")
        self.crate("bare")
        self.crate("compiler")
        with self.assertRaisesRegex(ValueError, "bare@1.0.0"):
            self.collect({})
        pin = {"file": "LICENSE", "sha256": "1234", "url": "https://example.com/bare/LICENSE"}
        files = self.collect({"bare@1.0.0": [pin]})
        inventory = files.pop("cargo-dependencies.txt")
        self.assertEqual(files, {
            "cargo/bare@1.0.0/LICENSE": f"From {pin['url']}",
            "cargo/bare@1.0.0/UPSTREAM.txt": f"{pin['url']}\n",
            "cargo/shapes@1.0.0/LICENSE-MIT": "For shapes",
        })
        self.assertIn("some-computer", inventory)
        self.assertEqual(inventory.splitlines()[2:], ["bare@1.0.0\tMIT", "shapes@1.0.0\tMIT"])

    def test_every_pinned_notice_belongs_to_a_crate_that_is_used(self):
        pins = json.loads((TOOLS / "rust-notice-sources.json").read_text(encoding="utf-8"))
        lock = tomllib.loads((RUNTIME / "Cargo.lock").read_text(encoding="utf-8"))
        used = {f"{package['name']}@{package['version']}" for package in lock["package"]}
        self.assertEqual(pins.keys() - used, set())
