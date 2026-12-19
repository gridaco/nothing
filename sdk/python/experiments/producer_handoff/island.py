"""Private supplier recipe. Run in Blender 5.3 with -- colors.json directory [pictures ...]."""

import json
import random
import sys
from math import cos, pi, sin, tan
from pathlib import Path

import bpy
from mathutils import Vector


def rgb(code):
    def linear(value):
        return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4

    return tuple(linear(channel / 255) for channel in bytes.fromhex(code.lstrip("#"))) + (1,)


def material(code, glow=False):
    key = (code, glow)
    if key not in colors:
        mat = bpy.data.materials.new(code)
        nodes = mat.node_tree.nodes
        kind = "ShaderNodeEmission" if glow else "ShaderNodeBsdfDiffuse"
        shader = nodes.new(kind)
        shader.inputs["Color"].default_value = rgb(code)
        mat.node_tree.links.new(shader.outputs[0], nodes["Material Output"].inputs[0])
        if glow:
            mat.cycles.emission_sampling = "NONE"
        colors[key] = mat
    return colors[key]


def paint(obj, color, bevel=0):
    obj.data.materials.append(material(color) if isinstance(color, str) else color)
    if bevel:
        edge = obj.modifiers.new("Round edges", "BEVEL")
        edge.width = bevel
        edge.segments = 3
        edge.harden_normals = True
    return obj


def mesh(points, faces, color, bevel=0):
    data = bpy.data.meshes.new("Model")
    data.from_pydata(points, [], faces)
    obj = bpy.data.objects.new("Part", data)
    scene.collection.objects.link(obj)
    return paint(obj, color, bevel)


def ball(p, radii, color, rough=False):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1 if rough else 2, location=p)
    obj = bpy.context.object
    obj.scale = radii
    if not rough:
        for face in obj.data.polygons:
            face.use_smooth = True
    return paint(obj, color)


def cone(p, base, top, height, color, bevel=0.02):
    bpy.ops.mesh.primitive_cone_add(
        vertices=40, radius1=base, radius2=top, depth=height, location=p
    )
    return paint(bpy.context.object, color, bevel)


def beam(a, b, width, color):
    u, v = Vector(a), Vector(b)
    obj = cone((u + v) / 2, width, width, (u - v).length, color, 0)
    obj.rotation_euler = (v - u).to_track_quat("Z", "Y").to_euler()


def block(p, dimensions, color, bevel=0.03):
    bpy.ops.mesh.primitive_cube_add(location=p)
    obj = bpy.context.object
    obj.dimensions = dimensions
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    return paint(obj, color, bevel)


def distance():
    # Paint the sunset on a backdrop behind the water.
    for z, above, low, high in [
        (-3, -0.5, "fff6bb", "ffca83"),
        (-0.5, 1.25, "ffca83", "ff966e"),
        (1.25, 3, "ff966e", "c66989"),
    ]:
        mat = bpy.data.materials.new("Sky")
        nodes = mat.node_tree.nodes
        shader = nodes.new("ShaderNodeEmission")
        mat.cycles.emission_sampling = "NONE"
        mat.node_tree.links.new(nodes.new("ShaderNodeVertexColor").outputs[0], shader.inputs[0])
        mat.node_tree.links.new(shader.outputs[0], nodes["Material Output"].inputs[0])
        panel = mesh(
            [(-9, 17, z), (9, 17, z), (9, 17, above), (-9, 17, above)], [(0, 1, 2, 3)], mat
        )
        tint = panel.data.color_attributes.new(name="Sky", type="FLOAT_COLOR", domain="CORNER")
        for corner, color in zip(tint.data, (low, low, high, high)):
            corner.color = rgb(color)
    sun = material("fff7c4", True)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=64, ring_count=48, location=(-4.35, 14, 0.2))
    disc = paint(bpy.context.object, sun)
    disc.scale = (1.58, 0.1, 1.63)
    for x, z, w in [
        (-7.1, 1.6, 1.6),
        (-6.0, 1.49, 2),
        (-1.7, 0.82, 1.8),
        (-0.1, 0.93, 1.1),
        (6.7, 1.68, 2.4),
        (5.2, 1.54, 1.45),
    ]:
        ball((x, 13.4, z), (w, 0.05, 0.045), material("ffdc9b", True))
    for y, tint, left, right in [
        (12.8, "df8882", [-9, -7, -6, -5, -4.3], [-2.5, 0, 2, 3, 5, 7, 9]),
        (11.9, "995b78", [-9, -8, -7, -6.5, -5], [0, 3, 5, 6.5, 7, 8, 9]),
    ]:
        for xs, heights in [
            (left, [1.4, 1.1, 0.5, 0.45, -0.4]),
            (right, [-0.4, 0.65, 0.43, 0.8, 0.55, 1.4, 1.0]),
        ]:
            points = [(x, y, h) for x, h in zip(xs, heights)]
            points.extend([(xs[-1], y, -1), (xs[0], y, -1)])
            mesh(points, [tuple(range(len(points)))], material(tint, True))
    for x, z, size in [(-2.5, 2.9, 0.32), (-1.15, 3.37, 0.43), (-0.25, 3.1, 0.2)]:
        for side in (-1, 1):
            wing = ball((x + size * side * 0.5, 8, z), (size * 0.56, 0.035, 0.04), navy)
            wing.rotation_euler.y = -side * 0.43


