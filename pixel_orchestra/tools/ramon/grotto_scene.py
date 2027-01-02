"""Blender -b --python-exit-code 1 -P tools/ramon/grotto_scene.py -- target/ramon-pilot/grotto"""
import sys
from math import radians, sqrt, pi
from pathlib import Path
import bpy
from mathutils import Vector as V, Euler

here = Path(__file__).resolve().parent
sys.path.insert(0,str(here))
from palace_ron import read
from grotto import Mason

out = Path(sys.argv[sys.argv.index("--")+1]).resolve()
out.mkdir(parents=True,exist_ok=True)
sys.argv = [sys.argv[0],"--",str(out),"1","60","0","45"]
from studio import camera, scene, rotation

colors = {"Камень":(.61,.45,.33),"Плита":(.75,.58,.43),"Песчаник":(.51,.36,.24),
          "Известняк":(.91,.75,.58),"Бут":(.34,.22,.14),"Тень":(.019,.012,.009),
          "Газон":(.19,.32,.056),"Трава":(.31,.48,.08),"Вода":(.04,.29,.33),
          "Пена":(.84,.95,1),"Струя":(.28,.58,.7)}
materials = {}
for key,color in colors.items():
    mat = bpy.data.materials.new("Грот • "+key)
    mat.diffuse_color = (*color,1)
    nodes,links = mat.node_tree.nodes,mat.node_tree.links
    shader = next(n for n in nodes if n.type=="BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*color,1)
    shader.inputs["Roughness"].default_value = .29 if key in ("Вода","Струя","Пена") else .87
    if key in ("Камень","Плита","Песчаник","Бут","Газон","Вода"):
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = .52
        noise.inputs["Detail"].default_value = 5
        links.new(nodes.new("ShaderNodeTexCoord").outputs["Object"],noise.inputs["Vector"])
        ramp = nodes.new("ShaderNodeValToRGB")
        for stop,level in zip(ramp.color_ramp.elements,(.6,1.38)):
            stop.color = (*[v*level for v in color],1)
        links.new(noise.outputs[0],ramp.inputs[0])
        links.new(ramp.outputs[0],shader.inputs["Base Color"])
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = .39
        links.new(noise.outputs[0],bump.inputs["Height"])
        links.new(bump.outputs[0],shader.inputs["Normal"])
    materials[key] = mat

root = bpy.data.collections.new("Ramon • Грот и лестницы")
scene.collection.children.link(root)


def collection(name):
    group = bpy.data.collections.new(name)
    root.children.link(group)
    return group


def mesh(group,title,data,position):
    m = bpy.data.meshes.new(title)
    m.from_pydata(data.vertices,[],data.faces)
    if m.validate(verbose=False):
        raise ValueError(title)
    keys = list(dict.fromkeys(data.colors))
    for key in keys:
        m.materials.append(materials[key])
    m.polygons.foreach_set("material_index",[keys.index(k) for k in data.colors])
    obj = bpy.data.objects.new(title,m)
    group.objects.link(obj)
    obj.location = position
    return obj


def build(group,key,position):
    doc = read(here.parents[1]/"assets"/"buildings"/(key+".ron"))
    def add(node,path,at):
        if node.name=="Group":
            for j,offset in enumerate(node.fields["at"]):
                for i,part in enumerate(node.fields["parts"]):
                    add(part,f"{path}.parts[{i}]",at+V(offset))
            return
        maker = Mason()
        maker.rng.seed(node.line)
        data = maker.build(node)
        name = f"{node.line:03} • {node.name}"
        if node.name=="Arc":
            name += " • "+str(node.fields["turn"])
        obj = mesh(group,name,data,at)
        obj["ron"] = "assets/buildings/"+key+".ron"
        obj["ron_path"] = path
        obj["ron_line"] = node.line
        obj["at"] = node.fields["at"]
        if node.name=="Arc" and node.fields.get("steps"):
            obj["steps"] = node.fields["steps"]
        if node.name=="Flight" and node.fields.get("steps"):
            obj["steps"] = node.fields["steps"]
    for i,part in enumerate(doc["body"].args[0]):
        add(part,f"body[{i}]",V(position))
    return doc


grotto = build(collection("01 • Грот и каскад"),"grotto",(-18,1166,-104))
stairs = build(collection("02 • Пять маршей"),"long_stair",(98,1344,-169))
assert 1166+grotto["size"][1]==1344
assert -104+grotto["floor"][-1].fields["at"][2]==-169+stairs["floor"][0].fields["at"][2]
assert sum(n.fields.get("steps",0) for n in grotto["body"].args[0])==40
assert sum(n.fields.get("steps",0) for n in stairs["body"].args[0])==25
terrace = collection("03 • Верхняя терраса и спуск")
for name,data in Mason().terrace().items():
    mesh(terrace,name,data,(0,0,0))["source"] = "world/ramon/relief.rs"
samples = collection("04 • Образцы маршей")
build(samples,"stair",(940,690,0))
build(samples,"curve_stair",(1060,690,0))
bpy.data.libraries.write(str(out/"grotto.blend"),{root},compress=True)
print("OK",len(root.all_objects),flush=True)
with bpy.data.libraries.load(str(here/"scenes/Ramon.blend"),link=False) as (src,dst):
    dst.collections = ["05 • Фонтан с рыбой"]
scene.collection.children.link(dst.collections[0])
for obj in dst.collections[0].objects:
    obj.parent = None

scene.camera.data.clip_end = 4500
scene.cycles.use_denoising = True
scene.cycles.samples = 6
scene.view_settings.exposure = .7


def render(name,center,width,height,angle):
    center = V(center)
    r = Euler((radians(60),0,radians(angle)))
    scene.camera.rotation_euler = r
    scene.camera.location = center+r.to_matrix()@V((0,0,1700))
    camera.ortho_scale = width/sqrt(2)
    scene.render.resolution_x = 1120
    scene.render.resolution_y = round(1120*height/width)
    for ob in scene.objects:
        if ob.type=="LIGHT":
            offset = V((-210,340,460)) if ob.name=="Key" else V((310,-150,180))
            ob.location = center+offset
            ob.rotation_euler = (-offset).to_track_quat("-Z","Y").to_euler()
            ob.data.energy = 1050000 if ob.name=="Key" else 360000
            ob.data.size = 240
    scene.render.filepath = str(out/(name+".png"))
    bpy.ops.render.render(write_still=True)


render("cascade",(136,1250,-57),485,380,225)
render("stairs",(136,1390,-84),780,524,45)
render("terrace",(136,1230,-55),1100,730,45)
render("samples",(1045,745,22),410,270,45)
