"""Кладёт ограды в открытую Ramon.blend: коллекция «Ramon • Ограды» в сцене «Ramon • Парк».

Выполнять в Blender после fence_scene.py: материалы берутся из него. Повторный запуск
заменяет только эту коллекцию. Файл не сохраняет, копия набора — target/fences/fences.blend.
"""
import importlib
import sys
from math import radians
from pathlib import Path

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import trees, park, fences
for module in (trees, park, fences):
    importlib.reload(module)

NAME = "Ramon • Ограды"
ITEMS = [("fence", "Кованая ограда", "iron"), ("brick_wall", "Кирпичная стена", "wall"),
         ("brick_wall", "Стена с плющом", "ivy_wall"), ("hedge", "Живая изгородь", "hedge"),
         ("balustrade", "Балюстрада", "balustrade"), ("low_fence", "Низкая оградка", "low"),
         ("garden_gate", "Ворота парка", "gate"), ("globe_post", "Столб ворот с плафоном", "post")]
# Свободное место под остальными рядами: вправо по экрану и вниз.
START, STEP, IN_ROW = (260, 330), (150, 150), 4

scene = bpy.data.scenes["Ramon • Парк"]
old = bpy.data.collections.get(NAME)
if old:
    for obj in list(old.all_objects):
        data, kind = obj.data, obj.type
        bpy.data.objects.remove(obj, do_unlink=True)
        if not data.users:
            (bpy.data.meshes if kind == "MESH" else bpy.data.lights).remove(data)
    for group in list(old.children):
        bpy.data.collections.remove(group)
    bpy.data.collections.remove(old)
root = bpy.data.collections.new(NAME)
scene.collection.children.link(root)


class Fence(fences.Fence):
    ROUND = 1.


for index, (key, title, kind) in enumerate(ITEMS):
    group = bpy.data.collections.new(title)
    root.children.link(group)
    model = Fence()
    getattr(model, kind)()
    right = START[0] + STEP[0] * (index % IN_ROW)
    down = START[1] + STEP[1] * (index // IN_ROW)
    for part, data in model.parts.items():
        name = f"{title} • {part}"
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(data.vertices, [], data.faces)
        keys = list(dict.fromkeys(data.colors))
        for color in keys:
            mesh.materials.append(bpy.data.materials["Ограды • " + color])
        mesh.polygons.foreach_set("material_index", [keys.index(c) for c in data.colors])
        mesh.shade_smooth()
        mesh.set_sharp_from_angle(angle=radians(40))
        obj = bpy.data.objects.new(name, mesh)
        obj["ron"] = key + ".ron"
        obj.location = (right + down, right - down, 0)
        group.objects.link(obj)

# Лампы сцены стоят у дуба и сюда не достают. Эти светят только на ограды.
for name, place, energy, angle in (("Солнце", (-60, -130, 150), 3.4, 8), ("Небо", (145, 60, 80), .7, 60)):
    light = bpy.data.lights.new("Ограды • " + name, "SUN")
    light.energy, light.angle = energy, radians(angle)
    lamp = bpy.data.objects.new(light.name, light)
    root.objects.link(lamp)
    lamp.location = (START[0] + START[1], START[0] - START[1], 160)
    lamp.rotation_euler = (-Vector(place)).to_track_quat("-Z", "Y").to_euler()
    lamp.light_linking.receiver_collection = root

out = HERE.parents[1] / "target" / "fences"
out.mkdir(parents=True, exist_ok=True)
bpy.data.libraries.write(str(out / "fences.blend"), {root}, compress=True)
print("в сцене", len(root.all_objects), "объектов,", len(root.children), "оград")
