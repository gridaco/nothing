"""A summer drive. Coordinates are in the world shared by both cameras."""

INK = "#202442FF"
CREAM = "#FFF6DAFF"
RED = "#F85138FF"
HONEY = "#FFBA32FF"
TEAL = "#2DAEADFF"


def box(parent, x, y, width, height, color, radius=0):
    parent.rect(at=(x, y), width=width, height=height, radius=radius, fill=color)


def shore(world):
    box(world, 1040, 200, 2200, 400, "#87DEEAFF")
    world.circle(at=(908, 137), r=86, fill="#FFDE76FF")
    for x, y in [(84, 172), (420, 94), (972, 182), (1340, 92), (1800, 172)]:
        box(world, x, y, 203, 32, CREAM, 16)
        for dx, radius in [(-52, 35), (0, 54), (51, 29)]:
            world.circle(at=(x+dx, y-6), r=radius, fill=CREAM)
    for x, y in [(646, 138), (711, 96), (1148, 134), (1232, 186)]:
        world.group(at=(x, y)).path("M-23 0 Q-9 -4 0 9 Q7 -4 23 0").stroke(
            INK, width=5, cap="round", join="round")
    box(world, 1040, 392, 2200, 234, TEAL)
    box(world, 1040, 312, 2200, 74, "#48CFCBFF")
    for i in range(29):
        box(world, i*73, 289 + 13*(7*i % 9), 26 + (i*13 % 55), 5, "#ABF4DCFF", 3)
    for x in [86, 718, 1180, 1810]:
        boat = world.group(at=(x, 323))
        boat.path("M-48 0 L48 0 L32 16 L-33 16 Z", fill=INK)
        boat.path("M-6 -90 L-6 -6 L-45 -6 Z", fill=CREAM)
        boat.path("M0 -78 L0 -6 L48 -6 Z", fill=RED)

    tower = world.group(at=(1515, 326))
    tower.path("M-246 0 Q-196 -53 -95 -42 Q45 -102 218 0 Z", fill="#298473FF")
    tower.path("M-44 -55 L-29 -214 L29 -214 L44 -55 Z", fill=CREAM)
    tower.path("M-35 -148 L-32 -189 L32 -189 L35 -148 Z", fill=RED)
    tower.path("M-42 -73 L-38 -113 L38 -113 L42 -73 Z", fill=RED)
    box(tower, 0, -234, 53, 48, INK)
    box(tower, 0, -235, 34, 30, HONEY)
    box(tower, 0, -209, 98, 12, INK, 5)
    tower.path("M-43 -258 L0 -298 L43 -258 Z", fill=RED)

    for x in range(10, 2100, 160):
        box(world, x, 472, 14, 114, "#91BEC1FF", 5)
    box(world, 1040, 431, 2200, 22, "#6292A0FF")
    box(world, 1040, 424, 2200, 10, CREAM)
    box(world, 1040, 618, 2200, 266, "#646788FF")
    box(world, 1040, 494, 2200, 17, "#DECCACFF")
    for x in range(0, 2200, 219):
        box(world, x, 628, 133, 11, CREAM, 5)


def puppy(parent):
    dog = parent.group(at=(-48, -67), scale=(0.9, 0.9))
    dog.rotation.linear([(0, -4), (37, -4), (50, -13), (66, -13), (78, -4)])
    brown = "#86412FFF"
    dog.circle(at=(-4, 52), r=36, fill=CREAM)
    box(dog, -2, 38, 65, 15, TEAL, 6)
    dog.circle(at=(0, -3), r=43, fill=CREAM)
    dog.circle(at=(24, 12), r=21, fill=INK)
    tongue = dog.group(at=(32, 20))
    tongue.scale_y.linear([(i, 1 if i % 10 == 0 else 0.64) for i in range(0, 96, 5)])
    box(tongue, 0, 13, 17, 31, "#FF6772FF", 8)
    box(dog, 28, 5, 67, 32, CREAM, 16)
    box(dog, 57, -8, 22, 17, INK, 8)
    dog.circle(at=(61, -11), r=2.5, fill="white")
    eye = dog.group(at=(18, -19))
    eye.scale_y.linear([(52, 1), (54, 0.12), (56, 0.12), (58, 1)])
    eye.circle(at=(0, 0), r=6.3, fill=INK)
    eye.circle(at=(2, -2), r=2, fill="white")
    dog.circle(at=(4, 7), r=8, fill="#FFAC81FF")
    ear = dog.group(at=(-24, -26))
    ear.rotation.linear([(i, -5 if i % 12 == 0 else 15) for i in range(0, 97, 6)])
    ear.path("M10 5 C6 -35 -44 2 -94 -17 C-81 27 1 46 10 5 Z", fill=brown)


def van(parent):
    box(parent, 0, 92, 423, 20, "#34325865", 10)
    body = parent.group()
    body.y.linear([(i, 0 if i % 12 == 0 else -4) for i in range(0, 97, 6)])
    box(body, -16, -16, 372, 189, RED, 40)
    box(body, -16, -64, 372, 121, CREAM, 41)
    box(body, -80, -65, 218, 90, "#416983FF", 17)
    box(body, 97, -65, 108, 90, "#37708AFF", 17)
    body.path("M62 -110 L91 -110 L145 -23 L116 -20 Z", fill="#6BABBFFF")
    puppy(body)
    box(body, 5, 18, 414, 77, RED, 24)
    box(body, 3, -11, 400, 13, HONEY, 6)
    for x in [-78, -30]:
        box(body, x, -20, 27, 21, CREAM, 10)
    for x in (-102, 45):
        box(body, x, -133, 16, 18, INK)
    box(body, -28, -150, 378, 21, HONEY, 11)
    box(body, -28, -155, 375, 9, "#FFDA68FF", 4)
    for x in [-175, -163, -151]:
        box(body, x, 17, 6, 20, "#B93131FF", 3)
    box(body, 203, 17, 19, 28, CREAM, 8)
    box(body, 0, 60, 444, 20, CREAM, 10)
    for x in [-124, 127]:
        wheel = parent.group(at=(x, 58))
        wheel.rotation.linear([(0, 0), (96, 1440)])
        for r, color in [(43, INK), (27, CREAM), (16, HONEY)]:
            wheel.circle(at=(0, 0), r=r, fill=color)
        wheel.circle(at=(0, -10), r=4, fill=INK)
