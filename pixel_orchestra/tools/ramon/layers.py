"""Слои растений из сохранённой сцены: ствол, тонкие ветки, листва, цветы, плоды. Сама сцена не меняется.

blender -b Ramon.blend -P layers.py -- папка масштаб потоки x y z имя:сторона:коллекция …
На каждое растение и слой пишется PNG `имя-слой.png`. Начало координат модели стоит посередине
кадра по горизонтали и на `DOWN` его высоты по вертикали, на границе точек игры.
"""
import sys
from math import pi, radians, sqrt
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Vector

# Поле вокруг кадра игры: корни и лапы, которые из него выходят, не пропадают молча.
MARGIN = 1.5
DOWN = .75
PARTS = {
    "Ствол и корни": "wood", "Ветви": "wood", "Крона": "leaf", "Листья": "leaf",
    "Стебли": "leaf", "Цветки": "bloom", "Ягоды": "fruit",
    "Травинки": "leaf", "Перья": "leaf", "Черешки": "leaf",
    "Початки": "bloom", "Колосья": "bloom",
    "Ножки": "wood", "Шляпки": "wood", "Пластинки": "wood", "Крапинки": "wood",
}
# В «Деталях» лежит всё вместе, там слой решает материал.
DETAILS = {
    "Мох": "wood", "Трава": "leaf", "Цветки липы": "bloom", "Ножка": "bloom", "Шляпка": "bloom",
}
# Слой, что его заслоняет. Плоды видны и сквозь листву: осенью она редеет.
LAYERS = {
    "wood": (), "twig": ("wood",), "leaf": ("wood",), "bloom": ("wood", "leaf"), "fruit": ("wood",),
}
# Ветки тоньше стольких точек игры — отдельный слой: у них нет контура, и летом их не видно.
TWIG = .85

out, scale, threads, *angles = sys.argv[sys.argv.index("--") + 1:][:6]
jobs = sys.argv[sys.argv.index("--") + 7:]
scale, out = int(scale), Path(out)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 16
scene.cycles.use_denoising = False
scene.cycles.max_bounces = 2
scene.cycles.seed = 0
scene.render.threads_mode = "FIXED"
scene.render.threads = int(threads)
scene.render.film_transparent = True
scene.render.resolution_percentage = 100
scene.render.use_border = False
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.view_settings.view_transform = "Standard"
scene.view_settings.exposure = 1.1
scene.world = bpy.data.worlds.new("Небо")
scene.world.color = (.48, .52, .62)

rotation = Euler([radians(int(angle)) for angle in angles])
turn = rotation.to_matrix()
data = bpy.data.cameras.new("Игра")
data.type = "ORTHO"
data.clip_end = 1000
camera = scene.camera = bpy.data.objects.new("Игра", data)
camera.rotation_euler = rotation
scene.collection.objects.link(camera)

# Свет сцены ездит за растением: на полянке каждое стоит на своём месте.
lamps = [(lamp, lamp.location.copy()) for lamp in scene.objects
         if lamp.type == "LIGHT" and lamp.name in ("Key", "Fill")]
if not lamps:
    raise ValueError("в сцене нет света")
stage = bpy.data.collections.new("Сцена")
for child in list(scene.collection.children):
    child.hide_render = True
scene.collection.children.link(stage)
for lamp, _ in lamps:
    if lamp.name not in scene.collection.objects:
        stage.objects.link(lamp)


def layer_of(obj, material):
    part = obj.name.split(" • ")[-1].split(".")[0]
    if part != "Детали":
        return PARTS[part]
    return DETAILS[material.name.split(" • ", 1)[-1].split(".")[0]]


