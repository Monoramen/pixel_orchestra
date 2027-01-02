"""Ставит волшебницу из heroine.py в отдельную сцену «Ramon • Персонажи» файла Ramon.blend.

Внутри Blender: `import heroine_scene; heroine_scene.place(heroine_scene.stage())`.
Повторный вызов заменяет только свою модель. Файл скрипт не сохраняет.
"""
import sys
from math import radians
from pathlib import Path

import bmesh
import bpy
from mathutils import Euler, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from heroine import COLORS, Heroine

ROOT, LABEL, PREFIX = "Ramon • Персонажи", "01 • Волшебница", "Герои • "
# Блеск: ткань и кожа матовые, как всё в сцене; металл и глаза чуть глаже.
ROUGH = {"Золото": .42, "Камень": .3, "Радужка": .4, "Белок": .5}
GLOW = {"Камень": .45}


def linear(value):
    value /= 255
    return value / 12.92 if value <= .04045 else ((value + .055) / 1.055) ** 2.4


def material(name, colors=COLORS, prefix=PREFIX):
    mat = bpy.data.materials.get(prefix + name)
    if mat is None:
        mat = bpy.data.materials.new(prefix + name)
        mat.use_nodes = True
    code = colors[name]
    color = (*(linear(code >> shift & 255) for shift in (16, 8, 0)), 1)
    shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = color
    shader.inputs["Roughness"].default_value = ROUGH.get(name, .86)
    shader.inputs["Emission Color"].default_value = color
    shader.inputs["Emission Strength"].default_value = GLOW.get(name, 0)
    mat.diffuse_color = color
    return mat


def collection(parent, name):
    found = parent.children.get(name)
    if found is None:
        found = bpy.data.collections.new(name)
        parent.children.link(found)
    return found


def stage(name=ROOT):
    """Сцена персонажа: изометрия 2:1, тёплое солнце слева сверху, прохладное небо, прозрачный фон."""
    scene = bpy.data.scenes.get(name)
    if scene:
        return scene
    scene = bpy.data.scenes.new(name)
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = 960
    scene.view_settings.view_transform = "Standard"

    title = name.removeprefix("Ramon • ")
    world = scene.world = bpy.data.worlds.new(title)
    world.use_nodes = True
    sky = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    sky.inputs["Color"].default_value = (.42, .45, .55, 1)
    sky.inputs["Strength"].default_value = .75

    lens = bpy.data.cameras.new(f"{title} • Камера")
    lens.type, lens.ortho_scale = "ORTHO", 42
    camera = scene.camera = bpy.data.objects.new(lens.name, lens)
    camera.rotation_euler = Euler((radians(60), 0, radians(45)))
    camera.location = Vector((0, 0, 17.5)) + camera.rotation_euler.to_matrix() @ Vector((0, 0, 100))

    light = bpy.data.lights.new(f"{title} • Солнце", "SUN")
    light.energy, light.angle, light.color = 3, .1, (1, .93, .82)
    sun = bpy.data.objects.new(light.name, light)
    sun.rotation_euler = Euler((radians(48), 0, radians(-3)))
    sun.location = (-20, -20, 50)
    for obj in (camera, sun):
        scene.collection.objects.link(obj)
    return scene


def place(scene, at=(0, 0, 0), turn=18):
    group = collection(collection(scene.collection, ROOT), LABEL)
    for obj in list(group.objects):
        mesh = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(mesh)
    for name, part in Heroine().build().items():
        mesh = bpy.data.meshes.new(f"{LABEL} • {name}")
        mesh.from_pydata(part.vertices, [], part.faces)
        keys = list(dict.fromkeys(part.colors))
        for key in keys:
            mesh.materials.append(material(key))
        slots = {key: i for i, key in enumerate(keys)}
        mesh.polygons.foreach_set("material_index", [slots[c] for c in part.colors])
        mesh.polygons.foreach_set("use_smooth", [name not in ("Камень", "Листья посоха")] * len(part.faces))
        if mesh.validate():
            raise ValueError(mesh.name)
        edit = bmesh.new()
        edit.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(edit, faces=edit.faces)
        edit.to_mesh(mesh)
        edit.free()
        obj = bpy.data.objects.new(mesh.name, mesh)
        obj.location = at
        obj.rotation_euler.z = radians(turn)
        obj["look"] = "WIZARD"
        group.objects.link(obj)
    return group
