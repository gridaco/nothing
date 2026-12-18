"""Paper flowers, sets and project assembly for the BLOOM film. Original vectors, CC0."""

import nothing as n
from nothing.edit import Composition, Shot

PINK, PINE, SUN = "#FFACD6FF", "#083E2AFF", "#FFEA63FF"
RED, MILK = "#FF481AFF", "#FFFAE4FF"
SANS = "Helvetica Neue"


def stage(paper):
    return n.Scene(1920, 1080, fps=60, background=paper)


def scale(group, keys):
    for axis in group.scale_x, group.scale_y:
        axis.linear(keys, fill="freeze")


def flower(parent, at, petals, heart, count=8):
    """A flower of radius 100 with the pivot in the middle of its disk."""
    head = parent.group(at=at)
    for j in range(count):
        ray = head.group(rotation=j * 360 / count, scale=(8 / count, 1))
        ray.path("M0 0 C-19 -18 -55 -96 -4 -100 C52 -104 20 -15 0 0 Z", fill=petals)
    head.circle(at=(0, 0), r=28, fill=heart)
    return head


def garden():
    scene = stage(PINK)
    for x, y, r, petals, heart, count in [
        (83, 4, 263, RED, SUN, 8), (655, -54, 249, MILK, PINE, 12),
        (1303, -262, 482, SUN, RED, 7), (1870, 92, 169, RED, PINE, 10),
        (93, 1120, 302, SUN, RED, 10), (578, 963, 147, RED, PINE, 7),
        (1060, 1265, 390, MILK, RED, 12), (1777, 1172, 370, RED, SUN, 8),
    ]:
        head = flower(scene, (x, y), petals, heart, count)
        direction = 1 if y < 540 else -1
        head.rotation.linear([(0, 0), (60, 52 * direction), (131, 82 * direction)], fill="freeze")
        scale(head, [(0, r / 100), (42, r / 118), (99, r / 108), (131, r / 75)])
    return scene


def blossoms(scene, left, right, sx):
    size = .26 * sx
    small = flower(scene, (right, 542), MILK, RED, 10)
    small.rotation.linear([(0, 120), (131, -150)], fill="freeze")
    scale(small, [(0, 0), (60, 0), (71, 1.2*size), (78, .9*size), (86, size)])
    main = flower(scene, (left, 542), RED, SUN)
    main.rotation.linear([(0, -90), (72, 30), (103, 60), (131, 225)], fill="freeze")
    scale(main, [(0, 0), (48, 0), (61, 1.2*size), (69, .9*size), (78, size), (99, size),
                 (105, .75*size), (113, 1.85), (121, 7), (126, 19), (131, 50)])


def invitation(info):
    details = info.group(opacity=0)
    details.opacity.linear([(93, 0), (109, 1)], fill="freeze")
    details.y.linear([(93, 38), (109, 0)], fill="freeze")
    for y, copy in [(815, "SUN 18 APR     10 AM – 5 PM"), (899, "SEONGSU, SEOUL")]:
        details.text(copy, at=(0, y), font=SANS, size=60, weight=700, anchor="middle", fill=MILK)


def wheel(scene):
    """Start with the flower filling the screen, then make room for the date."""
    seal = scene.group(at=(960, 540))
    seal.x.linear([(0, 960), (40, 960), (53, 915), (73, 465), (84, 503), (96, 493)],
                  fill="freeze")
    scale(seal, [(0, 14), (5, 6.5), (12, 2.15), (23, 1.02), (34, 1.12),
                 (51, 1.1), (75, .8), (96, .85)])
    head = flower(seal, (0, 0), RED, SUN)
    scale(head, [(0, 3), (25, 2.8), (209, 3.05)])
    head.rotation.linear([(0, -70), (40, 40), (209, 114)], fill="freeze")
    return seal.path("M0 -336 C185.57 -336 336 -185.57 336 0 "
                     "C336 185.57 185.57 336 0 336 C-185.57 336 -336 185.57 -336 0 "
                     "C-336 -185.57 -185.57 -336 0 -336 Z")


def save(folder, opening, wave, poster):
    cover = Composition(1920, 1080, fps=60)
    cover.place(Shot("poster", poster, frames=210), start=0, duration=1, source_start=150)
    folder.mkdir(parents=True)
    (folder / "thumbnail.nothing").write_bytes(cover.files()["main.nothing"])
    (folder / "opening.nothing").write_bytes(opening.ncf())
    (folder / "wave.nothing").write_bytes(wave.ncf())
    (folder / "poster.nothing").write_bytes(poster.ncf())
    (folder / "composition.timeline").write_text(
        '#timeline 0.9\ncomposition fps 60/1 size 1920x1080\n'
        'marker name at 80f "The letters settle"\n'
        'marker market at 196f "Read the wave"\n'
        'marker poster at 420f "The invitation"\n'
        '[0,132) V1 opening.nothing\n'
        '[132,270) V1 wave.nothing\n'
        '[270,480) V1 poster.nothing\n',
        encoding="utf-8",
    )
