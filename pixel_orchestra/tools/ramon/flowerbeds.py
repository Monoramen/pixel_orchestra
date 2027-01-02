"""Пакетный рендер и библиотека коллекций для добавления в Ramon.blend."""
import sys
from math import sqrt
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from garden import Garden, VARIANTS

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True, exist_ok=True)
sys.argv = [sys.argv[0], "--", str(out), "1", "60", "0", "45"]
from studio import camera, scene, rotation

colors = {
    "Кора": (.25,.105,.046), "Стебель": (.14,.26,.055), "Жилка": (.46,.54,.14),
    "Лист0": (.045,.13,.045), "Лист1": (.11,.25,.06), "Лист2": (.22,.37,.076),
    "Лист3": (.39,.53,.1), "Чашелистик": (.19,.08,.025), "Ягода": (.6,.028,.012),
    "Серединка": (.96,.53,.035), "Пыльник": (.98,.77,.22),
}
for name, value in {
    "Белый": (.94,.92,.77), "Розовый": (.95,.31,.43), "Золотой": (.98,.56,.04),
    "Шиповник": (.97,.27,.065), "Сиреневый": (.53,.21,.65),
}.items():
    colors[name] = value
    colors[name+" • основание"] = tuple(c*.66 for c in value)

materials = {}
for name, color in colors.items():
    mat = bpy.data.materials.new("Ramon • "+name)
    mat.diffuse_color = (*color,1)
    shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .79
    materials[name] = mat

root = bpy.data.collections.new("Ramon • Кустарники и цветы")
scene.collection.children.link(root)
scene.cycles.samples = 8
scene.view_settings.exposure = .45
scene.cycles.use_denoising = True
scene.render.resolution_x = scene.render.resolution_y = 576
camera.ortho_scale = 48 / sqrt(2)
inv = rotation.to_matrix().transposed()
for index, (title, seed, width, height) in enumerate(VARIANTS):
    label = f"{index+1:02} • {title}"
    group = bpy.data.collections.new(label)
    root.children.link(group)
    parts = Garden(index).build()
    for name, data in parts.items():
        mesh = bpy.data.meshes.new(label+" • "+name)
        mesh.from_pydata(data.vertices, [], data.faces)
        keys = list(dict.fromkeys(data.colors))
        for key in keys:
            mesh.materials.append(materials[key])
        slots = {key:i for i,key in enumerate(keys)}
        mesh.polygons.foreach_set("material_index",[slots[c] for c in data.colors])
        obj = bpy.data.objects.new(mesh.name, mesh)
        obj["seed"] = seed
        obj["frame"] = index if index<8 else ("LilyOfTheValley","Anemones","WaterLily","LilyPads")[index-8]
        group.objects.link(obj)
        if name == "Ягоды":
            obj.hide_render = obj.hide_viewport = True
    points = [inv @ v for name,data in parts.items() if name!="Ягоды" for v in data.vertices]
    low, high = min(p.y for p in points), max(p.y for p in points)
    extent = max(abs(p.x) for p in points)
    scale = min(width/(extent*sqrt(2)), height/((high-low)*sqrt(2)))
    for obj in group.objects:
        obj.scale = (scale,)*3
    scene.camera.location = rotation.to_matrix() @ Vector((0, low*scale+20.5/sqrt(2), 220))
    print(label,"bounds",round(extent*scale*sqrt(2)*2,1),round((high-low)*scale*sqrt(2),1),flush=True)
    scene.render.filepath = str(out / f"{index:02}.png")
    bpy.ops.render.render(write_still=True)
    if index in (2,3):
        for obj in group.objects:
            obj.hide_render = obj.name.endswith("Цветки")
            obj.hide_viewport = obj.name.endswith("Ягоды")
        scene.render.filepath = str(out / f"{index:02}-fruit.png")
        bpy.ops.render.render(write_still=True)
        for obj in group.objects:
            obj.hide_render = obj.name.endswith("Ягоды")
    group.hide_render = True
    x, y = 52*(index%4), -44*(index//4)
    for obj in group.objects:
        obj.location = ((x-2*y)/2,(x+2*y)/2,0)

for group in root.children:
    group.hide_render = False
bpy.data.libraries.write(str(out / "garden.blend"), {root}, compress=True)
