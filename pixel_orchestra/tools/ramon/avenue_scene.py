"""Перед сборкой: cargo test --lib save_park_planting -- --ignored.
Blender -b --python-exit-code 1 -P tools/ramon/avenue_scene.py -- target/ramon-pilot/avenue
"""
from ast import literal_eval
from math import sqrt, tau
from pathlib import Path
import sys

import bpy
from mathutils import Vector as V

here = Path(__file__).resolve().parent
sys.path.insert(0,str(here))
from palace_ron import read
from estate_ground import Ground
from avenue_plan import BOUNDS, surfaces, greenery, planting
from avenue import Avenue

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True,exist_ok=True)
sys.argv = [sys.argv[0],"--",str(out),"1","60","0","45"]
from studio import camera, scene, rotation

project = here.parents[1]
assets = project/"assets"
ground = Ground(assets/"ramon/plan.txt",BOUNDS)
plantings = literal_eval((project/"target/ramon-pilot/park.ron").read_text(encoding="utf8"))
docs = {key:read(assets/"buildings"/(key+".ron")) for key in
        ("clipped_linden","fish","fountain","avenue")}
colors = {
    "Кора":(.26,.12,.045),"Побеги":(.33,.17,.069),"Газон":(.15,.26,.064),
    "Гравий":(.54,.413,.29),"Земля":(.31,.21,.1),"Дорога":(.36,.34,.33),
    "Плита":(.67,.5,.33),"Известняк":(.92,.75,.55),"Вода":(.04,.3,.34),
    "Струя":(.24,.66,.81),"Блик":(.91,.98,1),
}
for i,c in enumerate([(.045,.105,.012),(.09,.19,.027),(.18,.32,.05),(.37,.49,.09),(.6,.67,.14)]):
    colors[f"Зелень {i}"] = c

