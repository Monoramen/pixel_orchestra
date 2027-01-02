"""Blender -b --python-exit-code 1 -P tools/ramon/estate_scene.py -- target/ramon-pilot/estate"""
from math import sqrt, pi
from pathlib import Path
import sys

import bpy
from mathutils import Vector as V

here = Path(__file__).resolve().parent
sys.path.insert(0,str(here))
from estate import Estate
from estate_ground import Ground
from palace_ron import read

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True,exist_ok=True)
sys.argv = [sys.argv[0],"--",str(out),"1","60","0","45"]
from studio import camera, scene, rotation

assets = here.parents[1]/"assets"
ground = Ground(assets/"ramon"/"plan.txt")
files = ["clock_tower","gate_tower","gate_arch","arch_leaf","wing","suite","workshop",
         "utility","services","fountain","palace"]
docs = {key:read(assets/"buildings"/(key+".ron")) for key in files}
axis,gates,half = 136,80,31
arch = docs["gate_arch"]["size"][0]//2
leaf_w,leaf_d = docs["arch_leaf"]["size"]
fw,fd = docs["fountain"]["size"]
# houses() и sites() в src/world/ramon.rs. Начало — юго-западный угол.
layout = [
    ("clock_tower","Часовая башня",axis-arch-docs["clock_tower"]["size"][0],gates),
    ("gate_tower","Правая башня",axis+arch,gates),
    ("gate_arch","Проездная арка",axis-arch,gates+6),
    ("arch_leaf","Левая створка",axis-half,gates+13-leaf_d),
    ("arch_leaf","Правая створка",axis+half-leaf_w,gates+13-leaf_d),
    ("wing","Флигель",-450,96),("suite","Свитский корпус",360,24),
    ("workshop","Мастерские",-606,192),("utility","Хозяйственный корпус",-625,633),
    ("services","Крыло служб",-300,633-docs["services"]["size"][1]),
    ("fountain","Цветник в чаше",131-fw//2,412-fd//2),
]
palace_at = (axis-docs["palace"]["axis"],680,0)
assert palace_at[0]+docs["palace"]["axis"]==layout[2][2]+docs["gate_arch"]["body"].args[0][0].fields["axis"]

colors = {
    "Кирпич":(.62,.135,.052),"Кирпич светлый":(.76,.19,.074),"Кирпич тёмный":(.44,.084,.036),
    "Раствор":(.32,.077,.045),"Устье":(.045,.021,.017),"Белый камень":(.88,.68,.51),
    "Цоколь":(.56,.413,.295),"Светлый камень":(.95,.83,.65),"Кровля":(.18,.235,.34),
    "Фальц":(.39,.5,.66),"Стекло":(.057,.112,.22),"Переплёт":(.095,.127,.19),
    "Дерево":(.22,.079,.032),"Тёмное дерево":(.095,.035,.018),"Латунь":(.9,.54,.14),
    "Чугун":(.042,.053,.08),"Кромка":(.23,.26,.32),"Фонарь":(.99,.58,.08),
    "Земля":(.12,.049,.033),"Стебель":(.13,.24,.043),"Пыльник":(.98,.77,.22),
    "Серединка":(.96,.53,.035),"Лист0":(.034,.11,.034),"Лист1":(.063,.19,.04),
    "Лист2":(.16,.29,.06),"Лист3":(.25,.39,.09),"road":(.26,.25,.275),
    "path":(.36,.33,.32),"gravel":(.36,.33,.32),"brick":(.46,.365,.285),
    "lawn":(.14,.235,.065),"lot":(.16,.19,.09),
}
for name,value in {"r":(.91,.046,.035),"o":(.97,.28,.04),"y":(.97,.69,.055),
                   "w":(.95,.94,.84),"p":(.87,.25,.42)}.items():
    colors[name] = value
    colors[name+" • основание"] = tuple(c*.64 for c in value)
materials = {}
for name,color in colors.items():
    mat = bpy.data.materials.new("Усадьба • "+name)
    mat.diffuse_color = (*color,1)
    shader = next(n for n in mat.node_tree.nodes if n.type=="BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .48 if name in ("Кровля","Фальц","Стекло") else .85
    if name in ("Кровля","Фальц","Чугун"):
        shader.inputs["Metallic"].default_value = .32
    if name=="Фонарь":
        shader.inputs["Emission Color"].default_value = (*color,1)
        shader.inputs["Emission Strength"].default_value = 1.3
    materials[name] = mat

root = bpy.data.collections.new("Ramon • Дворцовый комплекс")
scene.collection.children.link(root)


def anchor(group, name, parent, at):
    obj = bpy.data.objects.new(name,None)
    obj.empty_display_type = "PLAIN_AXES"
    obj.empty_display_size = 1
    obj.parent = parent
    obj.location = at
    group.objects.link(obj)
    return obj


def mesh_object(group, name, data, parent, at):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(data.vertices,[],data.faces)
    if mesh.validate(verbose=False):
        raise ValueError(name)
    keys = list(dict.fromkeys(data.colors))
    for key in keys:
        mesh.materials.append(materials[key])
    indices = {key:i for i,key in enumerate(keys)}
    mesh.polygons.foreach_set("material_index",[indices[k] for k in data.colors])
    obj = bpy.data.objects.new(name,mesh)
    group.objects.link(obj)
    obj.parent = parent
    obj.location = at
    return obj


def add(group,parent,node,path):
    f = node.fields
    if node.name=="Group":
        for index, at in enumerate(f["at"]):
            obj = anchor(group,f"{node.line:03} • Группа {index+1}",parent,at)
            obj["ron_path"] = path
            obj["ron_line"] = node.line
            obj["at_index"] = index
            for i,part in enumerate(f["parts"]):
                add(group,obj,part,f"{path}.parts[{i}]")
        return
    parts = Estate().build(node)
    for name,data in parts.items():
        if not data.faces:
            continue
        label = f"{node.line:03} • {node.name} • {name}"
        obj = mesh_object(group,label,data,parent,f.get("at",(0,0,0)))
        obj["ron_path"] = path
        obj["ron_line"] = node.line
        obj["part"] = node.name
        if "size" in f:
            obj["size"] = f["size"]


base = anchor(root,"Усадьба • начало плана",None,(0,0,0))
base["axis"] = axis
base["palace_at"] = palace_at
for index,(key,title,x,y) in enumerate(layout):
    doc = docs[key]
    w,d = doc["size"]
    if doc.get("faces_east"):
        w,d = d,w
    z = round(ground.height(x+w/2,y+d/2))
    group = bpy.data.collections.new(f"{index+1:02} • {title}")
    root.children.link(group)
    b = anchor(group,title+" • начало плана",base,(x,y,z))
    b["ron"] = "assets/buildings/"+key+".ron"
    b["size"] = (w,d)
    if doc.get("faces_east"):
        b.location.x += w
        b.rotation_euler.z = pi/2
    for i,node in enumerate(doc["body"].args[0]):
        add(group,b,node,f"body[{i}]")
    print(key,len(group.all_objects),"parts",b.location[:],flush=True)

court = bpy.data.collections.new("12 • Двор и дорожки")
root.children.link(court)
floor = mesh_object(court,"Рельеф • plan.txt",ground.mesh(),base,(0,0,0))
floor["source"] = "assets/ramon/plan.txt"
bpy.data.libraries.write(str(out/"estate.blend"),{root},compress=True)

# Только в процессе проверки: исходный дворец читаем из сохранённого файла.
with bpy.data.libraries.load(str(here/"scenes"/"Ramon.blend"),link=False) as (src,dst):
    dst.collections = ["Ramon • Дворец"]
palace = dst.collections[0]
scene.collection.children.link(palace)
palace.hide_render = False
start = palace.objects["Дворец • начало плана"]
start.parent = base
start.location = palace_at
base.scale.z = sqrt(2/3)
scene.camera.data.clip_end = 5000
scene.cycles.use_denoising = True
scene.cycles.samples = 6
scene.view_settings.exposure = .6
for obj in scene.objects:
    if obj.type=="LIGHT":
        obj.location *= 8
        obj.location += V((50,420,100))
        obj.data.energy *= 64
        obj.data.size *= 8
        obj.rotation_euler = (V((50,420,100))-obj.location).to_track_quat("-Z","Y").to_euler()


def render(name,x,y,z,width,height):
    camera.ortho_scale = width/sqrt(2)
    scene.camera.location = rotation.to_matrix() @ V(((x+y)/sqrt(2),((y-x)/2+z)/sqrt(2),2500))
    scene.render.resolution_x = 1280
    scene.render.resolution_y = round(1280*height/width)
    scene.render.filepath = str(out/(name+".png"))
    bpy.ops.render.render(write_still=True)


render("estate",40,420,48,2450,1430)
render("gates",136,100,145,460,405)
render("corps",90,90,105,1560,1020)
render("services",-390,431,63,1140,840)
