"""Новая редактируемая сцена. Не перезаписывает сохранённую работу."""
import sys
from pathlib import Path
from math import sqrt

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).parent))
output, seed, count, *angles = sys.argv[sys.argv.index("--") + 1:]
folder = Path(output).resolve()
folder.mkdir(parents=True, exist_ok=True)
path = folder / "Ramon.blend"
if path.exists():
    raise FileExistsError(path)
sys.argv = [sys.argv[0], "--", str(folder), "1", *angles]
from studio import camera, link, materials, model, rotation, scene

scene.name = "Ramon • Парк"
scene.render.resolution_x = 1600
scene.render.resolution_y = 1120
scene.render.film_transparent = False
scene.cycles.samples = 12
scene.cycles.use_denoising = True
scene.world.color = (.09, .12, .16)
camera.ortho_scale = 178
scene.camera.location = rotation.to_matrix() @ Vector((0, 20, 240))
scene.render.filepath = "//Ramon.png"
for mat, name in zip(materials, ["Кора", "Древесина", "Листва • тень", "Листва", "Листва • свет",
                                 "Камень", "Камень • свет"]):
    mat.name = name


def move(obj, group):
    group.objects.link(obj)
    scene.collection.objects.unlink(obj)


def position(x, y):
    return Vector(((x-2*y)/2, (x+2*y)/2, 0))


for i in range(int(count)):
    value = int(seed) + i
    group = bpy.data.collections.new(f"Ramon • seed {value}")
    scene.collection.children.link(group)
    for kind, title, x, y in [
        ("oak", "Дуб", -40, 1), ("bush", "Куст", 3, -19),
        ("rock", "Камни", 41, -15), ("fence", "Ограда", 42, 10),
    ]:
        obj = model(f"{kind}-{i}", value)
        obj.name = f"{title} • {value}"
        obj["seed"] = value
        obj["family"] = kind
        obj.location = position(x + 260*i, y)
        move(obj, group)

ground = bpy.data.collections.new("Подставки • только для просмотра")
scene.collection.children.link(ground)
for name, color, z, depth, width in [
    ("Земля", (.22, .105, .065), -5, 6, 109),
    ("Дёрн", (.13, .235, .055), -1.4, 1.4, 110),
    ("Трава", (.295, .43, .15), -.35, .7, 110.4),
]:
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    for i in range(int(count)):
        bpy.ops.mesh.primitive_cube_add(size=1, location=position(260*i, 0)+Vector((0, 0, z)))
        obj = bpy.context.object
        obj.name = name
        obj.dimensions = (width, width, depth)
        bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
        obj.data.materials.append(mat)
        bevel = obj.modifiers.new("Кромка", "BEVEL")
        bevel.width = .3
        bevel.segments = 2
        move(obj, ground)

bpy.ops.object.select_all(action="DESELECT")
for screen in bpy.data.screens:
    for area in screen.areas:
        if area.type == "VIEW_3D":
            space = area.spaces.active
            space.overlay.show_overlays = False
            space.shading.color_type = "MATERIAL"
            space.shading.show_cavity = True
            space.region_3d.view_perspective = "CAMERA"
            space.region_3d.view_camera_zoom = 0
bpy.ops.wm.save_as_mainfile(filepath=str(path))
bpy.ops.render.render(write_still=True)