def island():
    x, y = 2.45, 3.6
    rock = ["454263", "60455c", "7f5360", "a96159"]
    ball((x, y, 0.12), (3.25, 2.8, 0.95), rock[0])
    for i in range(24):
        a = i * pi / 12
        radius = rng.uniform(0.46, 0.99)
        stone = ball(
            (x + 2.85 * cos(a), y + 2.25 * sin(a), 0.15),
            (radius * 1.4, radius, radius),
            rng.choice(rock),
            True,
        )
        stone.rotation_euler = (0.4, a, a * 0.3)
    for dx, dy, r in [
        (-4.1, -0.35, 0.4),
        (-4.8, 0, 0.22),
        (4.3, 0, 0.44),
        (3.5, -1.2, 0.4),
        (3.9, -1.25, 0.28),
        (-2.1, -3.2, 0.45),
    ]:
        ball((x + dx, y + dy, 0), (1.45 * r, r, r), rock[0], True)
    ball((x, y, 0.7), (3.15, 2.6, 0.45), "989947")
    for dx, dy, h in [
        (-2.45, 0.7, 1.4),
        (-2.03, 0.9, 1.8),
        (-0.7, 1, 1.6),
        (1.05, 0.35, 1.35),
        (1.7, 0.45, 1.94),
        (2.1, -0.4, 1.45),
        (2.5, -0.6, 1.04),
        (1.1, -1.55, 0.83),
    ]:
        beam((x + dx, y + dy, 0.77), (x + dx, y + dy, 1.6), 0.065, navy)
        for j, color in enumerate(["10495a", "1b6a60", "419166"]):
            cone(
                (x + dx, y + dy, 0.94 + h * (0.4 + j * 0.18)),
                h * (0.26 - 0.04 * j),
                0.035,
                h * 0.57,
                color,
            )
    # Keeper's cottage and two roof pitches.
    block((1.08, 2.79, 1.42), (1.43, 1.1, 0.83), ivory)
    for side in (-1, 1):
        roof = block((1.08, 2.79 + side * 0.32, 1.99), (1.64, 0.81, 0.14), red)
        roof.rotation_euler.x = -side * 0.52
    block((0.62, 2.83, 2.18), (0.22, 0.26, 0.59), navy)
    for dx in (-0.37, 0.37):
        block((1.08 + dx, 2.23, 1.49), (0.25, 0.05, 0.32), navy)
        block((1.08 + dx, 2.19, 1.49), (0.17, 0.04, 0.23), lamp)
    # Tower.
    for i in range(5):
        cone(
            (x, y, 1.36 + i * 0.49),
            0.69 - i * 0.048,
            0.642 - i * 0.048,
            0.49,
            ivory if i % 2 == 0 else red,
            0.005,
        )
    cone((x, y, 1.11), 0.82, 0.78, 0.23, navy)
    block((x, y - 0.65, 1.51), (0.37, 0.14, 0.65), navy)
    for z in (2.32, 3.28):
        ball((x - 0.09, y - 0.69 + (z - 1.1) * 0.098, z), (0.11, 0.06, 0.15), navy)
    cone((x, y, 3.6), 0.49, 0.72, 0.22, navy)
    cone((x, y, 3.72), 0.81, 0.81, 0.1, navy)
    cone((x, y, 4.08), 0.43, 0.43, 0.67, lamp)
    for i in range(12):
        a = i * pi / 6
        cone((x + 0.77 * cos(a), y + 0.77 * sin(a), 3.9), 0.019, 0.019, 0.39, navy, 0)
        if i % 2 == 0:
            cone((x + 0.45 * cos(a), y + 0.45 * sin(a), 4.08), 0.044, 0.044, 0.7, navy, 0)
    bpy.ops.mesh.primitive_torus_add(major_radius=0.77, minor_radius=0.025, location=(x, y, 4.09))
    paint(bpy.context.object, navy)
    cone((x, y, 4.47), 0.65, 0.62, 0.1, navy)
    cone((x, y, 4.72), 0.64, 0.1, 0.46, red)
    ball((x, y, 4.99), (0.1, 0.1, 0.14), navy)


