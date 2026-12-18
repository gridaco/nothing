"""Small, independent controls for each place a rig can live in a drawing."""

import nothing as n
from nothing import paint
from nothing.animation import seconds
from nothing.edit import Composition, Shot

INK, SUN, SEA = "#191B38FF", "#FFAC25FF", "#35BBB8FF"
STOPS = [(0, INK), (.5, SEA), (1, "white")]


def resize():
    page = n.Scene(320, 180, fps=24, background="white")
    rig = page.group()
    open_up = rig.morph("open", weight=0, min=0, max=1)
    open_up.weight.linear([(0, 0), (24, 1)], fill="freeze")
    panel = rig.rect(at=(90, 46), width=130, height=60, radius=8, corners=(6, 7, 8, 9),
                     anchor=(.5, .5), offset=(0, 0), fill=SUN)
    panel.width.target(open_up, 152)
    panel.height.target(open_up, 72)
    panel.radius.target(open_up, 10)
    panel.top_left_radius.target(open_up, 11)
    panel.top_right_radius.target(open_up, 20)
    panel.bottom_left_radius.target(open_up, 16)
    panel.bottom_right_radius.target(open_up, 8)

    circle = rig.circle(at=(202, 45), r=20, anchor=(.5, .5), offset=(0, 0), fill=SEA)
    circle.r.target(open_up, 28)
    oval = rig.ellipse(at=(270, 42), rx=20, ry=30, anchor=(.5, .5), offset=(0, 0), fill=INK)
    oval.rx.target(open_up, 27)
    oval.ry.target(open_up, 18)
    for box in (panel, circle, oval):
        box.anchor_u.target(open_up, .52)
        box.anchor_v.target(open_up, .6)
        box.offset_x.target(open_up, 3)
        box.offset_y.target(open_up, 5)

    line = rig.line((32, 96), (152, 96))
    line.x1.target(open_up, 45)
    line.y1.target(open_up, 91)
    line.x2.target(open_up, 198)
    line.y2.target(open_up, 107)
    stroke = line.stroke(INK, width=6, join="miter", miter_limit=3, start=0, end=1)
    stroke.start.target(open_up, .05)
    stroke.end.target(open_up, .85)
    stroke.width.target(open_up, 9)
    stroke.miter_limit.target(open_up, 6)

    title = rig.text("Gate ", font="Arial", size=19, inline_size=170,
                     line_height=30, at=(26, 148), fill=INK)
    title.baseline_x.target(open_up, 34)
    title.baseline_y.target(open_up, 153)
    title.size.target(open_up, 23)
    title.line_height.target(open_up, 34)
    title.inline_size.target(open_up, 195)
    title.span("B", size=24, fill=SEA).size.target(open_up, 32)

    before, after = [(0, 20), (20, 0), (40, 20)], [(0, 15), (30, -10), (41, 22)]
    flag = rig.polygon(before, fill=SUN)
    flag.transform(at=(210, 120))
    flag.points.target(open_up, after)
    arrow = rig.polyline(before)
    arrow.transform(at=(265, 120))
    arrow.points.target(open_up, after)
    arrow.stroke(INK, width=4)
    return page.freeze().ncf()


def light(*, diamond=False):
    page = n.Scene(200, 124, fps=24, background="white")
    rig = page.group()
    warm = rig.morph("warm")
    warm.weight.linear([(0, 0), (24, 1)], fill="freeze")
    if diamond:
        tile = rig.circle(at=(100, 60), r=54, fill=paint.diamond((0, 0), (32, 40), STOPS))
        gem = tile.paints[0]
        gem.rx.target(warm, 24)
        gem.ry.target(warm, 34)
    else:
        ramp = paint.gradient("linear", STOPS, start=(-60, 0), end=(60, 0), center=(0, 0), r=46)
        tile = rig.rect(at=(96, 56), width=144, height=72, fill=ramp)
        glow = tile.paints[0]
        glow.type.hold([(0, "linear"), (12, "radial")], fill="freeze")
        glow.x1.target(warm, -42)
        glow.x2.target(warm, 65)
        glow.y1.target(warm, -20)
        glow.y2.target(warm, 24)
        glow.cx.target(warm, 21)
        glow.cy.target(warm, -8)
        glow.r.target(warm, 65)
        glow.stops[1].offset.target(warm, .76)
        tile.blur(1).sigma.target(warm, 2)
        box = tile.box_shadow(INK, dx=1, dy=1, sigma=2, spread=1)
        box.spread.target(warm, 3)
        drop = tile.drop_shadow(SEA, dx=0, dy=0, sigma=1)
        inner = tile.inner_shadow(INK, dx=1, dy=2, sigma=1)
        for effect in (box, drop, inner):
            effect.dx.target(warm, 3)
            effect.dy.target(warm, 5)
            effect.sigma.target(warm, 4)
    return page.freeze().ncf()


