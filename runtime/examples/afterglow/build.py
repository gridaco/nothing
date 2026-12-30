"""Rebuild the original CC0 television and set with OpenUSD's usdcat.

Model in decimetres. The text layer owns all the paint and light emission.
The packed layer contains only rigid geometry and material bindings.
"""
import math
from pathlib import Path
import subprocess
import tempfile

PI = math.pi
STUDIO = Path(__file__).parent / "studio"


def point(x, y, z):
    return "(%.7g, %.7g, %.7g)" % (x, y, z)


def mesh(name, material, vertices, faces, normals=None):
    def array(values):
        return "[" + ", ".join(map(str, values)) + "]"

    lines = [
        f'def Mesh "{name}" (prepend apiSchemas = ["MaterialBindingAPI"]) {{',
        f'    rel material:binding = </Afterglow/Paint/{material}>',
        '    uniform token subdivisionScheme = "none"',
        f'    point3f[] points = {array(point(*p) for p in vertices)}',
        f'    int[] faceVertexCounts = {array(map(len, faces))}',
        f'    int[] faceVertexIndices = {array(i for face in faces for i in face)}',
    ]
    if normals:
        lines.append(f'    normal3f[] normals = {array(point(*n) for n in normals)} (interpolation = "vertex")')
    return "\n".join(lines + ["}"])