def boat(accent):
    bpy.ops.object.empty_add()
    root = bpy.context.object
    # A clinker hull, with upswept ends.
    sections = [
        (-1.68, 0.24, 0.12),
        (-1.18, 0.46, 0.03),
        (0, 0.56, 0),
        (0.9, 0.46, 0.02),
        (1.92, 0.01, 0.21),
    ]
    last = None
    for z, size, color in [
        (-0.24, 0.72, navy),
        (0.22, 0.92, navy),
        (0.3, 0.95, "ffb531"),
        (0.46, 1, ivory),
        (0.53, 1.02, "994427"),
    ]:
        edge = [
            (x * size, r * side * size, z + rise)
            for side in (-1, 1)
            for x, r, rise in sections[::-side]
        ]
        if last:
            faces = [(i, (i + 1) % 10, (i + 1) % 10 + 10, i + 10) for i in range(10)]
            mesh(last + edge, faces, color, 0.014)
        last = edge
    mesh(last, [tuple(range(10))], "b55b37")
    for x in (-0.74, -0.25, 0.23, 0.7):
        ball((x, -0.52 + abs(x) * 0.065, 0.37), (0.071, 0.04, 0.071), navy)
    beam((0.12, 0, 0.42), (0.12, 0, 4.05), 0.047, navy)
    beam((-1.52, 0.02, 0.78), (0.16, 0.02, 0.78), 0.035, navy)
    mesh([(0.12, 0, 4.03), (-0.56, 0, 3.93), (0.12, 0, 3.8)], [(0, 1, 2)], "ffbe36")
    for side, width, height in [(-1, 1.62, 2.93), (1, 1.49, 2.42)]:
        points = []
        faces = []
        for j in range(13):
            v = j / 12
            for i in range(13):
                u = i / 12
                x = 0.12 + side * (0.081 + u * width * (1 - v * 0.985))
                y = -(0.4 * sin(u * pi) + 0.14 * u) * (1 - v)
                z = 0.855 + height * v + 0.1 * u * (1 - v)
                points.append((x, y, z))
                if i * j:
                    k = len(points) - 1
                    faces.append((k - 14, k - 13, k, k - 1))
        cloth = mesh(points, faces, accent)
        cloth.data.materials.append(material(ivory))
        for face in cloth.data.polygons:
            face.use_smooth = True
            face.material_index = int(face.index // 12 == 1)
    for obj in list(scene.objects):
        if obj != root:
            obj.parent = root
    return root


def wave(x, y, t):
    return 0.061 * sin(3.6 * y + 1.42 * x - t) + 0.035 * cos(6 * y - 0.96 * x + t)


def sea():
    points = [(x / 5, y / 5, 0) for y in range(-64, 56) for x in range(-43, 44)]
    faces = [(i, i + 1, i + 88, i + 87) for i in range(len(points) - 87) if i % 87 < 86]
    water = mesh(points, faces, "176687")
    for color in ("187995", "168e9b", "13a4a5"):
        water.data.materials.append(material(color))
    for face in water.data.polygons:
        y = points[face.vertices[0]][1]
        face.material_index = min(3, int((11 - y) / 6))
    glints = []
    for i in range(225):
        x, y = rng.uniform(-8.6, 8.6), rng.uniform(-12, 10.9)
        if i < 72:
            x = rng.gauss(-4.45, (17 - y) * 0.055)
            color = material(rng.choice(["fff2ad", "ffbb70", "ff9c62"]), True)
        else:
            color = rng.choice(["81e2d5", "50c6c7", "cffff1", "299ba9"])
        glints.append(ball((x, y, 0), (rng.uniform(0.09, 0.58), 0.068, 0.032), color))
    foam = material("dbffef", True)
    for i in range(22):
        a = rng.uniform(-pi, 0)
        glints.append(
            ball(
                (2.45 + 3.56 * cos(a), 3.6 + 3.05 * sin(a), 0),
                (rng.uniform(0.14, 0.48), 0.16, 0.046),
                foam,
            )
        )
    wake = [ball((0, 0, 0), (rng.uniform(0.1, 0.36), 0.09, 0.047), foam) for _ in range(26)]
    return water, glints, wake


def setup():
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 8
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 1
    scene.cycles.use_adaptive_sampling = False
    scene.render.resolution_x = 640
    scene.render.resolution_y = 360
    scene.render.resolution_percentage = 100
    scene.render.fps = 30
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.view_settings.view_transform = "Standard"
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.52, 0.62, 0.92, 1)
    bpy.ops.object.camera_add(
        location=(0, -30, 1.85 + 30 * tan(0.25)), rotation=(pi / 2 - 0.25, 0, 0)
    )
    scene.camera = bpy.context.object
    scene.camera.data.type = "ORTHO"
    scene.camera.data.ortho_scale = 16
    bpy.ops.object.light_add(type="SUN")
    sun = bpy.context.object
    sun.rotation_euler = Vector((1, 0.43, -1.0)).to_track_quat("-Z", "Y").to_euler()
    sun.data.energy = 3.25
    sun.data.color = (1, 0.74, 0.48)
    sun.data.angle = 0.17


