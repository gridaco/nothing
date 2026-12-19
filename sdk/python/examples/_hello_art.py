"""Paper and a yellow pencil. The graphite point sits at the group origin."""

INK = "#27318AFF"
PINK = "#FF5868FF"
PAPER = "#FFFAE5FF"


def box(parent, x, y, w, h, fill, radius=0):
    parent.rect(at=(x, y), width=w, height=h, fill=fill, radius=radius)


def notebook(scene):
    pad = scene.group(at=(640, 360), rotation=-4)
    paper = pad.group(at=(-640, -360))
    box(paper, 648, 379, 1090, 554, "#27318AA6", 23)
    box(paper, 640, 360, 1090, 554, PAPER, 23)
    for y in range(130, 630, 61):
        box(paper, 640, y, 1090, 2, "#95C9F1AA")
    box(paper, 196, 360, 3, 554, "#FF9495AA")
    for y in (180, 360, 540):
        paper.circle(at=(145, y), r=16, fill="#456CE9FF")
    tape = paper.group(at=(574, 88), rotation=8)
    box(tape, 0, 0, 240, 63, "#FFB8A2EA")
    for i in range(-4, 5):
        strip = tape.group(at=(i * 24, 0), rotation=16)
        box(strip, 0, 0, 11, 65, "#FFF4C3B0")
    for x, y, size in [(264, 227, 0.78), (445, 240, 0.48), (1015, 444, 0.68)]:
        star = paper.group(at=(x, y), scale=(size, size))
        star.path("M 0 -44 Q 5 -5 38 0 Q 5 5 0 44 Q -5 5 -38 0 Q -5 -5 0 -44 Z",
                  fill="#FFA320FF")
    heart = paper.group(at=(967, 210), rotation=12)
    heart.path("M 0 34 C -86 -17 -24 -67 0 -19 C 25 -68 86 -17 0 34 Z", fill=PINK)
    return paper


def pencil(hand, lift):
    pen = hand.group(rotation=-44, scale=(0.9, 0.94))
    pen.path("M 0 0 L 52 -24 L 52 24 Z", fill="#F7B46AFF").stroke(
        INK, width=7, join="round"
    )
    pen.path("M 0 0 L 18 -9 L 18 9 Z", fill=INK)
    box(pen, 134, 0, 181, 57, INK, 14)
    box(pen, 201, 0, 33, 44, PINK, 9)
    box(pen, 111, 0, 121, 44, "#FFBD21FF")
    box(pen, 111, -14, 121, 16, "#FFE888FF")
    box(pen, 111, 16, 121, 10, "#F78727FF")
    box(pen, 179, 0, 24, 44, INK)
    box(pen, 179, 0, 11, 44, "#B8EBE9FF")

    # Lift the pencil off the page only after the last stroke is complete.
    hand.y.linear([(lift, 0), (lift + 4, -44), (lift + 13, -400)], fill="freeze")
    hand.x.linear([(lift, 0), (lift + 13, 275)], fill="freeze")
