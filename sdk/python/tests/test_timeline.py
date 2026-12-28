"""Exercise public authoring without an editor, renderer or source files."""

from collections import UserDict
from fractions import Fraction
from types import MappingProxyType
from unittest import TestCase

import nothing as n
from nothing.animation import seconds
from nothing.edit import Composition, Shot
from nothing.timeline import Timeline


def reel(fps=24):
    return Timeline(160, 90, fps=fps)


class IndexTests(TestCase):
    def test_settings_switches_markers_and_interleaved_rows_round_trip_as_bytes(self):
        film = Timeline(160, 90, fps=Fraction(24000, 1001), name='A "take" #2')
        film.place("close", start=48, duration=12)
        film.place("ambience.wav", start=0, duration=72, track="A3")
        film.track("A3", enabled=False)
        film.place("text.nothing", track="V11", start=0, duration=60)
        film.place("art/été #2.nothing", track="V2", start=0, duration=12)
        opening = film.place("open.mov", start=0, duration=48, source_start=5)
        opening.marker("first", at=5, label='Say "go" #1')
        film.marker("caption", at=3, end=seconds(1, 2))
        film.marker("sync", at=seconds(1, 48000))
        self.assertEqual(film.duration, 72)
        self.assertEqual(film.index().decode(), (
            '#timeline 0.9\ncomposition fps 24000/1001 size 160x90 name "A \\"take\\" #2"\n'
            'track A3 off\nmarker sync at 1/48000s\nmarker caption range [3f,1/2s)\n'
            '[0,48) V1 open.mov in 5\n  marker first at 5f "Say \\"go\\" #1"\n'
            '[0,12) V2 "art/été #2.nothing"\n[0,60) V11 text.nothing\n'
            '[0,72) A3 ambience.wav\n[48,60) V1 close\n'
        ))

    def test_wrong_clock_canvas_and_name(self):
        for fps in (0, -1, 241, 24.0, True, Fraction(1, 2**32), Fraction(2**32, 2**32-1)):
            with self.subTest(fps=fps), self.assertRaises((TypeError, ValueError)):
                reel(fps)
        for width in (0, 1.2, 8193, False):
            with self.subTest(width=width), self.assertRaises((TypeError, ValueError)):
                Timeline(width, 12, fps=24)
        for name in (0, "", " ", "a\tb", "\ud800"):
            with self.subTest(name=name), self.assertRaises((TypeError, ValueError)):
                Timeline(12, 12, fps=24, name=name)
        with self.assertRaisesRegex(ValueError, "place"):
            reel().index()

    def test_invalid_placements_cannot_change_an_existing_cut(self):
        film = reel()
        film.place("A.nothing", start=3, duration=7)
        old = film.index()
        for source in ("", ".", "a//b", "a/./b", "/a", "a b", "a\nb.mov", 'b".mov',
                       "dir/child.TIMELINE", "x.XML", "a.json", "a.timeline", "C:/a.mov", "a\\b.mp4", 12):
            with self.subTest(source=source), self.assertRaises((TypeError, ValueError)):
                film.place(source, start=10, duration=1)
        for source, track in [("a.mov", "V2"), ("reel", "V3"), ("a.nothing", "A1"),
                              ("child", "A2"), ("a.wav", "A0"), ("a.nothing", "V01"),
                              ("a.mov", "A4294967296"), ("a.mov", "A1\n"), ("a.mov", 2)]:
            with self.subTest(track=track), self.assertRaises((TypeError, ValueError)):
                film.place(source, track=track, start=10, duration=1)
        for first, duration, head in [(0, 4, 0), (9, 4, 0), (10, 0, 0), (10, -1, 0),
                                      (10, 2, seconds(1)), (10, 1, True), (-1, 1, 3),
                                      (2**32-1, 1, 0), (10, 4, 2**32-3)]:
            with self.subTest(start=first), self.assertRaises((TypeError, ValueError)):
                film.place("b.nothing", start=first, duration=duration, source_start=head)
        for lane, value in [("V1", False), ("A0", False), ("A3", 1)]:
            with self.assertRaises((TypeError, ValueError)):
                film.track(lane, enabled=value)
        self.assertEqual(old, film.index())
        film.place("../shared #2.mov", start=10, duration=3)
        self.assertIn(b'V1 "../shared #2.mov"', film.index())

    def test_marker_identity_and_validation_are_local_to_one_index(self):
        film = reel()
        clip = film.place("A.nothing", start=0, duration=6)
        clip.marker("first", at=2)
        before = film.index()
        for name, at, end in [("first", 1, None), ("two words", 0, 1), ("ok", -1, None),
                              ("ok", 1, 1), ("ok", seconds(1, 2), 12), ("ok", 0, 2**32),
                              ("ok", seconds(2**53), None), ("ok", seconds(1, 2**53), None)]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                film.marker(name, at=at, end=end)
        self.assertEqual(film.index(), before)
        film.marker("ok", at=50)
        self.assertEqual(film.duration, 6)

    def test_child_window_settings_and_files(self):
        film = reel()
        film.place("reels/reprise", start=10, duration=6, source_start=4)
        page = n.Scene(160, 90, fps=30).freeze()
        for child in (reel(30), Timeline(80, 90, fps=24), reel()):
            child.place("card.nothing", start=0, duration=9 if child.fps == 24 else 10)
            with self.assertRaisesRegex(ValueError, "match|exceeds"):
                film.files(timelines={"reels/reprise": child})
        child = reel()
        child.place("card.nothing", start=2, duration=10, source_start=6)
        project = film.files(drawings={"card.nothing": page}, timelines={"reels/reprise": child})
        self.assertEqual(set(project), {"composition.timeline", "card.nothing", "reels/reprise/composition.timeline"})
        self.assertTrue(project["reels/reprise/composition.timeline"].endswith(b"V1 ../../card.nothing in 6\n"))
        self.assertEqual(project["card.nothing"], page.ncf())
        self.assertEqual(project["composition.timeline"], film.index())
        self.assertIn(b"V1 card.nothing", child.index())

    def test_file_tables_preserve_wrappers_and_refuse_non_mappings_by_name(self):
        class FalseTable(UserDict):
            def __bool__(self):
                return False

        film = reel()
        film.place("card.nothing", start=0, duration=6)
        before = film.files(drawings=None, timelines=None)
        for field in ("drawings", "timelines"):
            for bad in (False, [], [("part", film)], {1: film}):
                with self.subTest(field=field, bad=bad), self.assertRaisesRegex(TypeError, field):
                    film.files(**{field: bad})
        self.assertEqual(film.files(), before)
        card = n.Scene(160, 90).freeze()
        drawings = FalseTable({"card.nothing": card})
        edits = FalseTable({"alt": film})
        expected = film.files(drawings=drawings.data, timelines=edits.data)
        self.assertEqual(film.files(drawings=drawings, timelines=edits), expected)
        self.assertEqual(film.files(drawings=MappingProxyType(drawings), timelines=edits), expected)

    def test_cycles_and_nonlocal_outputs_are_refused(self):
        film, child, other = reel(), reel(), reel()
        film.place("part", start=0, duration=6)
        child.place("out", start=0, duration=6)
        other.place("part", start=0, duration=6)
        with self.assertRaisesRegex(ValueError, "part -> out -> part"):
            film.files(timelines={"part": child, "out": other})
        alias = reel()
        alias.place("part/..", start=0, duration=6)
        with self.assertRaisesRegex(ValueError, r"cycle: \. -> \."):
            alias.files()
        with self.assertRaisesRegex(ValueError, r"\. -> part -> \."):
            film.files(timelines={"part": alias})
        page = n.Scene(160, 90).freeze()
        for key in ("../a.nothing", "a.xml", "/x.nothing", "./x.nothing"):
            with self.assertRaises(ValueError):
                film.files(drawings={key: page})
        for key in ("..", "a/../b", "part.nothing", "a b"):
            with self.assertRaises(ValueError):
                film.files(timelines={key: child})
        with self.assertRaises(ValueError):
            film.files(drawings={"a.nothing": page, "a.nothing/b.nothing": page})
        with self.assertRaises(TypeError):
            film.files(drawings={"a.nothing": n.Scene()})
        with self.assertRaises(TypeError):
            film.files(timelines={"a": page})