def take():
    request, output, *numbers = sys.argv[sys.argv.index("--") + 1 :]
    accent = json.loads(Path(request).read_text())["sail"]
    Path(output).mkdir(parents=True, exist_ok=True)
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete()
    sloop = boat(accent)
    distance()
    island()
    water, glints, wake = sea()
    setup()
    for index in map(int, numbers or range(1001, 1011)):
        n = index - 1001
        t = 0.42 * n
        sloop.location = (-5.32 + n * 1.17, -6.8, 0.078 * sin(1.7 * t))
        sloop.rotation_euler.y = 0.055 * cos(1.7 * t)
        for vertex in water.data.vertices:
            x, y, _ = vertex.co
            vertex.co.z = wave(x, y, t)
        water.data.update()
        for i, crest in enumerate(wake):
            d = (i * 1.9 + t) % 5.8
            crest.location.x = sloop.location.x + 1.55 - d
            crest.location.y = sloop.location.y + (-1) ** i * (0.23 + d * 0.31 + 0.1 * sin(i))
        for glint in glints + wake:
            x, y, _ = glint.location
            glint.location.z = wave(x, y, t) + 0.006
        scene.render.filepath = str(Path(output).resolve() / f"{index}.png")
        bpy.ops.render.render(write_still=True)
        print(f"PAINT {index}", flush=True)


scene = bpy.context.scene
colors = {}
rng = random.Random(51)
navy, red, ivory = "1b2b47", "e8422c", "fff1cd"
lamp = material("ffdf5d", True)
take()
