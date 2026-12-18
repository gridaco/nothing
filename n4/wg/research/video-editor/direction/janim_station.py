"""JAnim 5.0.3 • 1280 × 720 • 24 fps • silent.

With Arial available, run `janim write janim_station.py Station --video --to 6`.
For a single frame, use Station().build().capture(frame / 24, transparent=False).
Deliver frames 0 through 143. The built timeline also exposes a terminal sample.
"""

from janim.imports import (
    DOWN, RIGHT, UP, Circle, Color, Config, FadeIn, FadeOut, Group,
    RoundedRect, Text, Timeline, linear,
)

REVISED = False
FPS = 24
NAVY, MINT, IVORY, AMBER = "#102335", "#83e7cc", "#fff4dc", "#ffbb55"
WORDS = (
    ("a", "Next", 48, 56),
    ("b", " stop,", 56, 66),
    ("c", " East", 66, 78),
    ("d", " Harbor.", 84, 108),
)


class Station(Timeline):
    CONFIG = Config(
        fps=FPS, pixel_width=1280, pixel_height=720, frame_width=12.8,
        frame_height=7.2, font="Arial", background_color=Color(NAVY),
        subtitle_to_edge_buff=1.18,
    )

    def construct(self):
        # All three blocks schedule from the same local zero. prepare() leaves
        # the playhead there. play() would advance it to the end of the action.
        self.title("QUAY" if REVISED else "HARBOR", start=12 if REVISED else 8)
        self.route(left=-4, right=3 if REVISED else 4)
        self.captions(break_before="c" if REVISED else "d")
        self.forward_to(144 / FPS)

    def title(self, name, start):
        east = Text("EAST", color=IVORY, weight=700, font_size=55)
        port = Text(name, color=MINT, weight=700, font_size=55)
        title = Group(east, port).fix_in_frame()
        title.points.arrange(RIGHT, buff=0.22).move_to(2.05 * UP)
        self.prepare(FadeIn(east, duration=8/FPS, rate_func=linear))
        self.prepare(FadeIn(port, duration=8/FPS, rate_func=linear), at=start/FPS)
        self.prepare(FadeOut(title, duration=6/FPS, rate_func=linear), at=40/FPS)

    def route(self, left, right):
        center = 0.4 * DOWN
        rail = RoundedRect(9.6, 0.08, 0.039, color=MINT, stroke_alpha=0, fill_alpha=1)
        rail.points.move_to(center)
        self.show(rail)
        for x in (-4, -2, 0, 2, 4):
            stop = Circle(radius=0.13, stroke_color=MINT, stroke_radius=0.03,
                          fill_color=NAVY, fill_alpha=1, depth=-1)
            stop.points.move_to(center + x * RIGHT)
            self.show(stop)

        dot = Circle(radius=0.21, stroke_color=NAVY, stroke_radius=0.03,
                     fill_color=AMBER, fill_alpha=1, depth=-2)
        badge = RoundedRect(0.78, 0.5, 0.10, color=AMBER, stroke_alpha=0, fill_alpha=1)
        label = Text("07", font_size=22, weight=700, color=NAVY, depth=-2)
        ticket = Group(badge, label)
        ticket.points.move_to(0.62 * UP)
        marker = Group(dot, ticket)
        marker.points.shift(center + left * RIGHT)
        self.show(marker)

        # Camera size is inverse zoom. Make the projected zoom linear in time.
        def push(t):
            return 1.1 * t / (1 + 0.1 * t)

        self.prepare(
            marker.anim(rate_func=linear).points.shift((right - left) * RIGHT),
            self.camera.anim(rate_func=push).points.scale(1 / 1.1, about_point=center),
            at=24/FPS, duration=72/FPS,
        )

    def captions(self, break_before):
        split = next(i for i, word in enumerate(WORDS) if word[0] == break_before)
        for page in (WORDS[:split], WORDS[split:]):
            start, end = page[0][2], page[-1][3]
            parts = [word[1] if i else word[1].lstrip() for i, word in enumerate(page)]
            self.subtitle("".join(parts), delay=start/FPS, duration=(end - start)/FPS,
                          color=IVORY, font_size=35, weight=700, base_scale=1,
                          surrounding_alpha=0)
            # subtitle() returns a time range. Read the generated Text to color
            # these single-line ASCII runs, including gaps with no active word.
            line = self.subtitle_infos[-1].subtitle[0]
            offset = 0
            for part, (_, _, begin, finish) in zip(parts, page, strict=True):
                word = line[offset:offset + len(part)]
                self.schedule_and_detect_changes(begin/FPS, word.set, color=AMBER)
                self.schedule_and_detect_changes(finish/FPS, word.set, color=IVORY)
                offset += len(part)
