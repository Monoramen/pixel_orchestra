"""Blender -b --python-exit-code 1 -P tools/ramon/forest.py -- target/ramon-pilot/trees"""
import sys
from pathlib import Path

import bpy
from mathutils import Vector

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here))
from trees import Tree, VARIANTS

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True, exist_ok=True)
sys.argv = [sys.argv[0], "--", str(out), "1", "60", "0", "45"]
from studio import camera, scene, rotation

colors = {
    "Кора": (.23,.105,.049), "Серая кора": (.32,.28,.23), "Рыжая кора": (.47,.17,.063),
    "Береста": (.83,.78,.67), "Чечевички": (.05,.038,.045),
    "Цветки липы": (.92,.71,.25), "Мох": (.21,.32,.058), "Трава": (.24,.42,.08),
    "Ножка": (.72,.58,.36), "Шляпка": (.59,.15,.06),
}
for name in ("Кора","Серая кора","Рыжая кора"):
    colors[name+" • свет"] = tuple(c*1.45 for c in colors[name])
    colors[name+" • тень"] = tuple(c*.56 for c in colors[name])
for name, color in {
    "Дуб": (.14,.28,.053), "Клён": (.19,.32,.064), "Осень": (.61,.24,.032),
    "Берёза": (.23,.42,.084), "Липа": (.29,.44,.09), "Хвоя": (.086,.235,.1), "Ель": (.04,.165,.106),
}.items():
    for i, factor in enumerate((.62,.89,1.2,1.6)):
        colors[name+str(i)] = tuple(c*factor for c in color)

materials = {}
for name, color in colors.items():
    mat = bpy.data.materials.new("Ramon • "+name)
    mat.diffuse_color = (*color,1)
    shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .93
    materials[name] = mat

root = bpy.data.collections.new("Ramon • Деревья")
scene.collection.children.link(root)
scene.cycles.samples = 5
scene.render.resolution_x = scene.render.resolution_y = 336
camera.ortho_scale = 112 / 2**.5
scene.camera.location = rotation.to_matrix() @ Vector((0, 36, 220))
inv = rotation.to_matrix().transposed()
for index, (title, scale) in enumerate(VARIANTS):
    label = f"{index+1:02} • {title}"
    group = bpy.data.collections.new(label)
    root.children.link(group)
    tree = Tree(index)
    for part, data in tree.build().items():
        mesh = bpy.data.meshes.new(label+" • "+part)
        mesh.from_pydata(data.vertices, [], data.faces)
        keys = list(dict.fromkeys(data.colors))
        for key in keys:
            mesh.materials.append(materials[key])
        slots = {key:i for i,key in enumerate(keys)}
        mesh.polygons.foreach_set("material_index",[slots[c] for c in data.colors])
        obj = bpy.data.objects.new(mesh.name, mesh)
        obj["plant_index"] = index
        obj["seed"] = index+1
        obj.scale = (scale,)*3
        group.objects.link(obj)
    points = [inv @ (v*scale) for data in tree.parts.values() for v in data.vertices]
    low, high = min(p.y for p in points), max(p.y for p in points)
    factor = min(1, 108 / ((high-low)*2**.5))
    for obj in group.objects:
        obj.scale = (scale*factor,)*3
    scene.camera.location = rotation.to_matrix() @ Vector((0, (high+low)*factor/2, 220))
    print(label, len(points), "bounds", [round(f(p[k] for p in points)*2**.5*factor,1)
          for k in (0,1) for f in (min,max)],flush=True)
    scene.render.filepath = str(out / f"{index:02}.png")
    bpy.ops.render.render(write_still=True)
    group.hide_render = True
    x = 130*(index%6)
    y = -125*(index//6)
    for obj in group.objects:
        obj.location = ((x-2*y)/2,(x+2*y)/2,0)

for group in root.children:
    group.hide_render = False
bpy.data.libraries.write(str(out / "trees.blend"), {root}, compress=True)
