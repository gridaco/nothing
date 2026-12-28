import unittest
from xml.parsers.expat import ExpatError

from scene_extensions import migrate


class SceneExtensions(unittest.TestCase):
    def test_only_namespace_values_change(self):
        source = b"""<scene name="A > B" other="xmlns='urn:prior'" xmlns:x='urn:else'>\r
  <!-- <studio xmlns='urn:prior' /> -->
  <x:group xmlns:author = 'urn:pri&#111;r' author:name="urn:prior">
    <![CDATA[xmlns:x="urn:prior"]]>
    <studio xmlns="urn:prior"/>
  </x:group>
</scene>"""
        expected = source.replace(b"urn:pri&#111;r", b"urn:new").replace(
            b'<studio xmlns="urn:prior"', b'<studio xmlns="urn:new"'
        )
        replacements = {"urn:prior": "urn:new"}
        self.assertEqual(migrate(source, replacements), expected)
        with self.assertRaisesRegex(ValueError, "No previous"):
            migrate(expected, replacements)

    def test_refuse_invalid_or_ambiguous_input(self):
        for data in (
            b'<scene xmlns="urn:old">',
            b'<!DOCTYPE scene><scene xmlns="urn:old"/>',
            b'<scene xmlns:a="urn:old" xmlns:b="urn:new" a:p="1" b:p="2"/>',
            b'<scene xmlns="urn:other"/>',
        ):
            with self.subTest(data=data), self.assertRaises((ExpatError, ValueError)):
                migrate(data, {"urn:old": "urn:new"})
