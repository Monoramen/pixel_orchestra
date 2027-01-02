"""Blender -b --python-exit-code 1 -P tools/ramon/palace_scene.py -- target/ramon-pilot/palace"""
import sys
from pathlib import Path
from math import sqrt, radians

import bpy
from mathutils import Vector

here = Path(__file__).resolve().parent
sys.path.insert(0,str(here))
from palace import Palace, BRICK, TRIM, METAL, STONE, GLASS, BAR, SEAM, WOOD
from palace_ron import read

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True,exist_ok=True)
sys.argv = [sys.argv[0],"--",str(out),"1","60","0","45"]
from studio import camera, scene, rotation

source = here.parents[1]/"assets"/"buildings"/"palace.ron"
doc = read(source)
groups = ["Главный корпус","Западная башня","Два щипца","Входная башня",
          "Крыльцо","Правое крыло","Верхний ярус крыла","Круглая башня"]
colors = {
    BRICK:(.61,.135,.061),"Кирпич светлый":(.72,.18,.072),"Кирпич тёмный":(.46,.097,.047),
    "Раствор":(.32,.077,.045),"Устье":(.045,.021,.017),TRIM:(.88,.68,.51),STONE:(.56,.413,.295),
    METAL:(.18,.235,.34),SEAM:(.39,.5,.66),GLASS:(.057,.112,.22),
    BAR:(.095,.127,.19),WOOD:(.22,.079,.032),"Латунь":(.9,.54,.14),
    "Кора":(.23,.11,.046),"Жилка":(.32,.45,.09),"Лист0":(.034,.11,.034),
    "Лист1":(.063,.19,.04),"Лист2":(.16,.29,.06),"Лист3":(.25,.39,.09),
}
materials = {}
for name,color in colors.items():
    mat = bpy.data.materials.new("Дворец • "+name)
    mat.diffuse_color = (*color,1)
    shader = next(n for n in mat.node_tree.nodes if n.type=="BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .42 if name in (METAL,SEAM,GLASS) else .84
    if name in (METAL,SEAM):
        shader.inputs["Metallic"].default_value = .33
    materials[name] = mat

root = bpy.data.collections.new("Ramon • Дворец")
scene.collection.children.link(root)
base = bpy.data.objects.new("Дворец • начало плана",None)
root.objects.link(base)
base["ron"] = "assets/buildings/palace.ron"
base["size"] = doc["size"]
base["axis"] = doc["axis"]
base["shadow"] = doc["shadow"]
base.empty_display_size = 1
base.empty_display_type = "PLAIN_AXES"


def add(group, parent, node, path):
    f = node.fields
    if node.name=="Group":
        for index, at in enumerate(f["at"]):
            anchor = bpy.data.objects.new(f"{group.name} • {path}.{index}",None)
            group.objects.link(anchor)
            anchor.parent = parent
            anchor.location = at
            anchor.empty_display_size = 1
            anchor.empty_display_type = "PLAIN_AXES"
            anchor["ron_path"] = path
            anchor["at_index"] = index
            anchor["ron_line"] = node.line
            for i,part in enumerate(f["parts"]):
                add(group,anchor,part,f"{path}.parts[{i}]")
        return
    model = Palace()
    parts = model.build(node)
    # Восточная стена главного корпуса примыкает к крылу. Скрываем швы
    # на границе двух тел, оставляя окна на верхней части фасада.
    if node.name=="Walls" and group==root.children[0]:
        for vertex in parts["Стена"].vertices:
            if vertex.x > f["size"][0]-.5:
                vertex.x -= .65
    for name,data in parts.items():
        if not data.faces:
            continue
        label = f"{node.line:03} • {node.name} • {name}"
        mesh = bpy.data.meshes.new(label)
        mesh.from_pydata(data.vertices,[],data.faces)
        if mesh.validate(verbose=False):
            raise ValueError("Некорректная геометрия "+label)
        keys = list(dict.fromkeys(data.colors))
        for key in keys:
            mesh.materials.append(materials[key])
        indices = {key:i for i,key in enumerate(keys)}
        mesh.polygons.foreach_set("material_index",[indices[k] for k in data.colors])
        obj = bpy.data.objects.new(label,mesh)
        group.objects.link(obj)
        obj.parent = parent
        obj.location = f["at"]
        obj["ron_path"] = path
        obj["ron_line"] = node.line
        obj["part"] = node.name
        if "size" in f:
            obj["size"] = f["size"]
        if node.name=="Walls" and name=="Фасад • south":
            for mark in f.get("south",[]):
                if mark.name=="GreatDoor":
                    obj["door_axis"] = mark.fields["x"]
                    assert parent.location.x+obj.location.x+obj["door_axis"]==doc["axis"]


count = 0
for i,node in enumerate(doc["body"].args[0]):
    if node.name=="Group":
        title = groups[count]
        count += 1
        group = bpy.data.collections.new(f"{count:02} • {title}")
        root.children.link(group)
    elif node.name=="Bush":
        group = bpy.data.collections.get("09 • Кусты у цоколя")
        if group is None:
            group = bpy.data.collections.new("09 • Кусты у цоколя")
            root.children.link(group)
    elif node.name=="Chimney":
        group = root.children[0]
    else:
        raise ValueError(node.name)
    add(group,base,node,f"body[{i}]")
assert count==len(groups)
bpy.context.view_layer.update()
print("Меши",len(root.all_objects),"коллекции",len(root.children),flush=True)
bpy.data.libraries.write(str(out/"palace.blend"),{root},compress=True)

for obj in scene.objects:
    if obj.type=="LIGHT":
        obj.location *= 3.1
        obj.location += Vector((205,82,105))
        obj.data.energy *= 9.61
        obj.data.size *= 3.1
        obj.rotation_euler = (Vector((205,82,105))-obj.location).to_track_quat("-Z","Y").to_euler()
scene.camera.data.clip_end = 2400
scene.cycles.use_denoising = True
scene.cycles.samples = 8
scene.view_settings.exposure = .5
inv = rotation.to_matrix().transposed()
# Координаты игры: x+y, (y-x)/2+z. Масштаб высоты нужен только для превью.
base.scale.z = sqrt(2/3)
bpy.context.view_layer.update()
points = [inv @ (obj.matrix_world @ Vector(v)) for obj in root.all_objects if obj.type=="MESH"
          for v in obj.bound_box]
cx,cy = [(min(p[i] for p in points)+max(p[i] for p in points))/2 for i in (0,1)]
span = max(p.x for p in points)-min(p.x for p in points)
camera.ortho_scale = span+16
scene.camera.location = rotation.to_matrix() @ Vector((cx,cy,1000))
scene.render.resolution_x = 1350
scene.render.resolution_y = 1160
scene.render.filepath = str(out/"palace.png")
bpy.ops.render.render(write_still=True)
scene.camera.location = rotation.to_matrix() @ Vector((276/sqrt(2),-69/sqrt(2),1000))
camera.ortho_scale = 212/sqrt(2)
scene.render.resolution_x = 720
scene.render.resolution_y = 780
scene.render.filepath = str(out/"entrance.png")
bpy.ops.render.render(write_still=True)
