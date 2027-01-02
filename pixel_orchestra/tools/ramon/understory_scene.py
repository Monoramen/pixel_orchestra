"""Рендер малой флоры и сборка коллекций для Ramon.blend."""
import sys
from math import sqrt
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from understory import Understory, VARIANTS

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True, exist_ok=True)
sys.argv = [sys.argv[0], "--", str(out), "1", "60", "0", "45"]
from studio import camera, scene, rotation

colors = {
    "Трава": (.19,.36,.058), "Светлая трава": (.38,.53,.12), "Тень": (.066,.16,.041),
    "Кончики": (.62,.69,.15), "Стебель": (.18,.26,.046), "Водоросли": (.055,.19,.114),
    "Рогоз": (.31,.097,.033), "Колос": (.78,.56,.19), "Ножка": (.74,.61,.43),
    "Кольцо": (.99,.91,.77), "Складки": (.49,.29,.135), "Красная шляпка": (.89,.052,.026),
    "Бурая шляпка": (.37,.13,.047), "Лисичка": (.93,.44,.044),
}
materials = {}
for name, color in colors.items():
    mat = bpy.data.materials.new("Ramon • "+name)
    mat.diffuse_color = (*color,1)
    shader = next(n for n in mat.node_tree.nodes if n.type=="BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .83
    materials[name] = mat

root = bpy.data.collections.new("Ramon • Грибы и травы")
scene.collection.children.link(root)
scene.cycles.samples = 6
scene.cycles.use_denoising = True
scene.view_settings.exposure = .52
inv = rotation.to_matrix().transposed()
for index, (title,kind,seed,side,width,height) in enumerate(VARIANTS):
    label = f"{index+1:02} • {title}"
    group = bpy.data.collections.new(label)
    root.children.link(group)
    parts = Understory(index).build()
    for name,data in parts.items():
        mesh = bpy.data.meshes.new(label+" • "+name)
        mesh.from_pydata(data.vertices, [], data.faces)
        if mesh.validate(verbose=False):
            raise ValueError(mesh.name)
        keys = list(dict.fromkeys(data.colors))
        for key in keys:
            mesh.materials.append(materials[key])
        slots = {key:i for i,key in enumerate(keys)}
        mesh.polygons.foreach_set("material_index",[slots[c] for c in data.colors])
        obj = bpy.data.objects.new(mesh.name,mesh)
        obj["variant"] = kind
        obj["seed"] = seed
        group.objects.link(obj)
    points = [inv @ v for data in parts.values() for v in data.vertices]
    low,high = min(p.y for p in points),max(p.y for p in points)
    extent = max(abs(p.x) for p in points)
    scale = min(width/(2*extent*sqrt(2)),height/((high-low)*sqrt(2)))
    for obj in group.objects:
        obj.scale = (scale,)*3
    camera.ortho_scale = side/sqrt(2)
    offset = 20.5 if side==48 else 6.5
    scene.camera.location = rotation.to_matrix() @ Vector((0,low*scale+offset/sqrt(2),220))
    scene.render.resolution_x = scene.render.resolution_y = side*12
    scene.render.filepath = str(out / (kind+".png"))
    print(kind,"bounds",round(extent*scale*sqrt(2)*2,1),round((high-low)*scale*sqrt(2),1),flush=True)
    bpy.ops.render.render(write_still=True)
    group.hide_render = True
    x,y = 40*(index%5),-37*(index//5)
    for obj in group.objects:
        obj.location = ((x-2*y)/2,(x+2*y)/2,0)

for group in root.children:
    group.hide_render = False
bpy.data.libraries.write(str(out / "understory.blend"), {root}, compress=True)
