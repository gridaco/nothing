"""The cat's pupils and a bee follow the same flight. Original vector artwork for Nothing (CC0)."""

import nothing as n

INK = "#201734FF"
IRIS = "#A7F8C1FF"
PAPER = "#FFF7E4FF"
PINK = "#FE8AB2FF"
HONEY = "#FFD44BFF"


def eye(scene, side, flight):
    socket = scene.group(at=(640 + side*178, 326))
    socket.scale_y.linear([(62, 1), (65, .6), (67, .035), (70, .035),
                           (73, 1.07), (76, 1)], fill="freeze")
    socket.circle(at=(0, 0), r=121, fill=IRIS)
    pupil = socket.group()
    # Leave the pupil inside the iris even when the bee flies offscreen.
    pupil.x.linear([(t, max(-36, min(36, (x-640)*.077 - side*21))) for t, x, y in flight])
    pupil.y.linear([(t, (y-326)*.104) for t, x, y in flight])
    pupil.circle(at=(0, 0), r=70, fill="#120F25FF")
    pupil.circle(at=(-27, -32), r=19, fill=PAPER)
    pupil.circle(at=(-5, -48), r=7, fill=PAPER)


def bee(scene, flight):
    insect = scene.group()
    insect.x.linear([(t, x) for t, x, y in flight])
    insect.y.linear([(t, y) for t, x, y in flight])
    insect.rotation.linear([(0, -21), (23, 28), (41, -10), (65, 8),
                            (74, -40), (96, -4)])
    wings = insect.group()
    wings.scale_y.linear([(i, .36 if i % 4 else 1) for i in range(0, 97, 2)])
    for sign in (-1, 1):
        wing = wings.group(rotation=sign*37)
        wing.rect(at=(0, -31), width=24, height=54, radius=12, fill=PAPER)
    insect.rect(at=(0, 0), width=86, height=60, radius=30, fill="#492945FF")
    insect.rect(at=(0, 0), width=76, height=50, radius=25, fill=HONEY)
    for x in (-19, 1):
        insect.rect(at=(x, 0), width=10, height=50, radius=4, fill="#492945FF")
    insect.circle(at=(23, -5), r=5, fill=INK)
    insect.circle(at=(22, 7), r=5, fill=PINK)


def backdrop():
    scene = n.Scene(1280, 720, fps=24, background="#BA96FAFF")
    for side in (-1, 1):
        ear = scene.group(at=(640, 0), scale=(side, 1))
        ear.path("M114 187 Q458 -44 468 28 Q502 216 406 416 Z", fill=INK)
        ear.path("M239 175 Q416 48 427 77 Q436 159 400 260 Z", fill="#8851ADFF")
    scene.path("M105 722 C92 406 140 119 640 119 C1140 119 1188 406 1175 722 Z", fill=INK)
    flight = [(0, 95, 191), (12, 343, 115), (22, 606, 68), (31, 826, 107),
              (40, 895, 93), (48, 809, 116), (56, 655, 214), (64, 640, 335),
              (68, 648, 351), (75, 742, 229), (84, 996, 182), (96, 1350, 23)]
    for side in (-1, 1):
        eye(scene, side, flight)
        cheek = scene.group(at=(640, 0), scale=(side, 1))
        cheek.rect(at=(311, 409), width=68, height=27, radius=14, fill=PINK)
        for i in range(3):
            cheek.path(f"M281 {455+i*13} Q435 {433+i*37} 577 {401+i*69}").stroke(
                "#A688D8FF", width=7, cap="round")
        cheek.path("M0 427 Q18 468 47 442").stroke(PAPER, width=7, cap="round")
    scene.group(at=(640, 407)).path(
        "M-24 0 Q-33 -10 0 -10 Q33 -10 24 0 L5 18 Q0 23 -5 18 Z", fill=PINK)
    bee(scene, flight)
    return scene