def twigs(mesh, scale):
    """Какие грани принадлежат тонким веткам: толщина ветки — её поверхность, делённая на длину."""
    def read(items, name, width, kind=float):
        values = np.empty(len(items) * width, kind)
        items.foreach_get(name, values)
        return values.reshape(-1, width).squeeze()

    points = read(mesh.vertices, "co", 3)
    ends = read(mesh.edges, "vertices", 2, int)
    # Одна ветка — точки, связанные рёбрами: у всех у них наименьший номер один и тот же.
    owner = np.arange(len(points))
    while True:
        near = owner.copy()
        np.minimum.at(near, ends[:, 0], owner[ends[:, 1]])
        np.minimum.at(near, ends[:, 1], owner[ends[:, 0]])
        near = near[near]
        if (near == owner).all():
            break
        owner = near
    first = read(mesh.loops, "vertex_index", 1, int)[read(mesh.polygons, "loop_start", 1, int)]
    area = np.bincount(owner[first], read(mesh.polygons, "area", 1), len(points))
    low, high = np.full_like(points, np.inf), np.full_like(points, -np.inf)
    np.minimum.at(low, owner, points)
    np.maximum.at(high, owner, points)
    length = np.linalg.norm(np.where(np.isfinite(low), high - low, 1), axis=1)
    return (area / np.maximum(length, 1e-6) / pi * scale * sqrt(2) < TWIG)[owner[first]]


def mushroom_layers(obj, faces):
    # Семейка из трёх грибов: отдельные ряды для постепенного увядания.
    # Группируем целые части, чтобы при исчезновении гриба не обрезать шляпку.
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    mesh.faces.index_update()
    pending = set(mesh.faces)
    while pending:
        stack = [pending.pop()]
        component = []
        while stack:
            face = stack.pop()
            component.append(face)
            for edge in face.edges:
                for other in edge.link_faces:
                    if other in pending:
                        pending.remove(other)
                        stack.append(other)
        x = np.mean([sum(f.calc_center_median().xy) for f in component])
        faces[[f.index for f in component]] = "bloom" if x < -1 else "fruit" if x > 5.6 else "wood"
    mesh.free()


def split(obj):
    """Копии модели, в каждой только грани одного слоя."""
    slots = np.array([layer_of(obj, slot.material) for slot in obj.material_slots], dtype="U5")
    places = np.empty(len(obj.data.polygons), int)
    obj.data.polygons.foreach_get("material_index", places)
    faces = slots[places]
    if obj.get("variant") in ("Toadstools", "BrownMushrooms") and faces[0] == "wood":
        mushroom_layers(obj, faces)
    if obj.name.split(" • ")[-1].startswith("Ветви"):
        faces = np.where(twigs(obj.data, max(obj.matrix_world.to_scale())), "twig", faces)
    for layer in np.unique(faces):
        copy = obj.copy()
        if (faces != layer).any():
            copy.data = obj.data.copy()
            mesh = bmesh.new()
            mesh.from_mesh(copy.data)
            extra = [face for face, own in zip(mesh.faces, faces) if own != layer]
            bmesh.ops.delete(mesh, geom=extra, context="FACES")
            mesh.to_mesh(copy.data)
            mesh.free()
        copy.hide_render = False
        stage.objects.link(copy)
        yield layer, copy


for job in jobs:
    name, side, model = job.split(":")
    side = round(int(side) * MARGIN)
    group = bpy.data.collections[model]
    # Скрытое руками не рисуем, а ягоды в сцене скрыты всегда: они созревают осенью.
    seen = [obj for obj in group.all_objects if obj.type == "MESH"
            and (not obj.hide_render or obj.name.split(".")[0].endswith("Ягоды"))]
    pieces = [piece for obj in seen for piece in split(obj)]
    base = Vector((*seen[0].location.xy, 0))
    for lamp, place in lamps:
        lamp.location = place + base
    # Одна точка игры — 1/√2 единицы модели: так ось X плана ложится на экран один к одному.
    data.ortho_scale = side / sqrt(2)
    middle = (DOWN - .5) * side / sqrt(2)
    camera.location = base + turn @ Vector((0, middle, 400))
    scene.render.resolution_x = scene.render.resolution_y = side * scale
    for layer, hides in LAYERS.items():
        if all(own != layer for own, _ in pieces):
            continue
        for own, piece in pieces:
            piece.hide_render = own != layer and own not in hides
            piece.is_holdout = own != layer
        scene.render.filepath = str(out / f"{name}-{layer}.png")
        bpy.ops.render.render(write_still=True)
    for _, piece in pieces:
        bpy.data.objects.remove(piece, do_unlink=True)
    print("готово:", model, flush=True)