def box(name, paint, center, size, radius, bevel, *, up=False, angle=0, steps=9):
    """Sweep a round-cornered profile from back to front. Flat caps meet the rolled edge."""
    w, h, d = (v / 2 for v in size)
    assert 0 < bevel <= min(radius, d) and radius <= min(w, h)
    x, y, z = center
    a, b = math.cos(angle), math.sin(angle)

    def rotate(u, v, t):
        u, v = a * u - b * v, b * u + a * v
        return (u, t, -v) if up else (u, v, t)

    outline = []
    for i, (dx, dy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        for j in range(steps + 1):
            if j == steps and ((h if i % 2 else w) == radius):
                continue
            phi = (i + j / steps) * PI / 2
            outline.append((dx * (w - radius), dy * (h - radius), math.cos(phi), math.sin(phi)))
    count = len(outline)
    vertices, normals, faces = [], [], []
    for side in (-1, 1):
        for j in range(5):
            theta = (-4 + j if side == -1 else j) * PI / 8
            dr, dz = math.cos(theta), math.sin(theta)
            r = radius - bevel * (1 - dr)
            start = len(vertices)
            for ox, oy, nx, ny in outline:
                u, v, t = rotate(ox + r * nx, oy + r * ny, side * (d - bevel) + dz * bevel)
                vertices.append((x + u, y + v, z + t))
                normals.append(rotate(nx * dr, ny * dr, dz))
            if start:
                for k in range(count):
                    lo, hi = start + k, start + (k + 1) % count
                    faces.append((lo - count, hi - count, hi, lo))
    for i in range(1, count - 1):
        faces.extend([(0, i + 1, i), (start, start + i, start + i + 1)])
    return mesh(name, paint, vertices, faces, normals)


def dial(name, paint, x, y, z, r, d, *, up=False):
    return box(name, paint, (x, y, z), (2*r, 2*r, d), r, min(d*.35, .018, r*.4),
               up=up, steps=18 if r > .1 else 6)


def globe():
    vertices, normals, faces = [], [], []
    n = 80
    for j in range(41):
        lat = (j / 40 - .5) * PI
        for i in range(n):
            a = 2 * PI * i / n
            u, v, t = math.sin(a) * math.cos(lat), math.sin(lat), math.cos(a) * math.cos(lat)
            vertices.append((1.544 + .436*u, .436 + .436*v, 1.53 + .436*t))
            normals.append((u, v, t))
            if j:
                lo, hi = j*n + i, j*n + (i + 1) % n
                if j == 1:
                    faces.append((lo - n, hi, lo))
                elif j == 40:
                    faces.append((lo - n, hi - n, hi))
                else:
                    faces.append((lo - n, hi - n, hi, lo))
    return mesh("Ball", "Silver", vertices, faces, normals)


def sweep():
    curve = [(-3.6, 0), (-4.1, 0)]
    for i in range(1, 33):
        t = PI * i / 64
        curve.append((-4.1 - 1.5 * math.sin(t), 1.5 * (1 - math.cos(t))))
    curve.append((-5.6, 8))
    return mesh("Sweep", "Cove", [(x, y, z) for z, y in curve for x in (-40, 40)],
                [(i, i+1, i+3, i+2) for i in range(0, len(curve)*2 - 2, 2)])


def landscape():
    # A little paper theatre inside the bezel. Leave room for the corners.
    yield box("Sky", "Dusk", (-.66, 1.15, .72), (2.02, 1.51, .045), .25, .016)
    yield dial("Sun", "Sun", -.59, 1.211, .75, .444, .01)
    for i, (u, v, w) in enumerate([(-1.12, 1.59, .32), (-1.23, 1.54, .18),
                                   (-.146, 1.338, .44), (.03, 1.392, .22)]):
        yield box(f"Cloud{i}", "Apricot", (u, v, .762), (w, .022, .006), .011, .002, steps=4)
    for i, (u, v) in enumerate([(-1.36, 1.35), (-.31, 1.73), (.077, 1.61), (-.95, 1.774)]):
        for k in range(2):
            yield box(f"Star{i}_{k}", "Cream", (u, v, .758),
                      (.014, .08, .005), .007, .002, angle=k*PI/2, steps=3)
    hills = [
        ("Peach", [(-1.671, .95), (-1.36, 1.17), (-1.12, 1.04), (-.91, 1.13),
                   (-.54, .92), (-.13, 1.271), (.12, 1.03), (.342, 1.16)]),
        ("Wine", [(-1.671, 1.259), (-1.32, 1.11), (-1.2, 1.133), (-.96, .915),
                  (-.738, .866), (-.43, .998), (-.27, .91), (.1, 1.07), (.342, .957)]),
    ]
    for i, (paint, profile) in enumerate(hills):
        vertices = [(x, y, .77 + .004*i) for x, h in profile for y in (.755, h)]
        yield mesh(f"Hills{i}", paint, vertices,
                   [(k, k+2, k+3, k+1) for k in range(0, len(vertices)-2, 2)])
    yield box("Lake", "Lagoon", (-.66, .613, .776), (1.97, .411, .012), .162, .004)
    for i, (u, w) in enumerate([(-.58, 1.22), (-.5, .64), (-.655, .34),
                                 (-.531, .31), (-.644, .196), (-.571, .123)]):
        yield box(f"Ray{i}", "Apricot", (u, .79-i*.057, .79), (w, .023, .007),
                  .011, .002, steps=4)

def bezel():
    # An open lip in front of the diorama hides the square ends of the cutouts.
    rings = [(.675, 2.192, 1.615, .296), (.748, 2.154, 1.604, .292),
             (.807, 2.052, 1.534, .265), (.819, 2.018, 1.504, .263),
             (.819, 1.938, 1.424, .243), (.797, 1.88, 1.375, .216)]
    vertices, faces = [], []
    for z, w, h, r in rings:
        start = len(vertices)
        for i, (dx, dy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
            for j in range(13):
                phi = (i + j / 12) * PI / 2
                vertices.append((-.66 + dx * (w/2 - r) + r * math.cos(phi),
                                 1.15 + dy * (h/2 - r) + r * math.sin(phi), z))
        if start:
            for k in range(52):
                lo, hi = start + k, start + (k + 1) % 52
                faces.append((lo - 52, hi - 52, hi, lo))
    return mesh("Hood", "Ink", vertices, faces)


def receiver():
    # Split enamel cabinet, inset trim and rubber feet.
    for i, x in enumerate((-1.44, .93)):
        for j, z in enumerate((-.37, .39)):
            yield dial(f"Foot{i}_{j}", "Rubber", x, .099, z, .126, .198, up=True)
            yield dial(f"Toe{i}_{j}", "Brass", x, .13, z, .14, .064, up=True)
    for name, paint, z, depth, bevel in [
        ("Back", "Vermilion", -.168, .91, .102),
        ("Gasket", "Rubber", .293, .014, .004),
        ("Face", "Vermilion", .458, .311, .11),
    ]:
        yield box(name, paint, (-.25, 1.148, z), (3.37, 1.94, depth), .353, bevel)
    for name, paint, z, w, h, depth, radius, bevel in [
        ("Belt", "Brass", .599, 3.119, 1.695, .096, .251, .034),
        ("Fascia", "Cream", .631, 3.078, 1.659, .064, .225, .027),
        ("Liner", "Rubber", .674, 2.19, 1.621, .099, .283, .047),
        ("Rim", "Brass", .714, 2.073, 1.558, .036, .255, .016),
    ]:
        x = -.25 if name in ("Belt", "Fascia") else -.66
        yield box(name, paint, (x, 1.15, z), (w, h, depth), radius, bevel)
    yield mesh("Floor", "Pool", [(-40,0,10), (40,0,10), (40,0,-3.6), (-40,0,-3.6)], [(0,1,2,3)])
    yield mesh("Bounce", "Cove", [(40,0,10), (-40,0,10), (-40,25,10), (40,25,10)], [(0,1,2,3)])
    yield from landscape()
    yield bezel()
    for i in range(9):
        yield box(f"Grille{i}", "Rubber", (.855, .506+i*.065, .661),
                  (.576, .031, .018), .015, .008, steps=5)
    for i in range(8):
        yield box(f"Vent{i}", "Rubber", (1.431, .589+i*.076, -.179),
                  (.024, .041, .59), .012, .009, steps=3)
    for i in range(15):
        a = (i - 7) * .296
        yield box(f"Tick{i}", "Rubber", (.855 + .301*math.sin(a), 1.5 + .301*math.cos(a), .663),
                  (.013, .061 if i % 2 else .035, .007), .006, .002, angle=-a, steps=3)
    yield dial("Recess", "Rubber", .855, 1.5, .675, .257, .04)
    yield dial("Volume", "Brass", .855, 1.5, .737, .226, .124)
    yield dial("Inlay", "Ink", .855, 1.5, .795, .192, .022)
    yield box("Pointer", "Cream", (.92, 1.59, .806), (.027, .119, .01), .012, .004, angle=-.614)
    yield dial("Lamp", "Sun", .855, 1.153, .67, .031, .021)
    for i in range(4):
        yield box(f"Button{i}", ("Ink", "Ink", "Ink", "Cream")[i],
                  (.37+.186*i, 2.156, -.01), (.154, .209, .11), .038, .022, up=True)
    for i, x in enumerate((-1.365, -.03)):
        yield box(f"Bracket{i}", "Brass", (x, 2.228, -.08), (.072, .139, .28), .031, .018, up=True)
    yield box("Handle", "Ink", (-.698, 2.375, -.08), (1.457, .149, .132), .063, .041, up=True)


def main():
    geometry = [sweep(), globe(), *receiver()]
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "set.usda"
        source.write_text('#usda 1.0\n( metersPerUnit = 0.1\n upAxis = "Y" )\n'
                          'def Xform "Afterglow" {\n' + "\n".join(geometry) + "\n}\n")
        binary = source.with_suffix(".usdc")
        subprocess.run(["usdcat", source, "-o", binary], check=True)
        (STUDIO / "set.usdc").write_bytes(binary.read_bytes())


if __name__ == "__main__":
    main()
