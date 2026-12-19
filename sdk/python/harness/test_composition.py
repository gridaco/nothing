"""Check a caption edit, a borrowed clock and an interrupted departure board."""

from fractions import Fraction
import unittest

from nothing import Scene
from nothing.animation import seconds
from nothing.edit import controls
from nothing.exposure import Sheet
from nothing.recipes import Word, cue, during, pages
from nothing.timing import beat, parallel, sequence, wait

from last_train import GOLD, WHITE, highlight, sign, visible_child


def label(parent):
    return parent.text("Last", at=(32, 85), font="Avenir Next", size=52, weight=700, fill=WHITE)


def draft(fps):
    scene = Scene(480, 144, fps=fps, background="#102038FF")
    parent = scene.group()
    return scene, parent, label(parent)


def control(*, interrupted, full):
    scene = Scene(480, 144, fps=24, background="#102038FF")
    parent = scene.group()
    if interrupted:
        gate = parent.group(opacity=0)
        gate.opacity.hold([(4, 1), (12, 0), (16, 1), (28, 0)], fill="freeze")
    else:
        gate = during(parent, start=4, end=28)
    line = label(gate)
    line.opacity.linear([(4, 0), (full, 1), (26, 1), (30, 0)], fill="freeze")
    cue(line, " train", start=8, end=18, idle=WHITE, active=GOLD)
    return scene.freeze()


