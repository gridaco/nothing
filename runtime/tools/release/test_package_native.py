"""Check the script that builds and packs the native npm runtime."""

import builtins
import dis
import inspect
from pathlib import Path
import runpy
from unittest import TestCase


def names(code):
    """The names of its module that a function and those inside it read."""
    for step in dis.get_instructions(code):
        if step.opname == "LOAD_GLOBAL":
            yield step.argval
    for inner in filter(inspect.iscode, code.co_consts):
        yield from names(inner)


class PackageNativeTests(TestCase):
    def test_every_name_it_uses_exists(self):
        # The last lines run after an hour of building. Python looks a name up
        # only when it gets there.
        script = runpy.run_path(str(Path(__file__).with_name("package-native.py")))
        for name, function in script.items():
            if inspect.isfunction(function):
                with self.subTest(function=name):
                    known = function.__globals__.keys() | vars(builtins).keys()
                    self.assertEqual(set(names(function.__code__)) - known, set())
