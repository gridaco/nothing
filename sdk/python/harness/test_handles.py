"""Keep edits on the intended clock when a recording light blinks twice."""

import unittest
from xml.etree import ElementTree as ET

from nothing import Scene
from nothing.animation import seconds


def light(x=24):
    page = Scene(160, 90, fps=24)
    lamp = page.group(at=(x, 45))
    lamp.circle(at=(0, 0), r=6, fill="red")
    return page, lamp


def signal(*, local, peak=120):
    page, lamp = light()
    hop = page.action("hop", duration=12)
    bounce = hop.linear(lamp.x, [(0, 24), (6, peak), (12, 24)])
    hop.play(start=24)
    again = hop.play(start=48)
    keys = [(0, 60), (8, 50)]
    if local:
        hop.hold(lamp.x, keys, overlap=True)
    else:
        lamp.x.hold(keys, overlap=True)
    return page, lamp, bounce, again


class Handles(unittest.TestCase):
    def test_change_both_peaks_then_move_only_the_return(self):
        page, lamp, bounce, again = signal(local=False)
        first = page.freeze()
        before = first.ncf()
        # Only the hop has a key at 6. The receiver still has two tracks.
        with self.assertRaisesRegex(ValueError, "multiple"):
            lamp.x.set_key(frame=6, value=72)
        with self.assertRaisesRegex(ValueError, "frame=6"):
            bounce.set_key(at=seconds(1, 4), value=72)
        self.assertEqual(page.freeze(), first)
        bounce.set_key(frame=6, value=72)
        revised = page.freeze()
        clean, *_ = signal(local=False, peak=72)
        self.assertEqual(revised, clean.freeze())
        again.retime(start=54)
        self.assertEqual(page.freeze().ncf(), revised.ncf().replace(b'begin="48f"', b'begin="54f"'))
        self.assertNotEqual(page.freeze(), revised)
        self.assertEqual(first.ncf(), before)

    def test_retry_a_pending_mask_then_edit_the_installed_one(self):
        page, lamp = light()
        untouched = page.freeze()
        mask = lamp.mask()
        other = lamp.mask()
        displaced = other.mode
        losing_track = displaced.hold([(0, "geometry"), (6, "alpha")])
        mode = mask.mode.hold([(0, "geometry"), (6, "alpha")])
        with self.assertRaises(ValueError):
            mask.line((0, 0), (2, 2))
        self.assertEqual(page.freeze(), untouched)
        mask.circle(at=(0, 0), r=4)
        installed = page.freeze()
        with self.assertRaises(ValueError):
            other.circle(at=(0, 0), r=5)
        with self.assertRaisesRegex(ValueError, "another mask"):
            losing_track.set_key(frame=6, value="luminance")
        with self.assertRaisesRegex(ValueError, "another mask"):
            displaced.hold([(0, "geometry"), (6, "alpha")], overlap=True)
        self.assertEqual(page.freeze(), installed)
        mode.set_key(frame=6, value="luminance")
        saved = ET.fromstring(page.freeze().ncf())
        self.assertEqual(len(saved.findall("group/mask")), 1)
        self.assertEqual(saved.find("group/mask/animate/key[@frame='6']").get("value"), "luminance")
