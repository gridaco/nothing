import unittest
from xml.etree import ElementTree as ET

from experiments.attachment._source import Source, SourceError


class SourceTests(unittest.TestCase):
    def test_only_selected_attribute_bytes_change(self):
        original = (
            "\ufeff<?xml version='1.0' encoding='UTF-8'?>\r\n"
            "<scene xmlns:x='urn:label'>\r\n"
            "  <!-- 이름 <group id='other' x:owner='same'/> -->\r\n"
            "  <group x:owner='same' owner='same'/>\r\n"
            "  <group label='> owner=\"fake\"' xmlns:pin='urn:label'\r\n"
            "         pin:owner   =   'same' owner=\"same\"/>\r\n"
            "</scene>\r\n"
        )
        source = Source(original)
        self.assertEqual(source.result(), original)
        group = source.root[1]
        source.set_attribute(group, "{urn:label}owner", "Édith's & <key>")
        source.set_attribute(group, "owner", 'a"\tb\rc\n')
        expected = original.replace(
            "'same' owner=\"same\"",
            "'Édith&apos;s &amp; &lt;key&gt;' owner=\"a&quot;&#9;b&#13;c&#10;\"",
        )
        self.assertEqual(source.result(), expected)
        self.assertEqual(ET.fromstring(expected)[1].get("owner"), 'a"\tb\rc\n')

    def test_no_op_preserves_character_references(self):
        original = "<scene><group owner='&#x6B;ey'/></scene>"
        source = Source(original)
        source.set_attribute(source.root[0], "owner", "key")
        self.assertEqual(source.result(), original)

    def test_wrapping_a_group_preserves_its_entire_subtree(self):
        body = "<group id='art'>\r\n    <group><group/></group>\r\n  </group>"
        original = "<scene>\r\n  " + body + "\r\n</scene>"
        source = Source(original)
        source.wrap(source.root[0], "<group>\n  <morph-target/>", "</group>")
        wrapped = "<group>\r\n    <morph-target/>\r\n    " + body + "\r\n  </group>"
        self.assertEqual(source.result(), original.replace(body, wrapped))

    def test_empty_inline_element_does_not_absorb_its_parent_close(self):
        source = Source("<scene><group><group id='last' /></group></scene>")
        node = source.root[0][0]
        source.wrap(node, "<group id='new'>", "</group>")
        source.set_attribute(node, "id", "inner")
        self.assertEqual(source.result(), "<scene><group><group id='new'><group id='inner' /></group></group></scene>")

    def test_duplicate_unknown_and_foreign_edits_fail_without_partial_changes(self):
        source = Source("<scene><mesh id='a'/><mesh id='b'/></scene>")
        a, b = source.root
        source.set_attribute(a, "id", "c")
        source.wrap(a, "<group>", "</group>")
        before = source.result()
        with self.assertRaises(SourceError):
            source.set_attribute(a, "id", "d")
        with self.assertRaises(SourceError):
            source.set_attribute(b, "absent", "1")
        with self.assertRaises(SourceError):
            source.wrap(b, "<group>", "</group>")
        with self.assertRaises(SourceError):
            source.wrap(Source(before).root[0], "<group>", "</group>")
        self.assertEqual(source.result(), before)

    def test_unsupported_markup_fails_before_editing(self):
        for text in ["<!DOCTYPE scene><scene/>", "<?host x?><scene/>", "<scene>"]:
            with self.subTest(text=text), self.assertRaises(SourceError):
                Source(text)
