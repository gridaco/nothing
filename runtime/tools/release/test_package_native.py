"""Check the script that builds and packs the native npm runtime."""

import builtins
import dis
import inspect
from pathlib import Path
import runpy
import tomllib
from unittest import TestCase
from unittest.mock import patch


def names(code):
    """The names of its module that a function and those inside it read."""
    for step in dis.get_instructions(code):
        if step.opname == "LOAD_GLOBAL":
            yield step.argval
    for inner in filter(inspect.iscode, code.co_consts):
        yield from names(inner)


class PackageNativeTests(TestCase):
    def test_only_apple_silicon_builds_the_studio(self):
        build = runpy.run_path(str(Path(__file__).with_name("package-native.py")))
        features = build["features"]
        self.assertEqual(features("darwin"), (*features("linux"), "openusd", "n3"))
        self.assertEqual(features("linux"), features("win32"))
        self.assertFalse({"cycles", "n3", "openusd"} & set(features("win32")))

    def test_release_does_not_link_a_fallback_renderer(self):
        check = runpy.run_path(str(Path(__file__).with_name("package-native.py")))["check_renderers"]
        studio = {"nothing-spatial-n3", "n3-render"}
        for target in ("darwin", "linux", "win32"):
            expected = studio if target == "darwin" else set()
            check(target, expected | {"nothing-engine", "nothing-spatial"})
            for extra in ("nothing-spatial-wgpu", "nothing-spatial-cycles", "cycles-rs"):
                with self.assertRaisesRegex(ValueError, extra):
                    check(target, expected | {extra})
            with self.assertRaisesRegex(ValueError, "n3-render"):
                check(target, studio - expected)

    def test_only_reader_inputs_are_selected_from_the_pinned_archives(self):
        from openusd_macos import sdk_input
        for name in [
            "include/pxr/pxr.h", "include/tbb/version.h", "lib/libusd_usdShade.dylib",
            "lib/usd/plugInfo.json", "lib/usd/usdGeom/resources/generatedSchema.usda",
        ]:
            self.assertTrue(sdk_input(name), name)
        for name in [
            "bin/usdview", "lib/python3.12/site-packages/pxr/__init__.py",
            "lib/usd/foreign.dylib", "lib/libusd_.dylib", "lib/usd/../resources/plugInfo.json",
        ]:
            self.assertFalse(sdk_input(name), name)

    def test_every_name_it_uses_exists(self):
        # The last lines run after an hour of building. Python looks a name up
        # only when it gets there.
        script = runpy.run_path(str(Path(__file__).with_name("package-native.py")))
        for name, function in script.items():
            if inspect.isfunction(function):
                with self.subTest(function=name):
                    known = function.__globals__.keys() | vars(builtins).keys()
                    self.assertEqual(set(names(function.__code__)) - known, set())

    def test_release_uses_the_workspace_toolchain(self):
        script = runpy.run_path(str(Path(__file__).with_name("package-native.py")))
        source = script["RUNTIME"]
        with (source / "rust-toolchain.toml").open("rb") as file:
            pin = tomllib.load(file)["toolchain"]["channel"]
        rust, cargo = f"rustc {pin} (build)", f"cargo {pin} (build)"
        with patch.dict("os.environ", RUSTC="other-rustc"):
            with patch("subprocess.check_output", side_effect=[rust, cargo]) as output:
                self.assertEqual(script["release_rust_version"](source), rust)
                self.assertEqual(output.call_args_list[0].args[0], ("other-rustc", "--version"))
        for versions in [(rust, "cargo nightly"), ("rustc nightly", cargo)]:
            with patch("subprocess.check_output", side_effect=versions), self.assertRaises(ValueError):
                script["release_rust_version"](source)
