"""Ограды в Blender: своя сцена рядом с парком, рендеры и рисунки решёток для RON.

В открытом Blender — выполнить файл, без окна: blender -b -P tools/ramon/fence_scene.py
Чужие сцены не меняет. Кладёт в target/fences/ виды в изометрии игры и `*.txt` — точки панелей.
"""
import importlib
import sys
from math import radians, sin, sqrt, pi
from pathlib import Path

import bpy
from mathutils import Euler, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import trees, park, fences
for module in (trees, park, fences):
    importlib.reload(module)

OUT = HERE.parents[1] / "target" / "fences"
OUT.mkdir(parents=True, exist_ok=True)
NAME = "Ramon • Ограды"
# Высота в игре не сжата, а камера под 60° сжимает её: поправка возвращает масштаб 1:1.
UP = 1 / (sqrt(2) * sin(radians(60)))
FINE = 8

old = bpy.data.scenes.get(NAME)
if old:
    for obj in list(old.objects):
        bpy.data.objects.remove(obj, do_unlink=True)
    for group in list(old.collection.children):
        bpy.data.collections.remove(group)
    bpy.data.scenes.remove(old)
scene = bpy.data.scenes.new(NAME)
scene.render.engine = "CYCLES"
scene.cycles.samples = 24
scene.cycles.use_denoising = True
scene.render.film_transparent = True
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.view_settings.view_transform = "Standard"
scene.view_settings.exposure = .55
scene.world = bpy.data.worlds.get("Ограды") or bpy.data.worlds.new("Ограды")
scene.world.color = (.48, .52, .62)

COLORS = {
    fences.IRON: (.035, .043, .066), fences.EDGE: (.075, .095, .14),
    fences.BRICK: (.62, .125, .045), fences.DARK: (.33, .06, .03), "Раствор": (.33, .1, .05),
    fences.STONE: (.72, .52, .38), "Кромка камня": (.58, .39, .27),
    fences.SLAB: (.17, .085, .065), fences.ROOF: (.045, .056, .085),
    fences.PALE: (.68, .2, .085), fences.GLASS: (.95, .9, .78), "Побег": (.13, .075, .04),
}
COLORS |= dict(zip(fences.GREENS, [(.012, .035, .008), (.045, .105, .009), (.125, .2, .012), (.29, .33, .025)]))
COLORS |= dict(zip(fences.IVY, [(.012, .05, .022), (.03, .115, .035), (.085, .215, .06)]))
# Чем поверхность неровнее: масштаб пятен, сила цвета и рельефа.
ROUGH = {fences.BRICK: (1.6, .14, .2), fences.DARK: (1.6, .14, .2), fences.PALE: (1.6, .14, .2),
         fences.STONE: (2.2, .09, .15), "Кромка камня": (2.2, .09, .15), fences.SLAB: (1.2, .16, .25),
         fences.ROOF: (.4, .15, .08), "Раствор": (1.5, .2, .2)}


def textured(mat, shader, color, scale, amount, bump):
    """Процедурные пятна и рельеф вместо гладкого пластика."""
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    for node in [n for n in nodes if n.type in ("TEX_NOISE", "TEX_COORD", "VALTORGB", "BUMP")]:
        nodes.remove(node)
    place = nodes.new("ShaderNodeTexCoord")
    noise = nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = scale
    noise.inputs["Detail"].default_value = 6
    ramp = nodes.new("ShaderNodeValToRGB")
    for stop, at, light in zip(ramp.color_ramp.elements, (.3, .7), (1-amount, 1+amount)):
        stop.position = at
        stop.color = (*[min(1, c*light) for c in color], 1)
    relief = nodes.new("ShaderNodeBump")
    relief.inputs["Strength"].default_value = bump
    links.new(place.outputs["Object"], noise.inputs["Vector"])
    links.new(noise.outputs[0], ramp.inputs[0])
    links.new(ramp.outputs[0], shader.inputs["Base Color"])
    links.new(noise.outputs[0], relief.inputs["Height"])
    links.new(relief.outputs["Normal"], shader.inputs["Normal"])


materials = {}
for name, color in COLORS.items():
    mat = bpy.data.materials.get("Ограды • " + name) or bpy.data.materials.new("Ограды • " + name)
    mat.use_nodes = True
    mat.diffuse_color = (*color, 1)
    shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color, 1)
    is_iron = name in (fences.IRON, fences.EDGE)
    shader.inputs["Roughness"].default_value = .42 if is_iron or name == fences.GLASS else .9
    shader.inputs["Metallic"].default_value = .35 if is_iron else 0
    if name in ROUGH:
        textured(mat, shader, color, *ROUGH[name])
    materials[name] = mat


def add(group, title, data):
    mesh = bpy.data.meshes.new(title)
    mesh.from_pydata(data.vertices, [], data.faces)
    keys = list(dict.fromkeys(data.colors))
    for key in keys:
        mesh.materials.append(materials[key])
    mesh.polygons.foreach_set("material_index", [keys.index(c) for c in data.colors])
    # Круглое сглажено, рёбра острее 40° остаются рёбрами.
    mesh.shade_smooth()
    mesh.set_sharp_from_angle(angle=radians(40))
    obj = bpy.data.objects.new(title, mesh)
    obj.scale.z = UP
    group.objects.link(obj)
    return obj


