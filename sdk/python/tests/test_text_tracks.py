"""The NCF reader owns layout. Check the copy and size it will sample."""

from unittest import TestCase
from xml.etree import ElementTree as ET

import nothing as n


def title(scene, copy="", size=24):
    return scene.text(
        copy, at=(160, 72), anchor="middle", font="Arial", size=size, fill="white"
    )


class TextTrackTests(TestCase):
    def test_whole_line_holds_literal_keys_and_releases_to_the_authored_base(self):
        scene = n.Scene(320, 120, fps=24)
        base = " \t "
        line = title(scene, base)
        literal = ' \t"<key/>" &amp; 서울 ]]>  '
        keys = [[3, ""], [5, literal], [6, literal], [9, "done"]]
        value = line.value.hold(keys)
        keys[2][1] = "changed"
        line.size.linear([(4, 24), (9, 32.5)], fill="freeze")
        first = scene.freeze()
        saved = first.ncf()
        text = ET.fromstring(saved).find("shape/text")
        # Formatting around animate would add characters to the base.
        self.assertEqual("".join(text.itertext()), base)
        self.assertNotIn("value", text.attrib)
        copy, size = text.findall("animate")
        self.assertEqual(copy.attrib, {"attributeName": "value", "fill": "remove"})
        self.assertEqual([key.attrib for key in copy], [
            {"frame": "3", "value": "", "ease": "hold"},
            {"frame": "5", "value": literal, "ease": "hold"},
            {"frame": "6", "value": literal, "ease": "hold"},
            {"frame": "9", "value": "done"},
        ])
        self.assertEqual(size.attrib, {"attributeName": "font-size", "fill": "freeze"})
        self.assertEqual([key.attrib for key in size], [
            {"frame": "4", "value": "24", "ease": "linear"},
            {"frame": "9", "value": "32.5"},
        ])
        value.set_key(frame=6, value="\t<new>")
        revised = ET.fromstring(scene.freeze().ncf()).find("shape/text/animate")
        self.assertEqual([k.get("value") for k in revised], ["", literal, "\t<new>", "done"])
        self.assertEqual(first.ncf(), saved)

    def test_word_keys_keep_neighbors_color_and_inherited_size_independent(self):
        scene = n.Scene(320, 120, fps=24)
        line = title(scene, "Next ")
        line.size.hold([(0, 28), (16, 30)], fill="freeze")
        word = line.span("stop", fill="red")
        copy = word.value.hold([(2, ""), (8, "dock")], fill="freeze")
        pulse = word.size.linear([(4, 28), (8, 42), (12, 28)])
        word.fill.hold([(4, "white"), (8, "red")])
        line.span("!", fill="white")
        first = scene.freeze()
        saved = first.ncf()
        text = ET.fromstring(saved).find("shape/text")
        self.assertEqual("".join(text.itertext()), "Next stop!")
        self.assertEqual(text.get("text-anchor"), "middle")
        self.assertEqual(text.get("font-size"), "24")
        span, suffix = text.findall("span")
        # A local base would prevent a released size from following the line.
        self.assertEqual(span.attrib, {})
        self.assertEqual(suffix.text, "!")
        color = span.find("fill/paint/solid/animate")
        self.assertEqual(color.get("attributeName"), "color")
        self.assertEqual([k.get("value") for k in color], ["#FFFFFFFF", "#FF0000FF"])
        self.assertEqual(
            [
                (a.get("attributeName"), a.get("fill"), [k.get("ease") for k in a])
                for a in text.findall("animate") + span.findall("animate")
            ],
            [
                ("font-size", "freeze", ["hold", None]),
                ("value", "freeze", ["hold", None]),
                ("font-size", "remove", ["linear", "linear", None]),
            ],
        )
        copy.set_key(frame=8, value="station")
        updated = saved.replace(b'value="dock"', b'value="station"')
        self.assertEqual(scene.freeze().ncf(), updated)
        pulse.set_key(frame=8, value=36)
        self.assertEqual(scene.freeze().ncf(), updated.replace(b'value="42"', b'value="36"'))
        self.assertEqual(first.ncf(), saved)

    def test_value_and_child_spans_exclude_each_other_even_on_saved_handles(self):
        scene = n.Scene(320, 120, fps=24)
        keys = [(0, "A"), (1, "B")]
        line = title(scene)
        old = line.value
        word = line.span("", fill="white")
        before = scene.freeze()
        for target in (old, line.value):
            with self.assertRaisesRegex(ValueError, "span"):
                target.hold(keys)
            with self.assertRaises(ValueError):
                target.set_key(frame=0, value="C")
        self.assertEqual(scene.freeze(), before)
        word.value.hold(keys)
        standalone = title(scene, "Base")
        append = standalone.span
        standalone.value.hold(keys)
        valid = scene.freeze()
        with self.assertRaisesRegex(ValueError, "value"):
            append("!", fill="white")
        self.assertEqual(scene.freeze(), valid)
        standalone.value.set_key(frame=0, value="D")
        self.assertNotEqual(scene.freeze(), valid)

    def test_copy_has_no_linear_method_and_refuses_invalid_xml_on_creation_and_edit(self):
        scene = n.Scene(320, 120, fps=24)
        for target in (title(scene).value, title(scene).span("", fill="red").value):
            before = scene.freeze()
            with self.assertRaises(AttributeError):
                target.linear([(0, "A"), (1, "B")])
            invalid = (b"", None, 3, "\0", "\x0b", "\x0c", "\x0e", "\x1f",
                       "\ud800", "\ufffe", "\uffff")
            for copy in invalid:
                with self.subTest(copy=copy), self.assertRaises((ValueError, TypeError)):
                    target.hold([(0, "valid"), (1, copy)])
            self.assertEqual(scene.freeze(), before)
            track = target.hold([(0, ""), (1, "valid")])
            valid = scene.freeze()
            for copy in invalid:
                with self.subTest(copy=copy), self.assertRaises((ValueError, TypeError)):
                    track.set_key(frame=0, value=copy)
            self.assertEqual(scene.freeze(), valid)

    def test_size_must_stay_finite_and_positive_at_single_precision(self):
        scene = n.Scene(320, 120, fps=24)
        invalid = (0, -1, True, "12", float("nan"), float("inf"), 1e39, 2**-150)
        for target in (title(scene).size, title(scene).span("", fill="red").size):
            before = scene.freeze()
            for size in invalid:
                with self.subTest(size=size):
                    with self.assertRaises((TypeError, ValueError)):
                        title(scene, size=size)
                    with self.assertRaises((TypeError, ValueError)):
                        target.linear([(0, 20), (2, size)])
            self.assertEqual(scene.freeze(), before)
            track = target.hold([(0, 20), (2, 24)])
            valid = scene.freeze()
            for size in invalid:
                with self.subTest(size=size), self.assertRaises((TypeError, ValueError)):
                    track.set_key(frame=2, value=size)
            self.assertEqual(scene.freeze(), valid)

    def test_tracks_require_a_clock_unique_targets_and_increasing_u32_frames(self):
        for fps in (None, 24):
            scene = n.Scene(320, 120, fps=fps)
            line = title(scene)
            span = title(scene).span("go", fill="red")
            for target, value in ((line.value, ""), (line.size, 25),
                                  (span.value, "go"), (span.size, 25)):
                before = scene.freeze()
                keys = [(0, value), (2**32 - 1, value)]
                if fps is None:
                    with self.assertRaisesRegex(ValueError, "fps"):
                        target.hold(keys)
                    self.assertEqual(scene.freeze(), before)
                    continue
                with self.assertRaises(ValueError):
                    target.hold(keys, fill="hold")
                for frames in [[], [1], [0, False], [0, 1.0], [-1, 1], [1, 1],
                               [2, 1], [0, 2**32]]:
                    with self.subTest(frames=frames), self.assertRaises((TypeError, ValueError)):
                        target.hold([(f, value) for f in frames])
                self.assertEqual(scene.freeze(), before)
                track = target.hold(keys)
                valid = scene.freeze()
                with self.assertRaisesRegex(ValueError, "already"):
                    target.hold(keys)
                for frame in (1, False, -1, 2**32):
                    with self.subTest(frame=frame), self.assertRaises((TypeError, ValueError)):
                        track.set_key(frame=frame, value=value)
                self.assertEqual(scene.freeze(), valid)


