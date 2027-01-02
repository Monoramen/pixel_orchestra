"""Сборка кварталов для Ramon.blend в отдельном процессе Blender."""
from math import radians, sqrt
from pathlib import Path
import sys

import bpy
from mathutils import Vector as V, Euler

here = Path(__file__).resolve().parent
sys.path.insert(0,str(here))
from town_plan import layout, docs, ground, plan, Ground
from town import Town, palette, STONE, TRIM, BRICK, IRON

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True,exist_ok=True)
sys.argv = [sys.argv[0],"--",str(out),"1","60","0","45"]
from studio import camera, scene, rotation

materials = {}
for key,color in palette.items():
    mat = bpy.data.materials.new("Рамонь • "+key)
    mat.diffuse_color = (*color,1)
    mat.use_nodes = True
    shader = next(n for n in mat.node_tree.nodes if n.type=="BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .39 if key=="Стекло" else .8
    materials[key] = mat

root = bpy.data.collections.new("Ramon • Посёлок")
scene.collection.children.link(root)


def anchor(group,name,parent,at,angle=0):
    ob = bpy.data.objects.new(name,None)
    group.objects.link(ob)
    ob.empty_display_size = 3
    ob.parent = parent
    ob.location = at
    ob.rotation_euler.z = radians(angle)
    return ob


def emit(group,parent,parts,at,label,node=None):
    for title,data in parts.items():
        if not data.faces:
            continue
        name = label+" • "+title
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(data.vertices,[],data.faces)
        if mesh.validate(verbose=False):
            raise ValueError(name)
        keys = list(dict.fromkeys(data.colors))
        for key in keys:
            mesh.materials.append(materials[key])
        indices = {key:i for i,key in enumerate(keys)}
        mesh.polygons.foreach_set("material_index",[indices[k] for k in data.colors])
        ob = bpy.data.objects.new(name,mesh)
        group.objects.link(ob)
        ob.parent = parent
        ob.location = at
        if node:
            ob["ron_line"] = node.line
            ob["part"] = node.name


def add(group,parent,node,site,tag):
    f = node.fields
    if node.name in ("Turned","Group"):
        points = f["at"] if node.name=="Group" else [f["at"]]
        if site.key=="water_tower" and len(points)==4:
            points += [(120-x,120-y,z) for x,y,z in points]
        for i,at in enumerate(points):
            ob = anchor(group,f"{tag} • Группа {i+1}",parent,at,f.get("degrees",0))
            for part in f["parts"]:
                add(group,ob,part,site,tag)
    else:
        model = Town(site)
        model.rng.seed(f"{site.x},{site.y},{node.line}")
        emit(group,parent,model.build(node),f["at"],f"{tag} • {node.line:03}",node)


def foundations(group,parent,site,tag):
    model = Town(site)
    model.part("Цоколь")
    a,b,c,d = site.bounds()
    if site.key=="lovers_bridge":
        model.part("Лестницы и площадка")
        model.block((-24,6,-2),(24,44,28),STONE)
        model.block((-24,6,26),(24,44,2),TRIM)
        for edge,span,sign in [(0,84,-1),(114,46,1)]:
            for i in range(14):
                x = edge + sign*(span*(i+.5)/14+(24 if sign<0 else 0))
                z = 28-i*2
                model.box((x,28,z/2-1.8),(span/14,44,z+.4),STONE,.08)
                model.box((x,28,z-.8),(span/14+.24,44.4,1.6),TRIM,.1)
            for y in (6,50):
                start = edge-(24 if sign<0 else 0)
                model.rod([(start,y,42),(start+sign*span,y,14)],.9,IRON)
                for i in range(0,15,2):
                    x = start+sign*span*i/14
                    model.rod([(x,y,28-i*2),(x,y,42-i*2)],.7,IRON)
    else:
        low = min(ground.height(a+(c-a)*i/4,b+(d-b)*j/4)
                  for i in range(5) for j in range(5))
        h = max(2,site.level-low+1)
        if site.key=="water_tower":
            model.octagon(site.w,35,-h,h,STONE)
        else:
            model.block((a-site.x,b-site.y,-h),(c-a,d-b,h),STONE)
    emit(group,parent,model.parts,(0,0,0),tag)


base = anchor(root,"Посёлок • начало плана",None,(0,0,0))
sites = layout()
groups = []
for number,site in enumerate(sites,1):
    tag = f"{number:02}"
    group = bpy.data.collections.new(tag+" • "+site.name)
    groups.append(group)
    root.children.link(group)
    obj = anchor(group,site.name+" • участок",base,(site.x,site.y,site.level))
    obj["ron"] = "assets/buildings/"+site.key+".ron"
    obj["size"] = (site.w,site.d)
    obj["turn"] = site.turn
    foundations(group,obj,site,tag)
    if site.key=="house":
        obj["floors"] = site.floors
        obj["roof"] = site.roof
        emit(group,obj,Town(site).cottage(),(0,0,0),tag)
    else:
        doc = docs[site.key]
        if site.turn:
            mid = V((site.w/2,site.d/2,0))
            pivot = anchor(group,"Поворот • "+site.name,obj,mid,site.turn)
            obj = anchor(group,"Начало • "+site.name,pivot,-mid)
        if doc.get("faces_east"):
            obj = anchor(group,"Восток • "+site.name,obj,(site.w,0,0),90)
        for node in doc["body"].args[0]:
            add(group,obj,node,site,tag)
    print("OK",site.key,site.x,site.y,site.level,len(group.all_objects),flush=True)

roads = bpy.data.collections.new("Посёлок • Дороги")
root.children.link(roads)
model = Town(sites[0])
model.part("Дороги")
land = Ground(plan,(-2200,-3000,2100,3200))
for kind,r,x,y,a,b in land.ways:
    if kind!="road":
        continue
    start = V((x,y,0))
    delta = V((a-x,b-y,0))
    side = delta.normalized().cross(V((0,0,1)))*r
    n = max(1,round(delta.length/24))
    for i in range(n):
        mid = start+delta*((i+.5)/n)
        if abs(mid.x)>2200 or not -3000<mid.y<3200:
            continue
        points = []
        for j,sign in [(i,-1),(i+1,-1),(i+1,1),(i,1)]:
            p = start+delta*(j/n)+side*sign
            p.z = land.height(p.x,p.y)-.25
            points.append(p)
        model.loft([[p+V((0,0,z)) for p in points] for z in (-.6,0)],"Шифер")
emit(roads,base,model.parts,(0,0,0),"План")
roads.hide_render = True
bpy.data.libraries.write(str(out/"town.blend"),{root},compress=True)
base.scale.z = sqrt(2/3)
scene.camera.data.clip_end = 12000
scene.cycles.use_denoising = True
scene.cycles.samples = 4
scene.view_settings.exposure = .6
lights = [ob for ob in scene.objects if ob.type=="LIGHT"]
for ob in lights:
    ob.data.energy *= 64
    ob.data.size *= 8
    ob.location *= 8
    ob["offset"] = ob.location[:]


def preview(name,indices,angle=45,width=840):
    r = Euler((radians(60),0,radians(angle)))
    camera_obj = scene.camera
    camera_obj.rotation_euler = r
    mat = r.to_matrix()
    for i,g in enumerate(groups):
        g.hide_render = i not in indices
    bpy.context.view_layer.update()
    points = [mat.transposed() @ (ob.matrix_world @ V(corner))
              for i in indices for ob in groups[i].all_objects if ob.type=="MESH"
              for corner in ob.bound_box]
    low = V([min(p[i] for p in points) for i in range(3)])
    high = V([max(p[i] for p in points) for i in range(3)])
    center = mat @ ((high+low)/2)
    camera_obj.location = center+mat @ V((0,0,4800))
    camera.ortho_scale = max(high.x-low.x,high.y-low.y)*1.09
    for ob in lights:
        ob.location = center+V(ob["offset"])
        ob.rotation_euler = (center-ob.location).to_track_quat("-Z","Y").to_euler()
    scene.render.resolution_x = width
    scene.render.resolution_y = round(width*(high.y-low.y)/(high.x-low.x))
    scene.render.filepath = str(out/(name+".png"))
    bpy.ops.render.render(write_still=True)


for i in (0,1,2,3,4,5,6,7,8,len(sites)-1):
    preview(sites[i].key+str(i),[i],width=650 if i!=6 else 1050)
preview("mill-back",[1],225)
preview("street",[0,2,4,5],width=1120)
roads.hide_render = False
for g in groups:
    g.hide_render = False
with bpy.data.libraries.load(str(here/"scenes/Ramon.blend"),link=False) as (src,dst):
    dst.collections = ["Ramon • Дворцовый комплекс","Ramon • Дворец","Ramon • Фасады"]
for collection in dst.collections:
    scene.collection.children.link(collection)
    collection.hide_render = False
    for ob in collection.all_objects:
        if ob.name.startswith("Усадьба • начало плана"):
            ob.location = (0,0,0)
            ob.scale.z = sqrt(2/3)
        if ob.name.startswith("Дворец • начало плана"):
            ob.parent = base
            ob.location = (136-docs["palace"]["axis"],680,0)
        if ob.name.startswith("Мастерские • начало плана"):
            ob.location.x = -480
            ob.rotation_euler.z = radians(90)
scene.camera.rotation_euler = (0,0,0)
scene.camera.location = (0,100,4800)
camera.ortho_scale = 6600
scene.render.resolution_x = 1120
scene.render.resolution_y = 1700
for ob in lights:
    ob.location *= 5
    ob.location.z = 4200
    ob.data.energy *= 28
    ob.data.size *= 5
    ob.rotation_euler = (-ob.location).to_track_quat("-Z","Y").to_euler()
scene.render.filepath = str(out/"plan.png")
bpy.ops.render.render(write_still=True)