def light(name, place, energy, size):
    data = bpy.data.lights.new(name, "SUN")
    data.energy, data.angle = energy, size
    obj = bpy.data.objects.new(name, data)
    scene.collection.objects.link(obj)
    obj.rotation_euler = (-Vector(place)).to_track_quat("-Z", "Y").to_euler()
    return obj


# Солнце с юго-запада, как в игре: южная грань светлая, восточная в тени.
light("Ограды • Солнце", (-60, -130, 150), 3.2, .15)
light("Ограды • Небо", (145, 60, 80), .5, 1.)
data = bpy.data.cameras.new(NAME)
data.type = "ORTHO"
data.clip_end = 2000
eye = bpy.data.objects.new(NAME, data)
scene.collection.objects.link(eye)
scene.camera = eye


def shoot(name, group, turn, k, pad=4):
    """Снимок группы: `k` точек рендера на точку игры."""
    turn = Euler([radians(a) for a in turn]).to_matrix()
    back = turn.transposed()
    dots = [back @ (obj.matrix_world @ v.co) for obj in group.objects for v in obj.data.vertices]
    low = Vector([min(d[i] for d in dots) for i in range(3)])
    high = Vector([max(d[i] for d in dots) for i in range(3)])
    size = high - low
    w, h = int(size.x*k[0]) + 2*pad, int(size.y*k[0]) + 2*pad
    eye.rotation_euler = turn.to_euler()
    middle = (low + high) / 2
    middle.z = high.z + 200
    eye.location = turn @ middle
    scene.render.resolution_x, scene.render.resolution_y = w, h
    scene.render.resolution_percentage = 100
    data.ortho_scale = max(w, h) / k[0]
    scene.render.filepath = str(OUT / (name + ".png"))
    bpy.ops.render.render(write_still=True, scene=scene.name)


ITEMS = [("fence", "Кованая ограда", "iron"), ("brick_wall", "Кирпичная стена", "wall"),
         ("balustrade", "Балюстрада", "balustrade"), ("low_fence", "Низкая оградка", "low"),
         ("garden_gate", "Ворота парка", "gate"), ("globe_post", "Столб с плафоном", "post"),
         ("hedge", "Живая изгородь", "hedge"), ("ivy_wall", "Стена с плющом", "ivy_wall")]
groups = []
for index, (key, title, kind) in enumerate(ITEMS):
    group = bpy.data.collections.new("Ограды • " + title)
    scene.collection.children.link(group)
    model = fences.Fence()
    getattr(model, kind)()
    for part, mesh in model.parts.items():
        add(group, f"{title} • {part}", mesh)
    groups.append((key, group))
for key, group in groups:
    for _, other in groups:
        other.hide_render = other != group
    bpy.context.view_layer.update()
    scene.view_layers[0].update()
    shoot(key, group, (60, 0, 45), (sqrt(2) * 5,), 20)


def rows(panel, h):
    """Панель спереди, точка в точку: свет левого верхнего края, тело и тень."""
    from array import array
    w = panel.w
    group = bpy.data.collections.new("Ограды • снимок")
    scene.collection.children.link(group)
    model = park.Model()
    model.part("панель")
    panel.build(model)
    obj = add(group, "Ограды • снимок", model.mesh)
    obj.scale.z = 1
    for _, other in groups:
        other.hide_render = True
    eye.rotation_euler = (pi/2, 0, 0)
    eye.location = (w/2, -200, h/2)
    scene.render.resolution_x, scene.render.resolution_y = w*FINE, h*FINE
    data.ortho_scale = max(w, h)
    path = str(OUT / "panel.png")
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True, scene=scene.name)
    image = bpy.data.images.load(path)
    raw = array("f", [0]) * (w*h*FINE*FINE*4)
    image.pixels.foreach_get(raw)
    bpy.data.images.remove(image)
    bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.collections.remove(group)
    cover = [[0.]*w for _ in range(h)]
    for y in range(h*FINE):
        for x in range(w*FINE):
            cover[y//FINE][x//FINE] += raw[(y*w*FINE+x)*4+3] / FINE**2
    has = lambda x, y: 0 <= x < w and 0 <= y < h and cover[y][x] > .42
    out = []
    for y in reversed(range(h)):
        line = ""
        for x in range(w):
            if not has(x, y):
                line += "."
            # Свет ложится на верх горизонтальных и косых частей.
            elif not has(x, y+1):
                line += "!" if not has(x-1, y) or not has(x+1, y) else "@"
            else:
                line += "@" if has(x-1, y) or has(x+1, y) else "<"
        out.append(line)
    return out


PANELS = {"fence_middle": (fences.fence_middle(), 35), "fence_tile": (fences.fence_tile(), 29),
          "gate_leaf": (fences.leaf(46), 46), "arch_leaf": (fences.leaf(54), 54),
          "low_middle": (fences.low_middle(), 21), "low_tile": (fences.low_tile(), 19)}
for key, (panel, h) in PANELS.items():
    (OUT / (key + ".txt")).write_text("\n".join(rows(panel, h)), encoding="utf8")
(OUT / "panel.png").unlink()

for index, (key, group) in enumerate(groups):
    group.hide_render = False
    for obj in group.objects:
        # Двумя рядами, чтобы все виды были на одном экране.
        obj.location = (index//4*130, -75*(index%4), 0)
print("готово", [len(group.objects) for _, group in groups])
