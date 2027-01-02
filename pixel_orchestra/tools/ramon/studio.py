"""Изолированный процесс Blender. Единица модели — точка плана Ramon."""
import sys
from math import radians, sqrt
from pathlib import Path
from random import Random

import bpy
from mathutils import Euler, Vector

sys.path.insert(0, str(Path(__file__).parent))
from geometry import generate

args = sys.argv[sys.argv.index("--") + 1:]
out, scale, *angles = args[:5]
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.samples = 6
scene.cycles.use_denoising = False
scene.cycles.max_bounces = 2
scene.render.threads_mode = "FIXED"
scene.render.threads = 4
scene.render.film_transparent = True
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.view_settings.view_transform = "Standard"
scene.world = bpy.data.worlds.new("Sky")
scene.world.color = (.48, .52, .62)


def link(data, position):
    obj = bpy.data.objects.new(data.name, data)
    scene.collection.objects.link(obj)
    obj.location = position
    return obj


camera = bpy.data.cameras.new("Ramon")
camera.type = "ORTHO"
scene.camera = link(camera, (0, 0, 0))
rotation = Euler(tuple(radians(int(a)) for a in angles))
scene.camera.rotation_euler = rotation
for name, position, energy in [
    ("Key", (-80, -130, 180), 210000),
    ("Fill", (145, 60, 80), 54000),
]:
    light = bpy.data.lights.new(name, "AREA")
    light.energy = energy
    light.size = 85
    lamp = link(light, position)
    lamp.rotation_euler = (-lamp.location).to_track_quat("-Z", "Y").to_euler()

materials = []
for color in [(.24, .098, .036), (.43, .22, .084), (.10, .22, .04),
              (.20, .34, .06), (.33, .44, .08), (.30, .26, .29), (.42, .38, .35)]:
    mat = bpy.data.materials.new(str(len(materials)))
    mat.diffuse_color = (*color, 1)
    mat.use_nodes = True
    shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Roughness"].default_value = .94
    materials.append(mat)

def model(name, seed):
    vertices, faces, colors = generate(name.split("-")[0], Random(int(seed)))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    for mat in materials:
        mesh.materials.append(mat)
    mesh.polygons.foreach_set("material_index", colors)
    return link(mesh, (0, 0, 0))


for job in args[5:]:
    name, seed, span = job.split(":")
    obj = model(name, seed)
    mesh = obj.data
    # В проекции iso::to_screen длина оси X по горизонтали равна единице.
    camera.ortho_scale = int(span) / sqrt(2)
    inv = rotation.to_matrix().transposed()
    points = [inv @ v.co for v in mesh.vertices]
    center = (min(v.y for v in points) + max(v.y for v in points)) / 2
    scene.camera.location = rotation.to_matrix() @ Vector((0, center, 220))
    scene.render.resolution_x = scene.render.resolution_y = int(span) * int(scale)
    scene.render.filepath = str(Path(out) / (name + ".png"))
    bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.meshes.remove(mesh)