class Revisions(TestCase):
    def test_crop_accepts_one_or_both_edges_and_trim_keeps_its_optional_defaults(self):
        film = reel()
        take = film.place("glass.nothing", start=0, duration=24, source_start=12)
        original = film.index()
        self.assertIsNone(take.trim())
        take.trim(start=None, end=None)
        self.assertEqual(film.index(), original)
        self.assertIsNone(take.crop(start=6))
        self.assertEqual((take.start, take.end, take.source_start), (6, 24, 18))
        take.crop(end=22)
        self.assertEqual((take.start, take.end, take.source_start), (6, 22, 18))
        before = film.index()
        for options in ({}, {"start": None, "end": 20}, {"start": True}, {"end": seconds(1)}):
            with self.subTest(options=options), self.assertRaises(TypeError):
                take.crop(**options)
            self.assertEqual(film.index(), before)
        for options in ({"start": 5}, {"end": 23}, {"end": 6}, {"start": 12, "end": 11}):
            with self.subTest(options=options), self.assertRaisesRegex(ValueError, r"V1.*\[6, 22\)"):
                take.crop(**options)
            self.assertEqual(film.index(), before)
        take.crop(start=7, end=20)
        self.assertEqual((take.start, take.end, take.source_start), (7, 20, 19))
        take.trim(start=None, end=19)
        take.trim(start=8, end=None)
        self.assertEqual((take.start, take.end, take.source_start), (8, 19, 20))

    def test_replace_one_disabled_sound_row_checks_both_ends_and_preserves_cues(self):
        film = reel()
        film.track("A2", enabled=False)
        film.marker("beat", at=12)
        first = film.place("take.wav", track="A2", start=0, duration=6)
        sound = film.place("take.wav", track="A2", start=8, duration=10, source_start=4)
        sound.marker("hit", at=8)
        last = film.place("take.wav", track="A2", start=24, duration=12)
        picture = film.place("picture.mov", start=10, duration=24)
        before = film.index()
        for options, error, field in (
            ({"start": 5}, ValueError, "overlaps"),
            ({"duration": 19}, ValueError, "overlaps"),
            ({"start": 2**32 - 18}, ValueError, "end"),
            ({"source_start": 2**32 - 18}, ValueError, "source end"),
            ({"source_start": -1}, ValueError, "source_start"),
            ({"duration": 0}, ValueError, "duration"),
            ({"start": True}, TypeError, "start"),
            ({"duration": 1.0}, TypeError, "duration"),
            ({"source_start": seconds(1)}, TypeError, "source_start"),
        ):
            with self.subTest(options=options), self.assertRaisesRegex(error, f"A2.*{field}"):
                sound.replace_window(**(dict(start=6, duration=18, source_start=12) | options))
            self.assertEqual(film.index(), before)
        with self.assertRaisesRegex(TypeError, "duration"):
            sound.replace_window(start=6, source_start=12)
        self.assertEqual(film.index(), before)
        self.assertIsNone(sound.replace_window(start=6, duration=18, source_start=12))
        self.assertEqual(film.placements, (first, sound, picture, last))
        self.assertEqual(film.index(), before.replace(b"[8,18) A2 take.wav in 4", b"[6,24) A2 take.wav in 12"))
        self.assertEqual(sound.source_time(23), seconds(29, 24))
        sound.replace_window(start=2**32 - 2, duration=1, source_start=2**32 - 2)
        self.assertEqual((film.duration, sound.end), (2**32 - 1, 2**32 - 1))
        sound.move(start=6)
        self.assertEqual(sound.source_time(6), seconds(2**32 - 2, 24))

    def test_reuse_move_crop_slip_and_refused_edits(self):
        film = reel()
        first = film.place("glass.nothing", track="V2", start=0, duration=84)
        take = film.place(first.source, track="V2", start=216, duration=360, source_start=216)
        last = film.place(first.source, track="V2", start=3600, duration=168, source_start=576)
        take.marker("glint", at=220)
        take.move(start=200)
        take.trim(start=206, end=558)
        self.assertEqual(take.source_time(206), seconds(222, 24))
        take.slip(source_start=220)
        self.assertEqual(take.source_time(206), seconds(220, 24))
        self.assertEqual(take.duration, 352)
        self.assertEqual(first.source_time(0), seconds(0))
        self.assertEqual(last.source_time(3600), seconds(24))
        self.assertIn(b"  marker glint at 220f", film.index())
        saved = film.index()
        for attempt in (lambda: take.move(start=83), lambda: take.move(start=3300),
                        lambda: take.trim(start=205), lambda: take.trim(end=559),
                        lambda: take.trim(start=558), lambda: take.slip(source_start=-1),
                        lambda: take.slip(source_start=2**32-2)):
            with self.assertRaises(ValueError):
                attempt()
            self.assertEqual(film.index(), saved)
        with self.assertRaises(AttributeError):
            take.start = 83

    def test_excerpt_clips_ruler_ranges_and_preserves_source_annotations(self):
        film = reel()
        shot = film.place("A.nothing", start=6, duration=30, source_start=3)
        shot.marker("hidden", at=4)
        film.marker("whole", at=0, end=36)
        film.marker("left", at=seconds(1, 4), end=seconds(3, 4))
        film.marker("right", at=20, end=27)
        film.marker("cut", at=12)
        film.marker("past", at=24)
        film.marker("before", at=0, end=12)
        film.track("A2", enabled=False)
        tail = film.excerpt(start=12, duration=12)
        self.assertEqual(tail.index().decode().splitlines()[2:], [
            "track A2 off", "marker whole range [0f,12f)", "marker left range [0f,1/4s)",
            "marker cut at 0f", "marker right range [8f,12f)",
            "[0,12) V1 A.nothing in 9", "  marker hidden at 4f",
        ])
        tail.placements[0].slip(source_start=0)
        self.assertEqual(shot.source_start, 3)
        for start, length in ((0, 6), (0, 37), (15, 0)):
            with self.assertRaises(ValueError):
                film.excerpt(start=start, duration=length)

    def test_gap_splits_across_all_tracks_and_preserves_ruler_and_attached_clocks(self):
        film = reel()
        a = film.place("A.nothing", start=0, duration=48, source_start=6)
        a.marker("before", at=28, end=30)
        a.marker("after", at=seconds(5, 4))
        film.marker("edge", at=0, end=24)
        film.marker("span", at=6, end=seconds(2))
        film.marker("cut", at=24)
        film.place("B.nothing", track="V5", start=24, duration=24)
        film.place("room.wav", track="A3", start=0, duration=48)
        old = film.index()
        longer = film.with_gap(at=24, duration=12)
        self.assertEqual(longer.index().decode().splitlines()[2:], [
            "marker edge range [0f,24f)", "marker span range [6f,5/2s)", "marker cut at 36f",
            "[0,24) V1 A.nothing in 6", "  marker before range [28f,30f)",
            "[0,24) A3 room.wav", "[36,60) V1 A.nothing in 30", "  marker after at 5/4s",
            "[36,60) V5 B.nothing", "[36,60) A3 room.wav in 24",
        ])
        longer.place("pause.nothing", start=24, duration=12)
        self.assertEqual(film.index(), old)
        a.marker("cross", at=29, end=31)
        before = film.index()
        with self.assertRaisesRegex(ValueError, "cross"):
            film.with_gap(at=24, duration=12)
        self.assertEqual(film.index(), before)

    def test_new_edits_refuse_time_overflows_without_touching_the_previous_cut(self):
        film = reel()
        film.place("A.nothing", start=0, duration=24)
        film.marker("late", at=2**32-1)
        old = film.index()
        for at, duration in ((0, 1), (24, 2), (1, 2**32-24), (0, 0)):
            with self.subTest(at=at, duration=duration), self.assertRaises(ValueError):
                film.with_gap(at=at, duration=duration)
        self.assertEqual(film.index(), old)