class ParagraphTests(TestCase):
    def setUp(self):
        self.scene = n.Scene(320, 120, fps=24)

    def test_multiline_copy_survives_nested_paint_tracks_and_indentation(self):
        literal = " \n\r\n\t<&>\x85\u2028\u2029 "
        line = self.scene.text(literal, font="Arial", size=20)
        outer = line.span(" ", weight=700, fill="white")
        leaf = outer.span(literal)
        leaf.value.hold([(0, literal), (8, "end")])
        leaf.value.set_key(frame=8, value=literal)
        outer.append("\r\n")
        line.append("\t")
        line.span(" ", size=10, font="Georgia")
        line.append(literal)
        text = ET.fromstring(self.scene.freeze().ncf()).find("shape/text")
        self.assertEqual("".join(text.itertext()), literal + " " + literal + "\r\n\t " + literal)
        nested = text.find("span/span")
        self.assertEqual(nested.text, literal)
        self.assertEqual(nested.tail, "\r\n")
        self.assertEqual([key.get("value") for key in nested.find("animate")], [literal, literal])
        self.assertEqual(text[1].attrib, {"font-size": "10", "font-family": "Georgia"})

    def test_font_inheritance_bases_and_local_revisions_survive_reflow(self):
        line = self.scene.text("Admit ", at=(None, 30), font="Arial", size=20, weight=None,
                               anchor=None, direction="rtl", inline_size=100)
        line.font.hold([(0, "Arial"), (6, "Georgia")])
        line.weight.hold([(1, 500), (3, 700)])
        line.anchor.hold([(0, "middle"), (6, "end")])
        line.direction.hold([(0, "ltr"), (8, "rtl")])
        line.inline_size.linear([(0, 100), (24, 180)])
        line.line_height.linear([(0, 23), (24, 30)])
        line.baseline_x.linear([(0, 0), (12, 1)])
        line.baseline_y.linear([(0, 30), (12, 60)])
        line.x.linear([(0, 0), (12, 7)])
        leaf = line.span("one ", weight=600).span("guest")
        leaf.font.hold([(4, "Georgia"), (9, "Arial")])
        leaf.size.linear([(2, 32), (6, 20)])
        leaf.weight.hold([(3, 300), (9, 600)])
        before = self.scene.freeze()
        shape = ET.fromstring(before.ncf())[0]
        text = shape.find("text")
        self.assertEqual(text.attrib, {
            "font-family": "Arial", "font-size": "20", "direction": "rtl",
            "inline-size": "100", "y": "30",
        })
        self.assertEqual(shape.find("animate").get("attributeName"), "translate-x")
        self.assertEqual({t.get("attributeName") for t in text.findall("animate")}, {
            "font-family", "font-weight", "text-anchor", "direction", "inline-size",
            "line-height", "x", "y",
        })
        nested = text.find("span/span")
        self.assertEqual(nested.attrib, {})
        self.assertIsNone(nested.find("fill"))
        self.assertEqual({t.get("attributeName") for t in nested.findall("animate")}, {
            "font-family", "font-size", "font-weight",
        })
        line.font.set_key(frame=6, value="Verdana")
        after = self.scene.freeze()
        self.assertNotEqual(after, before)
        self.assertEqual(ET.tostring(nested), ET.tostring(
            ET.fromstring(after.ncf()).find("shape/text/span/span")
        ))

    def test_invalid_run_or_paragraph_revision_keeps_the_entire_title(self):
        line = self.scene.text("Title", font="Arial", size=20)
        run = line.span("containing")
        prior = run.value
        leaf = run.span("leaf")
        leaf.value.hold([(0, "first"), (6, "last")])
        before = self.scene.freeze()
        for fail in (
            lambda: prior.hold([(0, "a"), (1, "b")]),
            lambda: leaf.span("contradiction"),
            lambda: leaf.fill,
            lambda: line.append("\x01"),
            lambda: run.span("", font=" "),
            lambda: run.span("", weight=0),
            lambda: run.font.hold([(0, "Arial"), (1, " ")]),
            lambda: leaf.weight.hold([(0, 1), (1, 1001)]),
            lambda: line.direction.hold([(0, "ltr"), (1, "auto")]),
            lambda: line.anchor.hold([(0, "start"), (1, "left")]),
            lambda: line.inline_size.linear([(0, 10), (1, 20)]),
            lambda: line.line_height.linear([(0, 10), (1, 0)]),
            lambda: self.scene.text("bad", size=20, font="Arial", inline_size=0),
            lambda: self.scene.text("bad", size=20, font="Arial", line_height=2**-150),
        ):
            with self.subTest(line=fail.__code__.co_firstlineno), self.assertRaises(ValueError):
                fail()
            self.assertEqual(self.scene.freeze(), before)
