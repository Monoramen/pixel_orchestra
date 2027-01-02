"""Ставит героев из немногих многоугольников в файл Ramon.blend, каждого в свою сцену, на скелет манекена.

Внутри Blender: `import lowpoly_scene; lowpoly_scene.place("street")`. Сначала в файле должен стоять манекен:
движения у них общие. Повторный вызов заменяет только этого героя. Файл скрипт не сохраняет.
"""
import importlib
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import heroine_scene
import mannequin_scene
from mannequin import BONES, FPS

# Модуль с моделью, сцена, коллекция, начало имён и толщина контура.
HEROES = {
    "street": ("streetwear", "Ramon • Уличный наряд", "02 • Уличный наряд", "Наряд • ", .1),
    "bard": ("bard", "Ramon • Музыкант", "03 • Музыкант", "Музыкант • ", .1),
}


def read(path):
    image = bpy.data.images.load(str(path))
    dots = np.empty(len(image.pixels), np.float32)
    image.pixels.foreach_get(dots)
    width, height = image.size
    bpy.data.images.remove(image)
    return np.rint(dots.reshape(height, width, 4)[::-1, :, :3] * 255).astype(np.uint8)


def paint(sheet, prefix):
    """Материал с рисунком развёртки: свет сцены на него не влияет, точки не размываются."""
    name = prefix + "Рисунок"
    dots = sheet.atlas(read)
    height, width = dots.shape[:2]
    old = bpy.data.images.get(name)
    if old:
        bpy.data.images.remove(old)
    image = bpy.data.images.new(name, width, height)
    image.pixels.foreach_set(np.concatenate([dots[::-1].astype(np.float32) / 255, np.ones((height, width, 1), np.float32)], 2).ravel())
    image.pack()
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    out, glow, texture = (nodes.new("ShaderNode" + kind) for kind in ("OutputMaterial", "Emission", "TexImage"))
    texture.image, texture.interpolation = image, "Closest"
    links.new(texture.outputs["Color"], glow.inputs["Color"])
    links.new(glow.outputs[0], out.inputs["Surface"])
    return mat, width, height


def place(hero):
    """Открывает сцену героя в текущем окне и собирает его там. Каждая вещь — отдельный объект."""
    module, scene, label, prefix, outline = HEROES[hero]
    model = importlib.import_module(module).build()
    scene = heroine_scene.stage(scene)
    if bpy.context.window:
        bpy.context.window.scene = scene
    scene.cycles.transparent_max_bounces = 32
    scene.render.fps = FPS
    mannequin_scene.clear(label)
    group = heroine_scene.collection(scene.collection, label)
    rig = mannequin_scene.armature(group, BONES, prefix + "Скелет")
    mat, width, height = paint(model.sheet, prefix)
    layer = height / len(model.sheet.layers)
    for thing, parts in model.things.items():
        vertices, faces, uvs, weights = [], [], [], {}
        for points, part, spots, weight in parts:
            first = len(vertices)
            for i, p in enumerate(points):
                for bone, share in weight(p).items():
                    weights.setdefault(bone, []).append((first + i, share))
            vertices += points
            faces += [[first + i for i in face] for face in part]
            uvs += [((x + .5) / width, 1 - (row * layer + min(layer - 1, max(0, y)) + .5) / height) for x, y, row in spots]
        mesh = bpy.data.meshes.new(prefix + thing)
        mesh.from_pydata(vertices, [], faces)
        mesh.uv_layers.new(name="Развёртка").data.foreach_set("uv", [c for uv in uvs for c in uv])
        mesh.materials.append(mat)
        mesh.materials.append(mannequin_scene.ink())
        mesh.polygons.foreach_set("use_smooth", [True] * len(faces))
        obj = bpy.data.objects.new(mesh.name, mesh)
        group.objects.link(obj)
        for bone, points in weights.items():
            shares = obj.vertex_groups.new(name=mannequin_scene.BONE + bone)
            for index, share in points:
                shares.add([index], share, "REPLACE")
        obj.parent = rig
        obj.modifiers.new("Скелет", "ARMATURE").object = rig
        shell = obj.modifiers.new("Контур", "SOLIDIFY")
        shell.thickness, shell.offset = outline, 1
        shell.use_flip_normals, shell.use_rim, shell.material_offset = True, False, 1
    mannequin_scene.tracks(rig)
    mannequin_scene.play(rig, mannequin_scene.START)
    print("INFO треугольников", model.count())
    return rig
