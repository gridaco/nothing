"""Little streets for delivery.py. All coordinates are local to the map."""

INK = "#263451FF"
MILK = "#FFF9E4FF"
PEACH = "#FFD69BFF"
RED = "#F84745FF"
BLUE = "#4547CFFF"
LEAF = "#26926BFF"


def box(parent, x, y, w, h, color, radius=0):
    parent.rect(at=(x, y), width=w, height=h, fill=color, radius=radius)


def tree(parent, x, y, size):
    tree = parent.group(at=(x, y), scale=(size, size))
    tree.circle(at=(5, 8), r=22, fill="#2347342B")
    tree.circle(at=(0, 0), r=22, fill=LEAF)
    tree.circle(at=(-3, -5), r=18, fill="#68C56AFF")
    tree.circle(at=(-8, -10), r=6, fill="#AAE478FF")


def block(parent, x, y, w, h, color=PEACH):
    box(parent, x, y, w, h, color, 33)
    for side in [-1, 1]:
        for dy in [-9, 9]:
            box(parent, x + side * (w / 2 - 15), y + dy, 6, 12, "#52534024", 3)


def roof(parent, x, y, w, h, color):
    box(parent, x + 4, y + 7, w, h, "#8D564338", 9)
    box(parent, x, y, w, h, color, 9)
    box(parent, x, y - h / 5, w, h * 0.58, "#FFFFFF58", 8)
    box(parent, x - w / 4, y - 5, 12, 17, "#A653433B", 3)


def bakery(scene):
    shop = scene.group(at=(160, 160))
    box(shop, 4, 14, 171, 134, "#9C513034", 12)
    box(shop, 0, 6, 166, 130, INK, 12)
    box(shop, 0, 6, 154, 118, "#FFE9ADFF", 8)
    box(shop, 0, 30, 41, 77, INK, 6)
    box(shop, 0, 35, 29, 62, "#8AE1DFFF", 3)
    for x in [-49, 49]:
        box(shop, x, 24, 38, 53, INK, 6)
        box(shop, x, 24, 28, 43, "#82DDE3FF", 3)
        box(shop, x, 21, 35, 5, INK)
    box(shop, 0, -35, 190, 75, INK, 12)
    for i in range(9):
        x = (i - 4) * 20
        paint = RED if i % 2 == 0 else MILK
        box(shop, x, -38, 20, 56, paint, 3)
        shop.circle(at=(x, -12), r=10, fill=paint)
    box(shop, 0, -83, 88, 46, INK, 23)
    box(shop, 0, -83, 76, 35, "#FFB546FF", 17)
    for x in [-18, 0, 18]:
        box(shop.group(at=(x, -89), rotation=28), 0, 0, 6, 16, MILK, 3)


def house(page):
    home = page.group(at=(1120, 165))
    box(home, 4, 33, 150, 79, "#9C513034", 9)
    box(home, 0, 28, 138, 75, INK, 6)
    box(home, 0, 29, 126, 62, "#FFAE55FF", 4)
    box(home, 37, -40, 21, 49, INK, 3)
    home.path("M -86 -4 L 0 -80 L 86 -4 Z", fill=BLUE).stroke(INK, width=7, join="round")
    home.circle(at=(0, -30), r=12, fill=MILK)
    box(home, -29, 37, 34, 50, INK, 7)
    home.circle(at=(-20, 39), r=3, fill=MILK)
    box(home, 26, 29, 39, 36, INK, 4)
    for x in (18, 34):
        box(home, x, 29, 12, 25, MILK, 2)


def town(page):
    for side in (-1, 1):
        x = 640 + side * 480
        block(page, x, 106, 332, 264, "#BCE695FF")
        block(page, x, 417, 332, 183)
        block(page, x, 664, 332, 236, "#BCE695FF")
        for dx in (-1, 1):
            for y in (64, 198, 595):
                tree(page, x + dx * 125, y, 0.96)
            roof(page, x + 61 * dx, 398, 96, 85, "#F5986CFF")
            tree(page, x + dx * 97, 470, 0.78)
        roof(page, x, 642, 133, 81, "#7BA6CEFF")

        x = 640 + side * 178
        block(page, x, 29, 141, 193)
        roof(page, x, 39, 87, 77, "#F5986CFF")
        block(page, x, 340, 141, 294, "#BCE695FF")
        block(page, x, 673, 141, 235)
        for j in range(4):
            tree(page, x + (-1) ** j * 23, 242 + 62 * j, 1.02)
        roof(page, x, 612, 84, 63, "#FF9363FF")
        roof(page, x, 694, 84, 63, "#FF9363FF")
    bakery(page)
    house(page)

    # The two bridges are permanent. Only the courier changes route.
    river = page.path("M 640 -50 C 521 245 759 475 640 770")
    river.stroke("#7ACBA9FF", width=172)
    river.stroke("#52C9ECFF", width=149)
    for i in range(9):
        x, y = 601 + 9 * i + (-1) ** i * 22, -42 + i * 81
        ripple = page.group(at=(x, y))
        ripple.y.linear([(0, y), (95, y + 100)], fill="freeze")
        box(ripple, 0, 0, 39, 6, "#BEF9FFFF", 3)
        box(ripple, 21, 12, 20, 4, "#BEF9FFFF", 2)
    boat = river.attach(along=0.13)
    boat.along.linear([(0, 0.13), (95, 0.86)], fill="freeze")
    box(boat, 0, 28, 56, 8, "#196C9844", 4)
    boat.path("M -33 9 L 33 9 L 21 25 L -20 25 Z", fill=INK)
    boat.path("M -25 4 L -3 -38 L -3 4 Z", fill=MILK)
    boat.path("M 3 4 L 3 -30 L 26 4 Z", fill="#FFE66BFF")
    for x, y in [(604, 160), (676, 520)]:
        box(page, x, y + 7, 213, 80, "#24336126", 9)
        box(page, x, y, 230, 72, MILK, 4)
        for edge in (y - 36, y + 36):
            box(page, x, edge, 220, 9, "#E68055FF", 4)
            for end in (x - 105, x + 105):
                box(page, end, edge, 16, 16, "#A85D40FF", 4)


def stop(parent):
    parent.circle(at=(0, 0), r=15, fill=INK)
    parent.circle(at=(0, 0), r=9, fill=MILK)


def arrowhead(parent):
    # The nose is the local origin. The body trails the moving endpoint.
    parent.path("M 0 0 L -68 -32 L -53 0 L -68 32 Z", fill=RED).stroke(
        INK, width=6, join="round"
    )
    parent.path("M -9 0 L -61 -25 L -52 0 Z", fill="#FF9480FF")


def delivered(page, frame):
    heart = page.group(at=(1120, 155), opacity=0)
    heart.opacity.hold([(0, 0), (frame, 1)], fill="freeze")
    heart.y.linear([(frame, 155), (frame + 7, 80), (frame + 12, 99)], fill="freeze")
    for axis in (heart.scale_x, heart.scale_y):
        axis.linear([(frame, 0.1), (frame + 7, 1.28), (frame + 12, 1)], fill="freeze")
    heart.path("M 0 36 C -85 -12 -28 -63 0 -26 C 28 -63 85 -12 0 36 Z",
               fill=RED).stroke(MILK, width=7, join="round")