def route():
    page = n.Scene(320, 180, fps=24, background="white")
    rig = page.group()
    travel = rig.morph("travel")
    travel.weight.linear([(0, 0), (24, 1)], fill="freeze")
    trail = rig.polyline([(36, 100), (120, 50), (235, 125), (290, 78)])
    trail.stroke(INK, width=3)

    def stamps(host):
        dot = host.circle(at=(0, -20), r=6, fill=SUN)
        arrow = host.group(at=(0, 0))
        arrow.rect(at=(0, 0), width=10, height=10, fill=SEA)
        flag = host.sequence(start=0, duration=30, at=(0, 20))
        flag.content.circle(at=(0, 0), r=4, fill=INK)
        return dot, arrow, flag

    for item in stamps(trail.attached(u=.2, v=.3)):
        item.u.target(travel, .6)
        item.v.target(travel, .2)
    for item in stamps(trail.attached(vertex=1)):
        item.vertex.target(travel, 2.25)
    for item in stamps(trail.attached(along=.1, orient="auto")):
        item.along.target(travel, .85)

    strip = rig.rect(at=(80, 24), width=16, height=9, fill=INK)
    label = rig.group(at=(110, 24))
    label.circle(at=(0, 0), r=7, fill=SUN)
    take = rig.sequence(start=0, duration=30, at=(140, 24), gain=1)
    take.content.rect(at=(0, 0), width=16, height=9, fill=SEA)
    take.gain.target(travel, .7)
    for x, obj in [(80, strip), (110, label), (140, take)]:
        obj.x.target(travel, x + 42)
        obj.y.target(travel, 18)
        obj.rotation.target(travel, 36)
        obj.skew_x.target(travel, 8)
        obj.pivot_x.target(travel, 3)
        obj.pivot_y.target(travel, 2)
        obj.scale_x.target(travel, 1.2)
        obj.scale_y.target(travel, .9)
        obj.opacity.target(travel, .8)
        obj.order.target(travel, 1)
    return page.freeze().ncf()


def hinged(owner, prefix, x, bend):
    root = owner.group(name=prefix + "root", pivot=(x, 25))
    elbow = root.group(name=prefix + "elbow", pivot=(x, 55))
    goal = owner.group(name=prefix + "end", pivot=(x, 85))
    goal.y.linear([(0, 0), (18, -24)], fill="freeze")
    arm = owner.ik((root, elbow), target=goal, tip=(x, 85), bend=bend, mix=.9)
    arm.mix.linear([(0, .5), (16, 1)], fill="freeze")
    ribbon = owner.polyline([(x, 25), (x, 55), (x, 85)])
    ribbon.skin(root, elbow, weights=[(1, 0), (.5, .5), (0, 1)])
    ribbon.stroke(INK, width=5, cap="round")
    tassel = owner.group(name=prefix + "tassel", pivot=(x, 95))
    tassel.x.linear([(0, 0), (6, 12)])
    tassel.circle(at=(x, 109), r=4, fill=SEA)
    owner.spring([tassel], frequency=2, damping=.35, reach=14, resets=[8, seconds(1)])
    return root, elbow, goal


def display():
    page = n.Scene(300, 160, fps=24, background="white")
    hinged(page, "one", 42, "ccw")
    insert = page.sequence(start=0, duration=32)
    hinged(insert.content, "two", 114, "cw")
    rig = page.group()
    a, b, goal = hinged(rig, "three", 181, "cw")
    fold = rig.morph("bend")
    fold.drive_angle(a, b, [(-90, 1), (0, 0), (90, 1)])
    sleeve = rig.path("M175 25L187 25L187 55L187 85L175 85L175 55Z", fill=SUN)
    sleeve.skin(a, b, weights=[(1, 0), (1, 0), (.5, .5), (0, 1), (0, 1), (.5, .5)])
    sleeve.d.target(fold, "M175 25L187 25L190 55L187 85L175 85L172 55Z")
    flag = rig.polygon([(181, 86), (198, 83), (196, 92)], fill=SEA)
    flag.skin(b)
    for i, axis in enumerate(("x", "y", "xy")):
        light = rig.group(at=(220+i*24, 86))
        follow = light.follow(goal, axis=axis, mix=.15)
        follow.mix.linear([(0, .15), (12, .65)])
        light.circle(at=(0, 0), r=5, fill=SUN)
    arrow = rig.group(at=(225, 40))
    aim = arrow.aim(goal, mix=.3)
    aim.mix.linear([(0, .3), (18, 1)])
    arrow.path("M0 -4L20 0L0 4Z", fill=INK)
    return page.freeze().ncf()


