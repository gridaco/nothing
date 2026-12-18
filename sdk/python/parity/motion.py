"""Small editable studies of the clocks and relationships that a recipient can change."""

import nothing as n
from nothing.animation import Spline, seconds

INK, SKY, SUN = "#19213AFF", "#6AC9EDFF", "#FFC345FF"
CURVE = Spline(.4, 0, .2, 1)
BOX = [(0, 0), (40, 0), (40, 20), (0, 20)]
FACES = [(0, 1, 2), (0, 2, 3)]


def performance():
    page = n.Scene(160, 90, fps=30, background=INK)
    page.background.linear([(0, INK), (seconds(1), SKY)])
    lamp = page.group(name="lamp", at=(40, 45), order=0)
    lamp.order.linear([(0, 0), (20, 2)])
    disc = lamp.circle(at=(0, 0), r=25, fill=SUN)
    disc.transform(order=1)
    disc.order.hold([(0, 1), (15, -1)])
    lamp.x.animate([(0, 40), (12, 78), (seconds(1, 2), 80), (30, 120)],
                   ease=[CURVE, "hold", "linear"], repeat=2, fill="freeze")
    wave = page.action("rise", duration=seconds(2, 5))
    wave.linear(lamp.y, [(0, 45), (6, 12), (12, 45)])
    wave.play(start=seconds(1, 5), rate=1, repeat=3, fade_in=3, fade_out=seconds(1, 10))
    return page.freeze().ncf()


def departure():
    page = n.Scene(320, 180, fps=24, background=INK)
    title = page.text("From ", at=(32, 56), font="Arial", size=20, fill="white",
                      inline_size=230, line_height=32, direction="ltr", anchor="start")
    title.baseline_x.linear([(0, 32), (12, 40)])
    title.baseline_y.linear([(0, 56), (12, 64)])
    title.inline_size.linear([(0, 230), (18, 146)])
    title.line_height.linear([(0, 32), (18, 38)])
    title.anchor.hold([(0, "start"), (18, "middle")], fill="freeze")
    title.direction.hold([(0, "ltr"), (18, "rtl")], fill="freeze")
    title.font.hold([(0, "Arial"), (8, "Georgia")], fill="freeze")
    title.weight.hold([(0, 400), (8, 700)], fill="freeze")
    run = title.span("Gate ", font="Arial", size=22, weight=700, fill=SKY)
    run.font.hold([(0, "Arial"), (12, "Georgia")], fill="freeze")
    run.weight.hold([(0, 700), (12, 400)], fill="freeze")
    gate = run.span("A", fill=SUN)
    gate.value.hold([(0, "A"), (8, "B")], fill="freeze")
    gate.size.linear([(0, 18), (12, 24)])
    title.append("\nBoarding")
    return page.freeze().ncf()


def locators():
    page = n.Scene(300, 180, fps=24)
    route = page.polyline([(20, 140), (138, 56), (280, 80)])
    route.stroke(INK, width=3)
    bounds = route.attached(u=0, v=.5)
    dot = bounds.circle(at=(0, 0), r=4, fill=SUN)
    badge = route.attached(u=.5, v=0).group()
    badge.rect(at=(0, 0), width=8, height=8, fill=SKY)
    light = route.attached(u=1, v=.5).sequence(start=0, duration=24)
    light.content.circle(at=(0, 0), r=4, fill=INK)
    for item in (dot, badge, light):
        item.u.linear([(0, .1), (18, .9)])
        item.v.linear([(0, 0), (18, 1)])

    line = route.attached(along=.25, orient="none").rect(at=(0, 0), width=16, height=6, fill=SUN)
    marker = route.attached(vertex=1, orient="auto").group()
    marker.rect(at=(0, 0), width=8, height=16, fill=SKY)
    flag = route.attached(along=.6, orient="auto").sequence(start=0, duration=seconds(1))
    flag.content.group().rect(at=(0, 0), width=16, height=6, fill=INK)
    for item in (line, marker, flag):
        item.orient.hold([(0, "none"), (12, "auto")], fill="freeze")
    line.along.linear([(0, .25), (16, .75)])
    flag.along.linear([(0, .6), (16, .9)])
    pin = route.attached(vertex=0).circle(at=(0, 0), r=5, fill=SUN)
    stop = route.attached(vertex=1).sequence(start=0, duration=24)
    stop.content.circle(at=(0, 0), r=6, fill=SKY)
    for item in (pin, marker, stop):
        item.vertex.linear([(0, .5), (18, 2)])
    return page.freeze().ncf()


def glass():
    page = n.Scene(160, 90, fps=24, background=INK)
    behind = page.rect(at=(80, 45), width=150, height=70, fill=SUN)
    opening = behind.mask(mode="alpha")
    opening.circle(at=(0, 0), r=40, fill=INK)
    opening.mode.hold([(0, "alpha"), (12, "luminance"), (18, "geometry")], fill="freeze")
    pane = page.group()
    pane.mask().rect(at=(50, 45), width=40, height=70)
    pane.backdrop_blur(4)
    pane.rect(at=(50, 45), width=40, height=70, fill="#FFFFFF33")
    outer = page.sequence(start=3, duration=seconds(1), source_start=seconds(1, 8), gain=.8, order=1)
    outer.gain.linear([(3, .8), (15, .5)])
    outer.order.linear([(3, 1), (24, -1)])
    outer.mask().circle(at=(98, 45), r=28)
    outer.backdrop_blur(2)
    inner = outer.content.sequence(start=0, duration=40)
    inner.content.circle(at=(88, 45), r=15, fill=SKY)
    return page.freeze().ncf()


def stencil():
    page = n.Scene(160, 90, fps=24, background="white")
    stamp = page.mesh("tip.svg", points=BOX, triangles=FACES, name="arrow", at=(20, 28),
                      opacity=0, order=0, blend_mode="normal")
    stamp.x.linear([(0, 20), (12, 50)])
    stamp.y.linear([(0, 28), (12, 42)])
    stamp.points.linear([(0, BOX), (12, [(0, 0), (62, 0), (62, 20), (0, 20)])])
    stamp.opacity.linear([(0, 0), (12, .5)])
    stamp.order.hold([(0, 0), (6, 1)], fill="freeze")
    stamp.blend_mode.hold([(0, "normal"), (6, "screen"), (12, "multiply")], fill="freeze")
    sign = page.rect(at=(80, 45), width=148, height=76, fill=SKY)
    sign.clip(stamp, invert=True)
    layer = page.group()
    layer.clip(stamp, invert=False)
    imprint = layer.mesh("tip.svg", points=BOX, triangles=FACES, at=(30, 28))
    imprint.clip(stamp)
    window = page.group()
    window.mask(mode="alpha").mesh("tip.svg", points=BOX, triangles=FACES, at=(92, 10))
    window.circle(at=(113, 20), r=24, fill=INK)
    page.sequence(start=0, duration=18).content.mesh("tip.svg", points=BOX, triangles=FACES)
    return page.freeze().ncf()


def motion_cases():
    return {
        "performance.nothing": performance(),
        "departure.nothing": departure(),
        "locators.nothing": locators(),
        "glass.nothing": glass(),
        "stencil.nothing": stencil(),
    }
