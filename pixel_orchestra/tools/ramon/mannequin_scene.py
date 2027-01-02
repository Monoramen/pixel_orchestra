"""Ставит манекен из mannequin.py в сцену «Ramon • Манекен» файла Ramon.blend.

Внутри Blender: `import mannequin_scene; mannequin_scene.place()`. Повторный вызов заменяет только манекен.
Движения — действия «Манекен • …», каждое ещё и на своей дорожке NLA. Файл скрипт не сохраняет.
"""
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix

sys.path.insert(0, str(Path(__file__).resolve().parent))
import heroine_scene
from mannequin import BONES, CLIPS, COLORS, FPS, Mannequin, fit

SCENE, LABEL, RIG = "Ramon • Манекен", "00 • Манекен", "Манекен • Скелет"
BONE = "mixamorig:"
START = "Шаг"
OUTLINE = .13


def ink():
    """Контур пластин: вывернутая оболочка, видна только камере и только за телом."""
    mat = bpy.data.materials.get("Манекен • Контур")
    if mat:
        return mat
    mat = bpy.data.materials.new("Манекен • Контур")
    mat.use_nodes = True
    mat.use_backface_culling = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    out, pick, clear_, dark, shape, ray, both, back = (nodes.new("ShaderNode" + kind) for kind in (
        "OutputMaterial", "MixShader", "BsdfTransparent", "Emission", "NewGeometry", "LightPath", "Math", "Math"))
    dark.inputs["Color"].default_value = (.004, .003, .018, 1)
    back.operation, both.operation = "SUBTRACT", "MULTIPLY"
    back.inputs[0].default_value = 1
    links.new(shape.outputs["Backfacing"], back.inputs[1])
    links.new(back.outputs[0], both.inputs[0])
    links.new(ray.outputs["Is Camera Ray"], both.inputs[1])
    links.new(both.outputs[0], pick.inputs[0])
    links.new(clear_.outputs[0], pick.inputs[1])
    links.new(dark.outputs[0], pick.inputs[2])
    links.new(pick.outputs[0], out.inputs["Surface"])
    mat.diffuse_color = (.004, .003, .018, 1)
    return mat


def clear(label):
    group = bpy.data.collections.get(label)
    for obj in list(group.objects) if group else []:
        data = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        (bpy.data.meshes if isinstance(data, bpy.types.Mesh) else bpy.data.armatures).remove(data)


def armature(group, bones, name=RIG):
    data = bpy.data.armatures.new(name)
    rig = bpy.data.objects.new(name, data)
    group.objects.link(rig)
    for obj in bpy.context.selected_objects:
        obj.select_set(False)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    for name, (parent, head, tail) in bones.items():
        bone = data.edit_bones.new(BONE + name)
        bone.head, bone.tail = head, tail
        if parent:
            bone.parent = data.edit_bones[BONE + parent]
            bone.use_connect = (bone.head - bone.parent.tail).length < 1e-4
    bpy.ops.object.mode_set(mode="OBJECT")
    data.display_type = "STICK"
    rig.show_in_front = True
    for bone in rig.pose.bones:
        bone.rotation_mode = "QUATERNION"
    return rig