materials = {}
for key,color in colors.items():
    mat = bpy.data.materials.new("Аллея • "+key)
    mat.diffuse_color = (*color,1)
    shader = next(n for n in mat.node_tree.nodes if n.type=="BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .26 if key in ("Струя","Вода","Блик") else .85
    if key in ("Газон","Гравий","Дорога","Плита","Вода"):
        nodes = mat.node_tree.nodes
        links = mat.node_tree.links
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = .22 if key=="Газон" else 1.8
        noise.inputs["Detail"].default_value = 4
        links.new(nodes.new("ShaderNodeTexCoord").outputs["Object"],noise.inputs["Vector"])
        ramp = nodes.new("ShaderNodeValToRGB")
        for stop,x,b in zip(ramp.color_ramp.elements,(.25,.75),(.66,1.36)):
            stop.position = x
            stop.color = (*[min(1,v*b) for v in color],1)
        links.new(noise.outputs[0],ramp.inputs[0])
        links.new(ramp.outputs[0],shader.inputs["Base Color"])
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = .26
        links.new(noise.outputs[0],bump.inputs["Height"])
        links.new(bump.outputs[0],shader.inputs["Normal"])
    materials[key] = mat

root = bpy.data.collections.new("Ramon • Парк и аллеи")
scene.collection.children.link(root)


def collection(name):
    group = bpy.data.collections.new(name)
    root.children.link(group)
    return group


def add(group,name,data,pos=(0,0,0)):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(data.vertices,[],data.faces)
    if mesh.validate(verbose=False):
        raise ValueError(name)
    keys = list(dict.fromkeys(data.colors))
    for key in keys:
        mesh.materials.append(materials[key])
    indexes = {key:i for i,key in enumerate(keys)}
    mesh.polygons.foreach_set("material_index",[indexes[k] for k in data.colors])
    obj = bpy.data.objects.new(name,mesh)
    group.objects.link(obj)
    obj.location = pos
    return obj


def place(group,model,kind,pos,title):
    for name,data in model.parts.items():
        obj = add(group,title+" • "+name,data,pos)
        obj["ron"] = "assets/buildings/"+kind+".ron"
        if name.startswith("body["):
            obj["ron_path"] = name.split(" • ")[0]
        elif kind=="clipped_linden":
            obj["ron_path"] = "body[1]" if name=="Ствол" else "body[2]"
        obj["plan_at"] = pos


terrain = collection("01 • Газоны и дорожки")
for kind,data in surfaces(ground).items():
    add(terrain,"Парк • "+kind,data)["source"] = "assets/ramon/plan.txt"
add(terrain,"Травинки",greenery(ground))
lindens = collection("02 • Стриженые липы")
hedges = collection("03 • Изгороди")
count = 0
for i,(kind,pos,size) in enumerate(plantings):
    model = Avenue()
    if kind=="clipped_linden":
        count += 1
        model.linden(docs[kind],63+count)
        place(lindens,model,kind,pos,f"Липа {count:02}")
    elif kind=="hedge":
        model.rng.seed(i)
        model.hedge(*size,20)
        place(hedges,model,kind,pos,f"Изгородь {i+1:02}")
    else:
        raise ValueError(kind)
assert count==18
print("Lindens",count,"hedges",len(hedges.objects)//2,flush=True)

with bpy.data.libraries.load(str(here/"scenes/Ramon.blend"),link=False) as (src,dst):
    dst.collections = ["05 • Белые цветы","06 • Розовые цветы","07 • Золотые цветы"]
beds = {name:collection(name) for name in ["Круглая клумба","Партер 1","Партер 2"]}
for index,(name,kind,p) in enumerate(planting()):
    source = dst.collections[kind-5]
    for ob in source.objects:
        copy = ob.copy()
        beds[name].objects.link(copy)
        copy.location = (p.x,p.y,ground.height(*p))
        copy.rotation_euler.z = index*2.4
        copy["plan_at"] = copy.location[:]
        copy["source"] = "world/ramon.rs • shrubs"
        copy.name = f"{name} • {index+1:03} • "+ob.name.split(" • ")[-1]

segments = collection("04 • Аллея 76 × 288")
for j in range(2):
    model = Avenue()
    model.rng.seed(43+j)
    model.segment(docs["avenue"])
    place(segments,model,"avenue",(940,288*j,0),f"Секция {j+1}")
fish = collection("05 • Фонтан с рыбой")
model = Avenue()
model.fish(docs["fish"])
place(fish,model,"fish",(114,1104,-18),"Рыба")
terrace = Avenue()
terrace.part("Площадка")
for y in range(1080,1190,12):
    for x in range(-18,290,24):
        w,d = min(24,290-x),min(12,1190-y)
        terrace.box((x+w/2,y+d/2,-20),(w-.18,d-.18,4),"Плита",.15)
add(fish,"Нижняя терраса",terrace.mesh)
water = collection("06 • Чаша со струёй")
model = Avenue()
model.fountain(docs["fountain"])
place(water,model,"fountain",(79,360,0),"Фонтан")
water.hide_render = True
water.hide_viewport = True
bpy.data.libraries.write(str(out/"avenue.blend"),{root},compress=True)

scene.camera.data.clip_end = 5000
scene.cycles.use_denoising = True
scene.cycles.samples = 5
scene.view_settings.exposure = .66
scene.camera.rotation_euler = rotation
for ob in scene.objects:
    if ob.type=="LIGHT":
        ob.data.energy *= 16
        ob.data.size *= 4


def render(name,center,width,height):
    center = V(center)
    for ob in scene.objects:
        if ob.type=="LIGHT":
            offset = V((-320,-520,720)) if ob.name=="Key" else V((580,240,320))
            ob.location = center+offset
            ob.rotation_euler = (-offset).to_track_quat("-Z","Y").to_euler()
    camera.ortho_scale = width/sqrt(2)
    scene.camera.location = center+rotation.to_matrix()@V((0,0,2200))
    scene.render.resolution_x = 960
    scene.render.resolution_y = round(960*height/width)
    scene.render.filepath = str(out/(name+".png"))
    bpy.ops.render.render(write_still=True)


render("fish",(136,1135,9),165,134)
render("alley",(132,-480,50),960,610)
render("ring",(119,-1381,53),790,475)
render("park",(30,-1190,40),3930,2170)
terrain.hide_render = True
render("segments",(978,288,4),720,400)
water.hide_render = False
render("fountain",(131,412,15),235,160)
