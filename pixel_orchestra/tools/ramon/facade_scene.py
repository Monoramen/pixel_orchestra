"""Blender -b Ramon.blend --python-exit-code 1 -P facade_scene.py -- <папка>."""
from pathlib import Path
from math import pi, sqrt, radians
import sys

import bpy
from mathutils import Vector as V, Euler

sys.path.insert(0,str(Path(__file__).resolve().parent))
from facades import Facades, windows, mark
from palace import TRIM, METAL, SEAM, STONE, BAR, BRICK, GLASS, X, Y, UP

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True,exist_ok=True)
scene = bpy.context.scene
palace = bpy.data.collections["Ramon • Дворец"]
estate = bpy.data.collections["Ramon • Дворцовый комплекс"]
root = bpy.data.collections.new("Ramon • Фасады")
scene.collection.children.link(root)
groups = {}
materials = {m.name.split(" • ")[1]:m for m in bpy.data.materials if m.name.startswith("Дворец • ")}
for mat in bpy.data.materials:
    if mat.name.startswith("Усадьба • "):
        materials.setdefault(mat.name.split(" • ")[1],mat)
awning = bpy.data.materials.new("Дворец • Навес")
awning.diffuse_color = (.6,.4,.26,1)
shader = next(n for n in awning.node_tree.nodes if n.type=="BSDF_PRINCIPLED")
shader.inputs["Base Color"].default_value = awning.diffuse_color
shader.inputs["Roughness"].default_value = .35
materials["Навес"] = awning


def attach(parent,model,title,at=(0,0,0),angle=0):
    group = parent.users_collection[0]
    if group.name not in groups:
        child = bpy.data.collections.new("Отделка • "+group.name)
        root.children.link(child)
        groups[group.name] = child
    for part,data in model.parts.items():
        if not data.faces:
            continue
        name = group.name+" • "+title+" • "+part
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(data.vertices,[],data.faces)
        if mesh.validate(verbose=False):
            raise ValueError(name)
        keys = list(dict.fromkeys(data.colors))
        for key in keys:
            mesh.materials.append(materials[key])
        mesh.polygons.foreach_set("material_index",[keys.index(c) for c in data.colors])
        ob = bpy.data.objects.new(name,mesh)
        groups[group.name].objects.link(ob)
        ob["wall"] = parent.name
        ob["source"] = "rear.png" if title=="Галерея" else "Отделка Blender"
        ob.location = at
        ob.rotation_euler.z = angle


def wall(parent,main):
    w,d,h = parent["size"]
    if d<20:
        return
    base = 20 if main else 16 if w==368 else 12
    north = Facades()
    west = Facades()
    if main and w==180:
        north.palace_back()
        attach(parent,north,"Галерея",(w,d,0),pi)
        west.wall(d,h,base,[],True)
        attach(parent,west,"Запад",(0,d,0),-pi/2)
        return
    if main and w==64:
        back = windows([22,42],133,11,32,"Arched")
        near = windows([32],52,18,58,"Hooded")
        north.wall(w,h,base,[back,windows([32],55,17,48,"Hooded")],True)
        west.wall(d,h,base,[near,back],True)
    elif main and w==106:
        north.wall(w,h,base,[windows([28,55,82],34,15,40,"Hooded")],True)
        west.wall(d,h,base,[],True)
    elif main and w==82:
        north.wall(w,h,base,[windows([19,41,63],31,13,39,"Hooded")],False)
        west.wall(d,h,base,[windows([55],31,17,40,"Hooded")],False)
    elif main and w==100:
        west.wall(d,h,base,[],True)
        attach(parent,west,"Запад",(0,d,0),-pi/2)
        return
    elif main:
        return
    else:
        xs = [round((i+.5)*w/max(1,round(w/34))) for i in range(max(1,round(w/34)))]
        sides = [round((i+.5)*d/max(1,round(d/36))) for i in range(max(1,round(d/36)))]
        def row(points):
            marks = [windows(points,22,15,32,"Sash")]
            if h>=130:
                marks.append(windows(points,82,13,34,"Hooded"))
            return marks
        north.wall(w,h,base,row(xs),h>=130)
        west.wall(d,h,base,row(sides),h>=130)
    attach(parent,north,"Север",(w,d,0),pi)
    attach(parent,west,"Запад",(0,d,0),-pi/2)


