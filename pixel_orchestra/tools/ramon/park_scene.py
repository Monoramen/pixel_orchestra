"""Рендер предметов парка и библиотека для добавления в Ramon.blend."""
import sys
from math import sqrt, pi
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from park import Model, IRON, EDGE, BRASS, WOOD, LIT, GLASS

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True, exist_ok=True)
sys.argv = [sys.argv[0], "--", str(out), "1", "60", "0", "45"]
from studio import camera, scene, rotation

colors = {
    IRON: (.086,.12,.19), EDGE: (.21,.29,.41), BRASS: (.56,.32,.09),
    WOOD: (.36,.072,.035), "Лак": (.49,.115,.051), "Волокна": (.17,.03,.018),
    "Тёмное железо": (.024,.03,.047), "Кирпич": (.49,.18,.09),
    "Обожжённый кирпич": (.36,.115,.06), "Камень": (.57,.49,.37),
    "Раствор": (.31,.23,.16), GLASS: (.89,.87,.71), LIT: (1,.47,.045),
}
materials = {}
for name, color in colors.items():
    mat = bpy.data.materials.new("Ramon • "+name)
    mat.diffuse_color = (*color,1)
    shader = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .48
    if name in (IRON,EDGE,BRASS):
        shader.inputs["Metallic"].default_value = .52
    if name == LIT:
        shader.inputs["Emission Color"].default_value = (*color,1)
        shader.inputs["Emission Strength"].default_value = 2.3
    materials[name] = mat

items = [
    ("bench","Скамья", "bench", (), 80),
    ("bench_back","Скамья со спины", "bench", (), 80),
    ("bin","Урна", "bin", (), 56),
    ("single_lamp","Одиночный фонарь", "lamp", (False,False), 112),
    ("single_lamp_lit","Одиночный фонарь • вечер", "lamp", (False,True), 112),
    ("double_lamp","Двойной фонарь", "lamp", (True,False), 112),
    ("double_lamp_lit","Двойной фонарь • вечер", "lamp", (True,True), 112),
    ("globe_post","Столб с плафоном", "post", (False,), 96),
    ("globe_post_back","Столб с плафоном сзади", "post", (True,), 96),
]
root = bpy.data.collections.new("Ramon • Парк")
scene.collection.children.link(root)
scene.cycles.samples = 10
scene.cycles.use_denoising = True
scene.view_settings.exposure = .5
inv = rotation.to_matrix().transposed()
for index, (key,title,kind,args,span) in enumerate(items):
    group = bpy.data.collections.new(title)
    root.children.link(group)
    model = Model()
    getattr(model,kind)(*args)
    points = []
    for name, data in model.parts.items():
        mesh = bpy.data.meshes.new(title+" • "+name)
        mesh.from_pydata(data.vertices, [], data.faces)
        if mesh.validate(verbose=False):
            raise ValueError("Исправлена геометрия "+mesh.name)
        keys = list(dict.fromkeys(data.colors))
        for material in keys:
            mesh.materials.append(materials[material])
        slots = {key:i for i,key in enumerate(keys)}
        mesh.polygons.foreach_set("material_index",[slots[c] for c in data.colors])
        obj = bpy.data.objects.new(mesh.name,mesh)
        obj["ron"] = key+".ron"
        if key=="bench_back":
            obj.rotation_euler.z = pi
        group.objects.link(obj)
        points.extend(inv @ (obj.rotation_euler.to_matrix() @ v) for v in data.vertices)
    low, high = min(p.y for p in points), max(p.y for p in points)
    camera.ortho_scale = span / sqrt(2)
    scene.camera.location = rotation.to_matrix() @ Vector((0,(low+high)/2,220))
    scene.render.resolution_x = scene.render.resolution_y = span*6
    scene.render.filepath = str(out / (key+".png"))
    print(key,"bounds",round((high-low)*sqrt(2),1),flush=True)
    bpy.ops.render.render(write_still=True)
    group.hide_render = True
    x,y = (index%3)*92,-100*(index//3)
    for obj in group.objects:
        obj.location = ((x-2*y)/2,(x+2*y)/2,0)

for group in root.children:
    group.hide_render = False
bpy.data.libraries.write(str(out / "park.blend"), {root}, compress=True)