class Composition(unittest.TestCase):
    def test_the_revised_break_survives_a_retry_and_the_exit_keeps_its_page(self):
        original = (
            Word("first", "Next,", 0, 7),
            Word("again", "next", 11, 17),
            Word("stop", "stop,", 17, 24),
            Word("bay", "Bay", 34, 42),
            Word("street", "Street.", 42, 50),
            Word("exit", "Exit", 56, 64),
            Word("left", "left.", 64, 72),
        )
        initial = pages(original, break_before=("stop", "exit"))
        # The new cuts arrive before the corrected transcript. A rejected
        # representation leaves both streams available for the first try.
        incoming = iter(("east", "exit"))
        words = iter(original)
        with self.assertRaisesRegex(TypeError, "break_before"):
            pages(words, break_before=incoming)
        breaks = tuple(incoming)
        self.assertEqual(breaks, ("east", "exit"))
        with self.assertRaisesRegex(ValueError, "east"):
            pages(words, break_before=breaks)
        self.assertEqual(tuple(words), ())
        revised = (
            original[0],
            Word("again", "next", 10, 17),
            original[2],
            Word("east", "East", 26, 34),
            *original[3:],
        )
        first, station, exit_page = pages(iter(revised), break_before=breaks)
        self.assertEqual((first, station, exit_page), (revised[:3], revised[3:6], initial[2]))
        self.assertEqual((initial[0][1].start, first[1].start), (11, 10))
        # Flattening away the breaks cannot distinguish these two edits.
        stale = pages(revised, break_before=("stop", "exit"))
        self.assertEqual(tuple(word for part in stale for word in part), revised)
        self.assertNotEqual(stale[1], station)

    def test_resume_the_second_departure_after_a_head_trim_and_an_alert(self):
        holds = (("ready", 2), ("turn", 4), ("ready", 3), ("ready", 2), ("turn", 2), ("open", 3))
        first = Sheet(iter(holds))
        # Both READY holds look identical. The artist changed only the latter.
        self.assertEqual(first.spans(start=6, end=11), ((6, 3, "ready"), (9, 2, "ready")))
        revised = (*holds[:3], ("green", 4), *holds[4:])
        second = Sheet((cel, count) for cel, count in revised)

        def plan(length, pause):
            board = sequence(beat("lead", 4), wait(pause), beat("resume", length - 4))
            return sequence(parallel(board, beat("lamp", 18)), beat("reveal", 3), wait(3))

        self.assertEqual(plan(first.duration, 0).at(48, by=75)["reveal"], (66, 69))
        with self.assertRaisesRegex(ValueError, "short by 2 frames"):
            plan(second.duration, 5).at(48, by=75)
        head, end = 1, second.duration - 1
        times = plan(end - head, 5).at(48, by=75)
        self.assertEqual(times["lamp"], (48, 66))
        self.assertEqual(times["reveal"], (69, 72))
        # The alert freezes only the board. Four elapsed frames mean sheet
        # frame five after the crop. Rebase each clipped run exactly once.
        left = head + times["lead"].end - times["lead"].start
        resume = times["resume"].start
        placed = [
            (resume + start - left, n, cel) for start, n, cel in second.spans(start=left, end=end)
        ]
        self.assertEqual(
            placed,
            [(57, 1, "turn"), (58, 3, "ready"), (61, 4, "green"), (65, 2, "turn"), (67, 2, "open")],
        )
        self.assertEqual((first.at(9), second.at(9)), ("ready", "green"))

    def test_interruption_then_slower_fade(self):
        self.assertEqual(sign(openings=[(4, 28)], full=8), control(interrupted=False, full=8))
        for full in (8, 20):
            self.assertEqual(sign(full=full), control(interrupted=True, full=full))

    def test_two_openings_from_values_alone(self):
        plan = sequence(beat("first", 8), wait(4), beat("second", 12))
        with self.assertRaises(ValueError):
            plan.at(4, by=27)
        times = plan.at(4, by=28)
        holds = Sheet([(False, 4), (True, 8), (False, 4), (True, 12), (False, 3)])
        windows = [(start, start + count) for start, count, show in holds.spans() if show]
        self.assertEqual(windows, [(4, 12), (16, 28)])
        self.assertEqual(
            holds.spans(start=10, end=17), ((10, 2, True), (12, 4, False), (16, 1, True))
        )
        self.assertEqual([times["first"], times["second"]], windows)
        self.assertEqual(sign(openings=windows), control(interrupted=True, full=20))

    def test_known_scene_and_editable_return_values(self):
        for fps in (24, Fraction(24000, 1001)):
            for start, end in ((0, None), (8, None), (0, 18), (8, 18)):
                with self.subTest(fps=fps, start=start, end=end):
                    scene, parent, line = draft(fps)
                    other, container, sibling = draft(fps)
                    clock = controls(scene.freeze()).fps
                    span = highlight(line, "  train ", start, end, fps=clock)
                    ref = cue(sibling, "  train ", start=start, end=end, idle=WHITE, active=GOLD)
                    gate = visible_child(parent, [(start, end)], fps=clock, at=(2, 5))
                    window = during(container, start=start, end=end, at=(2, 5))
                    before = scene.freeze()
                    self.assertEqual(before, other.freeze())
                    for group in (gate, window):
                        dot = group.circle(at=(10, 60), r=3, fill="red")
                        dot.opacity.linear([(4, 0), (8, 1)])
                    if start or end is not None:
                        for word in (span, ref):
                            word.fill.set_key(frame=start, value="red")
                    self.assertNotEqual(scene.freeze(), before)
                    self.assertEqual(scene.freeze(), other.freeze())

    def test_check_the_fade_before_adding_a_sign_to_an_unfinished_scene(self):
        def attach(parent, full):
            rate = parent.fps
            if rate is None or not 4 < full.value * rate < 26:
                raise ValueError("Fade must reach full opacity between frames 4 and 26")
            line = label(during(parent, start=4, end=28))
            cue(line, " train", start=8, end=18, idle=WHITE, active=GOLD)
            return line.opacity.linear([(4, 0), (full, 1), (26, 1), (30, 0)], fill="freeze")

        def unfinished(rate):
            scene = Scene(480, 144, fps=rate)
            parent = scene.group()
            pending = scene.sequence(start=0, duration=31)
            return scene, parent, pending.content

        for rate in (12, 24, Fraction(24000, 1001)):
            with self.subTest(rate=rate):
                scene, parent, pending = unfinished(rate)
                with self.assertRaises(ValueError):
                    scene.freeze()
                full = seconds(1, 3)
                if rate == 12:
                    # The proposed key coincides with frame 4 on this clock.
                    with self.assertRaisesRegex(ValueError, "between frames"):
                        attach(parent, full)
                    full = seconds(2, 3)
                fade = attach(parent, full)
                fade.set_key(at=full, value=0.75)

                expected, other, sibling = unfinished(rate)
                window = visible_child(other, [(4, 28)], fps=rate)
                line = label(window)
                highlight(line, " train", 8, 18, fps=rate)
                line.opacity.linear([(4, 0), (full, 0.75), (26, 1), (30, 0)], fill="freeze")
                for content in (pending, sibling):
                    content.circle(at=(2, 2), r=1, fill="white")
                self.assertEqual(scene.freeze(), expected.freeze())

    def test_check_a_borrowed_meter_clock_before_insertion(self):
        # All targets are timed. At 16 fps the two keys coincide.
        def meter(parent, end):
            bar = parent.rect(at=(40, 45), width=80, height=12, fill="red")
            return bar.width.linear([(8, 80), (end, 140)])

        def add(parent, end):
            fps = parent.fps
            if fps is None or Fraction(8, fps) >= end.value:
                raise ValueError("Choose an end after frame 8 on a timed group")
            return meter(parent, end)

        still = Scene(160, 90)
        static = still.group()
        original = still.freeze()
        with self.assertRaisesRegex(ValueError, "timed group"):
            add(static, seconds(1, 2))
        self.assertEqual(still.freeze(), original)

        for fps in (16, 24, Fraction(24000, 1001)):
            with self.subTest(fps=fps):
                page = Scene(160, 90, fps=fps)
                target = page.group()
                pending = page.action("enter", duration=8)
                with self.assertRaisesRegex(ValueError, "play"):
                    page.freeze()
                end = seconds(1, 2)
                if fps == 16:
                    with self.assertRaisesRegex(ValueError, "after frame 8"):
                        add(target, end)
                    end = seconds(3, 4)
                track = add(target, end)
                pending.play(start=0)
                track.set_key(at=end, value=180)
                clean = Scene(160, 90, fps=fps)
                other = clean.group()
                clean.action("enter", duration=8).play(start=0)
                meter(other, end).set_key(at=end, value=180)
                self.assertEqual(page.freeze(), clean.freeze())

    def test_rejection_and_retry_on_the_original_handles(self):
        for fps, color in ((None, GOLD), (24, "typo")):
            for installed in (True, False):
                with self.subTest(fps=fps, color=color, installed=installed):
                    scene, parent, line = draft(fps)
                    before = scene.freeze()
                    saved = before.ncf()
                    clock = controls(before).fps

                    def word(start, end, active):
                        if installed:
                            return cue(
                                line, " train", start=start, end=end, active=active, idle=WHITE
                            )
                        return highlight(line, " train", start, end, active=active, fps=clock)

                    with self.assertRaises(ValueError):
                        word(8, 18, color)
                    self.assertEqual(scene.freeze().ncf(), saved)
                    if fps is None:
                        with self.assertRaises(ValueError):
                            if installed:
                                during(parent, start=4, end=28)
                            else:
                                visible_child(parent, [(4, 28)], fps=clock)
                        self.assertEqual(scene.freeze().ncf(), saved)

                    # An untimed drawing can recover with static copy on the same handle.
                    start, end = (8, 18) if fps else (0, None)
                    word(start, end, GOLD)
                    clean, _, expected = draft(fps)
                    cue(expected, " train", start=start, end=end, active=GOLD, idle=WHITE)
                    self.assertEqual(scene.freeze(), clean.freeze())
                    self.assertEqual(before.ncf(), saved)

    def test_invalid_second_interval_and_incompatible_copy(self):
        scene, parent, line = draft(24)
        line.value.hold([(0, "Last"), (20, "Next")])
        saved = scene.freeze()
        with self.assertRaises(ValueError):
            highlight(line, " train", 8, 18, fps=24)
        for pair in ((10, 11), (16, 16), (False, 28), (16, 2**32 - 1)):
            with self.subTest(pair=pair), self.assertRaises(ValueError):
                visible_child(parent, [(4, 12), pair], fps=24)
        with self.assertRaises(ValueError):
            visible_child(parent, [(4, None), (16, 28)], fps=24)
        self.assertEqual(scene.freeze(), saved)

    def test_invalid_colors_even_on_a_static_word(self):
        scene, _, line = draft(None)
        saved = scene.freeze()
        for active, idle in ((GOLD, "typo"), ("typo", 42)):
            with self.subTest(active=active, idle=idle):
                with self.assertRaises(ValueError):
                    highlight(line, " train", 0, fps=None, active=active, idle=idle)
                self.assertEqual(scene.freeze(), saved)
        highlight(line, " train", 0, fps=None)
        clean, _, expected = draft(None)
        expected.span(" train", fill=GOLD)
        self.assertEqual(scene.freeze(), clean.freeze())

    def test_publish_only_a_complete_retake(self):
        approved = sign(openings=[(4, 28)], full=8)
        saved = approved.ncf()
        with self.assertRaises(ValueError):
            approved = sign(active="typo")
        self.assertEqual(approved.ncf(), saved)
        approved = sign()
        self.assertEqual(approved, control(interrupted=True, full=20))
        self.assertNotEqual(approved.ncf(), saved)