def body(group, rig, parts, label="Манекен • Тело", colors_of=COLORS, prefix="Манекен • ", outline=OUTLINE,
         paint=heroine_scene.material, own=None):
    """Сетка на скелете. Одежда собирается так же, как тело, контур ей не нужен."""
    vertices, faces, colors, weights = [], [], [], {}
    for part, weight in parts:
        first = len(vertices)
        for i, p in enumerate(part.vertices):
            shares = weight(p)
            vertices.append(fit(p, shares, own))
            for bone, value in shares.items():
                if value > 0:
                    weights.setdefault(bone, []).append((first + i, value))
        faces += [[first + i for i in face] for face in part.faces]
        colors += part.colors
    mesh = bpy.data.meshes.new(label)
    mesh.from_pydata(vertices, [], faces)
    keys = list(dict.fromkeys(colors))
    for key in keys:
        mesh.materials.append(paint(key, colors_of, prefix))
    mesh.polygons.foreach_set("material_index", [keys.index(c) for c in colors])
    mesh.polygons.foreach_set("use_smooth", [True] * len(faces))
    if mesh.validate():
        raise ValueError(mesh.name)
    edit = bmesh.new()
    edit.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(edit, faces=edit.faces)
    edit.to_mesh(mesh)
    edit.free()
    obj = bpy.data.objects.new(mesh.name, mesh)
    group.objects.link(obj)
    for bone, points in weights.items():
        vertex_group = obj.vertex_groups.new(name=BONE + bone)
        for index, value in points:
            vertex_group.add([index], value, "REPLACE")
    obj.parent = rig
    obj.modifiers.new("Скелет", "ARMATURE").object = rig
    if not outline:
        return obj
    mesh.materials.append(ink())
    shell = obj.modifiers.new("Контур", "SOLIDIFY")
    shell.thickness, shell.offset = outline, 1
    shell.use_flip_normals, shell.use_rim = True, False
    shell.material_offset = len(keys)
    return obj


def record(rig, clip):
    move, length, loops = CLIPS[clip]
    action = bpy.data.actions.new(f"Манекен • {clip}")
    action.use_fake_user = True
    rig.animation_data_create().action = action
    rest = {b.name: b.bone.matrix_local.to_quaternion() for b in rig.pose.bones}
    last = {}
    for frame in range(length + 1):
        pose, offset = move(frame / length)
        for bone in rig.pose.bones:
            turned = pose.get(bone.name.removeprefix(BONE))
            base = rest[bone.name]
            spin = base.inverted() @ turned @ base if turned else base.inverted() @ base
            if bone.name in last:
                spin.make_compatible(last[bone.name])
            last[bone.name] = bone.rotation_quaternion = spin
            bone.keyframe_insert("rotation_quaternion", frame=frame + 1)
        hips = rig.pose.bones[BONE + "Hips"]
        hips.location = rest[hips.name].inverted() @ offset
        hips.keyframe_insert("location", frame=frame + 1)
    action.use_frame_range = True
    action.frame_start, action.frame_end = 1, length + 1
    action.use_cyclic = loops
    return action


def tracks(rig):
    """Кладёт каждое движение на свою выключенную дорожку NLA. Скелеты с теми же костями делят движения."""
    rig.animation_data_create().action = None
    for clip in CLIPS:
        track = rig.animation_data.nla_tracks.new()
        track.name = clip
        track.strips.new(clip, 1, bpy.data.actions[f"Манекен • {clip}"])
        track.mute = True
    for bone in rig.pose.bones:
        bone.matrix_basis = Matrix()


def play(rig, clip):
    """Включает движение и подгоняет под него границы проигрывания."""
    action = bpy.data.actions[f"Манекен • {clip}"]
    rig.animation_data.action = action
    rig.animation_data.action_slot = action.slots[0]
    for scene in rig.users_scene:
        scene.frame_start, scene.frame_end = 1, CLIPS[clip][1] + (not CLIPS[clip][2])
        scene.frame_set(1)


def place():
    """Открывает сцену манекена в текущем окне и собирает его там."""
    scene = heroine_scene.stage(SCENE)
    if bpy.context.window:
        bpy.context.window.scene = scene
    clear(LABEL)
    for clip in CLIPS:
        old = bpy.data.actions.get(f"Манекен • {clip}")
        if old:
            bpy.data.actions.remove(old)
    group = heroine_scene.collection(scene.collection, LABEL)
    scene.cycles.transparent_max_bounces = 32
    scene.render.fps = FPS
    rig = armature(group, BONES)
    body(group, rig, Mannequin().build())
    for clip in CLIPS:
        record(rig, clip)
    tracks(rig)
    play(rig, START)
    return rig