for group in (palace,estate):
    for ob in group.all_objects:
        if ob.get("part")=="Walls" and "Стена" in ob.name:
            wall(ob,group==palace)
        elif ob.get("part")=="Roof" and "size" in ob and ob["size"][0]!=ob["size"][1]:
            w,d,h = ob["size"]
            if h in (22,44,46) and group==palace or h==46 and group==estate:
                continue
            model = Facades()
            model.roof_end(w,d,h,"y" if group==estate and h==44 else "x")
            attach(ob,model,"Торцы")
        elif ob.get("part")=="Chimney" and "Стена" in ob.name:
            for name,at,angle in [("Север",(14,14,0),pi),("Запад",(0,14,0),-pi/2)]:
                model = Facades()
                model.masonry_face(14,round(ob.dimensions.z),0)
                attach(ob,model,name,at,angle)
        elif ob.get("part")=="RoundWalls":
            model = Facades()
            model.tower()
            attach(ob,model,"Северная сторона")
        elif ob.get("part")=="Shaft" and "кладка" in ob.name:
            w,d,h = ob["size"]
            cut = {46:11,38:9,34:8}[w]
            for name,at,angle in [("Север",(w-cut,d,0),pi),("Запад",(0,d-cut,0),-pi/2)]:
                model = Facades()
                model.part("Стрельчатое окно")
                marks = [windows([(w-2*cut)//2],6 if h==54 else 72 if h==158 else 32,
                                 9 if h==54 else 11,34 if h==54 else 38,"Lancet")]
                if h==158 and name=="Север":
                    marks.append(mark("Clock",x=12,y=137,r=11))
                model.facade("south",(w,w,h),marks)
                attach(ob,model,name,at,angle)
        elif ob.get("part")=="Arch" and "Свод" in ob.name:
            model = Facades()
            model.part("Арка")
            model.arch({"size":(89,16,80),"axis":42,"half":31,"vault":64})
            del model.parts["Свод"]
            attach(ob,model,"Север",(84,16,0),pi)

bpy.data.libraries.write(str(out/"facades.blend"),{root},compress=True)
for ob in root.all_objects:
    ob.parent = bpy.data.objects[ob["wall"]]
for c in scene.collection.children:
    c.hide_render = c not in (root,palace,estate)
for ob in list(scene.objects):
    if ob.type=="LIGHT":
        ob.hide_render = True
scene.render.engine = "CYCLES"
scene.cycles.samples = 5
scene.cycles.use_denoising = True
scene.render.film_transparent = True
scene.render.resolution_percentage = 100
scene.view_settings.view_transform = "Standard"
scene.view_settings.exposure = .7
scene.world.color = (.48,.52,.62)
cam = scene.camera
cam.data.clip_end = 5000
cam.data.type = "ORTHO"
lamps = []
for key,offset,power in [("Key",(-300,-450,510),2200000),("Fill",(340,120,300),620000)]:
    light = bpy.data.lights.new(key,"AREA")
    light.size = 250
    light.energy = power
    ob = bpy.data.objects.new(key,light)
    scene.collection.objects.link(ob)
    lamps.append((ob,V(offset)))


def render(name,center,width,height,azimuth):
    r = Euler((radians(60),0,radians(azimuth)))
    cam.rotation_euler = r
    cam.location = center+r.to_matrix()@V((0,0,1800))
    cam.data.ortho_scale = width/sqrt(2)
    scene.render.resolution_x = 1050
    scene.render.resolution_y = round(1050*height/width)
    for ob,offset in lamps:
        ob.location = center+r.to_matrix()@V((offset.x,offset.z,abs(offset.y)+180))
        ob.rotation_euler = (center-ob.location).to_track_quat("-Z","Y").to_euler()
    scene.render.filepath = str(out/(name+".png"))
    bpy.ops.render.render(write_still=True)


print("OK",len(root.all_objects),flush=True)
center = palace.objects[0].location+V((216,88,108))
for angle in (225,315,135,45):
    render("palace-"+str(angle),center,735,680,angle)
origin = estate.objects[0].location
render("corps",origin+V((120,80,72)),1550,950,225)
render("services",origin+V((-380,430,52)),1190,850,225)
render("gates",origin+V((136,105,128)),480,465,225)