def controls():
    page = n.Scene(180, 120, fps=24, background="white")
    rig = page.group()
    tilt = rig.morph("tilt", min=-1, max=1)
    tilt.weight.linear([(0, 0), (8, 1), (16, 0)])
    face = rig.morph("face", min=0, max=1)
    face.weight.hold([(0, 0), (14, 1)], fill="freeze")
    nod = rig.morph("nod")
    nod.drive_weight(tilt, [(-1, 0), (0, .5), (1, 1)])
    lift = rig.morph("lift")
    lift.combine([nod, face], by="min")
    tint = rig.morph("tint")
    tint.combine([tilt, face], by="product")
    swing = rig.morph("swing")
    rig.morph_spring([swing], inputs=[tilt.input(x=24, y=5, angle=15)],
                     frequency=2, damping=.3, reach=24, scale=.1)

    head = rig.circle(at=(90, 60), r=46, fill=SUN)
    head.x.target(tilt, 120)
    head.x.target(tilt, 110, at=.5)
    head.offset_y.target(lift, -8)
    head.r.target(tint, 48)
    bob = rig.group(at=(90, 30))
    bob.rotation.target(swing, 6)
    bob.ellipse(at=(0, 12), rx=4, ry=10, fill=INK)
    wide, closed = rig.group(name="wide"), rig.group(name="closed")
    for x in (76, 104):
        wide.circle(at=(x, 61), r=5, fill=INK)
        closed.line((x-5, 61), (x+5, 61)).stroke(INK, width=3)
    rig.pose(face, parts=[wide, closed], fade=seconds(1, 8))
    return Shot("eyes", page.freeze(), frames=30)


def lattice():
    page = n.Scene(180, 100, fps=24, background="white")
    corners = [(0, 0), (40, 0), (0, 20), (40, 20)]
    bent = [(0, 0), (32, 6), (0, 20), (32, 28)]
    faces = [(0, 1, 3), (0, 3, 2)]
    sheet = page.warp(width=40, height=20, columns=1, rows=1, at=(16, 20), points=[(16, 20), (56, 20), (16, 40), (56, 40)])
    sheet.points.linear([(0, [(16, 20), (56, 20), (16, 40), (56, 40)]), (20, corners)])
    sheet.group().mesh("tip.svg", at=(16, 20), points=corners, triangles=faces)
    rig = page.group(at=(65, 20))
    shift = rig.morph("shift")
    shift.weight.linear([(0, 0), (18, 1)])
    bone = rig.group(name="binding")
    bone.y.linear([(0, 0), (12, 10)])
    panel = rig.warp(width=40, height=20, columns=1, rows=1, points=corners)
    panel.points.target(shift, bent)
    art = panel.warp(width=40, height=20, columns=1, rows=1).mesh("tip.svg", points=corners, triangles=faces)
    art.skin(bone)
    art.x.target(shift, 4)
    art.y.target(shift, 6)
    art.opacity.target(shift, .8)
    art.order.target(shift, 2)
    art.points.target(shift, bent)
    take = page.sequence(start=0, duration=30, at=(124, 20))
    take.content.warp(width=40, height=20, columns=1, rows=1).mesh("tip.svg", points=corners, triangles=faces)
    return page.freeze().ncf()


def rig_cases():
    eyes = controls()
    pair = Composition(360, 120, fps=24)
    pair.place(eyes, start=0, duration=30)
    copy = pair.place(eyes, start=0, duration=30, at=(180, 0))
    copy.parameter("face", 1)
    copy.parameter("tilt", [(0, 0), (seconds(1), .5)])
    files = pair.files()
    return {
        "expressions.nothing": files["main.nothing"],
        "eyes.nothing": files["eyes.nothing"],
        "resize.nothing": resize(),
        "light.nothing": light(),
        "gem.nothing": light(diamond=True),
        "route.nothing": route(),
        "display.nothing": display(),
        "lattice.nothing": lattice(),
    }