class Clocks(TestCase):
    def test_timeline_to_scene_to_inline_and_through_window_replacement(self):
        film = reel()
        row = film.place("child.nothing", start=1056, duration=1272, source_start=96)
        self.assertEqual(row.source_time(1743).frame(fps=24), 783)
        page = n.Scene(160, 90, fps=30)
        eye = page.sequence(start=90, duration=seconds(2), source_start=seconds(1, 3))
        self.assertEqual(eye.source_time(row.source_time(1056)), seconds(4, 3))
        eye.replace_window(start=seconds(4), source_start=seconds(1, 30), duration=15)
        self.assertEqual(eye.source_time(row.source_time(1056)), seconds(1, 30))
        for address in (1055, 2328, seconds(97)):
            with self.assertRaises(ValueError):
                row.source_time(address)
        for t in (119, 135):
            with self.assertRaises(ValueError):
                eye.source_time(t)
        for bad in (True, 0.0, Fraction(1, 24)):
            with self.assertRaises(TypeError):
                row.source_time(bad)

    def test_mixed_clocks_do_not_round(self):
        fps = Fraction(24000, 1001)
        shot = reel(fps).place("A.nothing", start=0, duration=100)
        cue = shot.source_time(1)
        self.assertEqual(cue, seconds(1001, 24000))
        self.assertEqual(cue.frame(fps=fps), 1)
        with self.assertRaisesRegex(ValueError, "between frames"):
            cue.frame(fps=30)
        for rate in (0, True, 30.0):
            with self.assertRaises((TypeError, ValueError)):
                cue.frame(fps=rate)
        scene = n.Scene(fps=30)
        scene.group().x.hold([(cue, 3), (2, 4)])
        self.assertIn(b'time="1001/24000s"', scene.freeze().ncf())

    def test_dissolve_handles_match_authored_source_times_and_retract(self):
        film = Composition(160, 90, fps=24)
        drawing = n.Scene(160, 90, fps=24, background="white").freeze()
        a = film.place(Shot("a", drawing, frames=54), start=0, duration=48)
        b = film.place(Shot("b", drawing, frames=54), start=48, duration=48, source_start=6)
        film.dissolve(a, b, frames=12)
        self.assertEqual(a.source_time(53), seconds(53, 24))
        self.assertEqual(b.source_time(42), seconds(0))
        self.assertEqual(b.source_time(48), seconds(1, 4))
        film.dissolve(a, b, frames=0)
        with self.assertRaises(ValueError):
            a.source_time(48)
        with self.assertRaises(ValueError):
            b.source_time(47)
