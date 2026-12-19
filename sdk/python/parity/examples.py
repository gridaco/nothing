"""Small public consumers. The audit sees only the documents handed to a recipient."""

import nothing as n
from nothing.edit import Composition, Shot
from graphics import graphics, transform
from motion import motion_cases
from rig import rig_cases


def motion(owner, start=0):
    for channel in (owner.x, owner.y, owner.rotation):
        channel.linear([(start, 0), (start + 8, 5)])
    for channel in (owner.scale_x, owner.scale_y, owner.opacity):
        channel.hold([(start, 1), (start + 4, .75)])


def ticket():
    page = n.Scene(160, 90, fps=24, background="white")
    wide = page.camera("wide", center=(80, 45), zoom=1, roll=0)
    wide.center_x.linear([(0, 80), (8, 85)])
    wide.center_y.linear([(0, 45), (8, 48)])
    wide.zoom.linear([(0, 1), (8, 1.1)])
    wide.roll.linear([(0, 0), (8, 4)])
    page.cut(to=page.camera("close", zoom=1.2), at=12)

    group = page.group()
    group.transform(blend_mode="pass-through")
    motion(group)
    panel = group.rect(at=(80, 45), width=120, height=64, radius=5, fill="#234E73FF")
    panel.width.linear([(0, 120), (8, 104)])
    panel.circle(uv=(1, .5), r=3, fill="white")
    panel.transform(blend_mode="pass-through")

    route = group.polyline([(36, 54), (120, 54)])
    ink = route.stroke("white", width=2, cap="round", join="bevel")
    ink.start.linear([(0, 0), (16, .2)])
    ink.end.linear([(0, .1), (16, 1)])
    ink.width.linear([(0, 1), (8, 3)])
    ink.color.hold([(0, "white"), (8, "red")])
    pin = route.attach(orient="auto")
    pin.along.linear([(0, .1), (16, 1)])
    pin.circle(at=(0, 0), r=3, fill="red")
    route.at_vertex(0).circle(at=(0, 0), r=2, fill="white")
    page.path("M20 30 L32 24 L32 36 Z", fill="red").stroke("#234E73FF", width=1)

    group.text("Departures", at=(34, 24), font="Arial", size=9, fill="white")
    line = group.text("Gate ", at=(70, 40), anchor="middle", font="Arial", size=14, fill="white")
    gate = line.span("A", fill="red")
    gate.value.hold([(0, "A"), (16, "B")])
    gate.fill.linear([(0, "red"), (16, "white")])
    gate.size.linear([(0, 14), (16, 18)])
    code = group.group()
    number = code.text("18", at=(118, 40), anchor="end", font="Arial", size=14, fill="white")
    number.value.hold([(0, "18"), (16, "20")])
    number.size.linear([(0, 14), (16, 18)])
    lift = page.action("lift", duration=8)
    lift.linear(code.y, [(0, 0), (4, -3), (8, 0)])
    lift.play(start=4, rate=2, fill="freeze")
    lift.play(start=16, fill="remove")
    return Shot("ticket", page.freeze(), frames=48)


def examples():
    film = Composition(160, 90, fps=24)
    card = ticket()
    clip = film.place(card, start=0, duration=20, source_start=4)
    transform(clip)
    clip.blur(1)
    clip.delay("lift", frames=2)
    gate = "M0 0 L160 0 L160 90 L0 90 Z"
    window = film.masked(gate)
    window.place(card, start=20, duration=8)
    lit = film.masked(gate, mode="alpha", fill="white")
    motion(lit.mask, start=28)
    lit.place(card, start=28, duration=8)
    die = n.Scene(160, 90, fps=24)
    die.circle(at=(80, 45), r=40, fill="white")
    matte = film.matte(Shot("die", die.freeze(), frames=24), mode="luminance",
                       start=36, duration=8, source_start=16)
    matte.place(card, start=36, duration=8)
    return {**film.files(), **graphics(), **motion_cases(), **rig_cases()}
