"""Снимает кадры странника и музыканта для игры: листы assets/heroes/street*.png и bard*.png.

Запуск: blender -b --factory-startup -P tools/ramon/hero_frames.py -- street
Вместо street бывает bard, дальше можно назвать номера рядов: тогда лист пробный и ложится во временную папку.
Герой собирается заново из своей модели, развёртки и moves.json, Ramon.blend не нужен. В колонках листа восемь сторон,
как `View::ALL` в игре, в рядах кадры движений, порядок рядов — `ROWS` в src/art/modelled.rs.
"""
import sys
import tempfile
from math import cos, pi, radians, sin
from pathlib import Path

import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector as V

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bard_moves
import heroine_scene
import lowpoly_scene
import mannequin_scene
from mannequin import BONES, CLIPS, turn

OUT = Path(__file__).resolve().parents[2] / "assets" / "heroes"
# Кадр больше, чем у остальных героев: странник выше их, ростом с обычную дверь.
VIEWS, SIZE = 8, 72
# Рост выпрямленного героя в точках и ряд под подошвами: он на 16 точек ниже середины, как у всех.
TALL, FLOOR = 40, 52
# Насколько сверху смотрит камера, в градусах.
PITCH = 34
# Сколько точек снимка приходится на точку обычного листа.
DENSE = 6
# Доли прыжка из пака: толчок, взлёт, верх, полёт вниз. Приземления в паке нет, его роль играет толчок.
JUMP = (7.5 / 13, 10.3 / 13, 11.3 / 13, 1, 7 / 13)
# Доли новых движений: приседая, герой замирает на последней; упав, он встаёт теми же кадрами назад.
CROUCH = (.08, .16, .23, .3)
REACH = tuple((k + .5) / 8 for k in range(8))
FALL = (.08, .2, .32, .44, .56, .68, .84, 1)
# Поворот топора: в конце удара и на верху замаха, как `STRUCK` и `RAISED` в игре.
STRUCK, RAISED = -.15, 2.0
WOOD, STEEL = 0x8a5a34, 0xd5dbe2
# На сколько градусов герой поднимает голову: камера смотрит сверху, и лицо прятали бы капюшон и поля шляпы.
CHIN = {"street": 16, "bard": 26}
# Краски игры: цвет на развёртке, цвет в кадре и насколько он важнее своей площади.
# Балахон и штаны здесь светлее и дальше друг от друга, иначе в точках они слились бы.
STREET = [
    (0x14141c, 0x1e1b27, 1), (0x1c1c26, 0x2b2836, 1), (0x26252f, 0x2b2836, 1), (0x33323f, 0x3e3a4b, 1),
    (0x3c3a46, 0x4a4657, 1), (0x4a4953, 0x5a5669, 1), (0x5a5862, 0x6b677a, 1),
    (0x0a090e, 0x140e14, .6), (0xdbd2c6, 0xefe6d6, 1.4), (0x9a9088, 0xb3a89e, 1.1), (0xb52a35, 0xc23440, 1.3), (0xc4601c, 0xd8741f, 2),
    (0xf7cfb4, 0xf9d0ae, 1.5), (0xe8bea2, 0xf0bd94, 1.5), (0xcaa08b, 0xdca27c, 1.3), (0xb97a58, 0xc0805c, 1.3), (0x7c4a38, 0x86503c, 1.2), (0x3c2621, 0x4a2e27, 1.3),
    (WOOD, WOOD, 1), (STEEL, STEEL, 1),
]
BARD = [
    # Плащ, накидка и шляпа.
    (0x141a20, 0x1a2a36, 1), (0x1b2a30, 0x22414d, 1), (0x273438, 0x22414d, 1), (0x243f46, 0x2d5b66, 1), (0x39474c, 0x2d5b66, 1), (0x45646a, 0x46808a, 1.2),
    # Камзол и подкладка.
    (0x4a1a1c, 0x5c1f2b, 1.5), (0x6e2628, 0x8f2f38, 1.8), (0x8a3a34, 0xa83c40, 1.8),
    # Штаны, ремни, сапоги.
    (0x271612, 0x33211f, 1), (0x402d27, 0x46322d, 1), (0x593f33, 0x5c4238, 1), (0x5d2c1b, 0x6b3a26, 1), (0x793b24, 0x8a4d30, 1), (0x77503c, 0x8a4d30, 1),
    # Шарф, перо, лютня.
    (0x995428, 0xc0662a, 1.3), (0xba6f36, 0xe08934, 1.5), (0xd38e4f, 0xe9a24c, 1.3), (0xa87d5b, 0xb77c46, 1),
    # Рубаха и кожа.
    (0x8d8480, 0xa89a8c, 1), (0xbfb3aa, 0xdccfbb, 1.3), (0xfaf1ea, 0xf3eadb, 1.3), (0xbb9879, 0xcf9a74, 1.2), (0xecc7a7, 0xf9d0ae, 1.4),
    (0x110e10, 0x140e14, .7), (WOOD, 0x8a4d30, 1), (STEEL, STEEL, 1),
]
INKS = {"street": STREET, "bard": BARD}


def strike(clip, count, forward_foot):
    """Доля круга, на которой левая нога дальше всего впереди: с неё начинается шаг в игре."""
    return max(range(count), key=forward_foot) / count


class Studio:
    def __init__(self, hero):
        if hero == "bard":
            CLIPS.update(bard_moves.MOVES)
        mannequin_scene.place()
        self.rig = lowpoly_scene.place(hero)
        self.hero, self.chin = hero, CHIN[hero]
        self.scene = self.rig.users_scene[0]
        self.things = [o for o in self.scene.objects if o.type == "MESH"]
        self.unit = TALL / 27.9 / cos(radians(PITCH))
        self.axe = self.make_axe()
        self.goals = {}
        for name in ("Left", "Right"):
            goal = bpy.data.objects.new(f"Кисть {name}", None)
            self.scene.collection.objects.link(goal)
            hold = self.rig.pose.bones[f"mixamorig:{name}ForeArm"].constraints.new("IK")
            hold.target, hold.chain_count, hold.influence = goal, 2, 0
            self.goals[name] = goal, hold
        for obj in self.things:
            obj.hide_render = True
        camera, render = self.scene.camera, self.scene.render
        camera.rotation_euler = Euler((radians(90 - PITCH), 0, 0))
        self.view = camera.rotation_euler.to_matrix()
        # Единиц в одной точке обычного листа.
        self.dot = 27.9 * cos(radians(PITCH)) / TALL
        camera.data.ortho_scale = SIZE * VIEWS * self.dot
        camera.data.clip_end = 3000
        middle = FLOOR - SIZE / 2
        camera.location = self.view @ V((0, middle * self.dot, 800))
        render.resolution_x, render.resolution_y = SIZE * VIEWS * DENSE, SIZE * DENSE
        render.resolution_percentage = 100
        render.film_transparent = True
        render.image_settings.file_format, render.image_settings.color_mode = "PNG", "RGBA"
        render.threads_mode, render.threads = "FIXED", 5
        self.scene.view_settings.view_transform, self.scene.view_settings.look = "Standard", "None"
        self.scene.view_settings.exposure, self.scene.view_settings.gamma = 0, 1
        cycles = self.scene.cycles
        cycles.samples, cycles.use_denoising, cycles.pixel_filter_type = 1, False, "BOX"
        cycles.filter_width, cycles.max_bounces = .01, 1

    def make_axe(self):
        """Топор: топорище вдоль +X, лезвие смотрит в −Z, кисть держит его в начале координат."""
        from heroine import Mesh
        mesh = Mesh()
        mesh.tube([V((-1.6, 0, 0)), V((3, 0, 0)), V((8.6, 0, 0))], [.42, .4, .42], WOOD, 8, 8)
        for z in (0,):
            head = [(6.9, 1.0, .5), (6.6, -.4, .5), (6.0, -2.0, .3), (5.5, -3.2, .06)]
            tail = [(8.6, 1.0), (8.7, -.4), (9.2, -2.0), (9.5, -3.2)]
            rows = [[V((a, t, z)), V((b, t, z)), V((b, -t, z)), V((a, -t, z))] for (a, z, t), (b, _) in zip(head, tail)]
            mesh.rings(rows, STEEL)
        data = bpy.data.meshes.new("Топор")
        data.from_pydata(mesh.vertices, [], mesh.faces)
        keys = [WOOD, STEEL]
        for key in keys:
            data.materials.append(plain(key))
        data.polygons.foreach_set("material_index", [keys.index(c) for c in mesh.colors])
        import bmesh
        edit = bmesh.new()
        edit.from_mesh(data)
        bmesh.ops.recalc_face_normals(edit, faces=edit.faces)
        edit.to_mesh(data)
        edit.free()
        return data

    def still(self, clip, part):
        """Ставит скелет в позу доли движения и отдаёт готовые сетки."""
        length = CLIPS[clip][1]
        mannequin_scene.play(self.rig, clip)
        at = part * length
        self.scene.frame_set(1 + int(at), subframe=at - int(at))
        head = self.rig.pose.bones["mixamorig:Head"]
        base = head.bone.matrix_local.to_quaternion()
        head.rotation_quaternion = base.inverted() @ turn(-self.chin) @ base @ head.rotation_quaternion

    def meshes(self, has_lute=False):
        """Сетки в нынешней позе. `has_lute` — лютня не за спиной, а в руках."""
        graph = bpy.context.evaluated_depsgraph_get()
        out = []
        for thing in self.things:
            if has_lute and thing.name.endswith("Лютня"):
                mesh = thing.data.copy()
                chest = self.rig.pose.bones["mixamorig:Spine2"]
                mesh.transform(chest.matrix @ chest.bone.matrix_local.inverted() @ bard_moves.front())
            else:
                mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(graph), depsgraph=graph)
            out.append(mesh)
        return out

    def lying(self):
        """Упавший герой остаётся на своём месте: в паке он падает назад и из кадра ушёл бы."""
        parts = self.meshes()
        spots = [v.co for mesh in parts for v in mesh.vertices]
        middle = V([(min(p[i] for p in spots) + max(p[i] for p in spots)) / 2 for i in (0, 1)] + [0])
        for mesh in parts:
            mesh.transform(Matrix.Translation(-middle))
        return parts

    def chopping(self, up, side):
        """Поза с топором. `up` — от удара (0) до замаха (1), `None` — топор опущен. `side`: +1 — ведёт левая рука."""
        self.still("Покой", 0)
        angle = 1.1 if up is None else STRUCK + (RAISED - STRUCK) * up
        ahead, out = V((0, -1, 0)), V((side, 0, 0))
        aloft = (out + V((0, 0, 1))).normalized()
        way = ahead * cos(angle) + aloft * sin(angle)
        edge = ahead * sin(angle) - aloft * cos(angle)
        lean = 8 if up is None else 26 - 34 * up
        twist = 0 if up is None else (20 - 50 * up) * side
        for bone, share in (("Spine", .35), ("Spine1", .35), ("Spine2", .3)):
            self.bend(bone, turn(lean * share, 0, -twist * share))
        bpy.context.view_layer.update()
        chest = self.rig.pose.bones["mixamorig:Spine2"].head.copy()
        low, high = V((5.4, .2, -1.2)), V((1.6, 2.6, .6))
        place = V((2.6, 3.6, -5.2)) if up is None else low.lerp(high, up)
        held = chest + ahead * place.x + out * place.y + V((0, 0, place.z))
        lead, other = ("Left", "Right") if side > 0 else ("Right", "Left")
        self.goals[lead][0].location = held
        self.goals[other][0].location = held + way * 2.6
        self.goals[lead][1].influence = 1
        self.goals[other][1].influence = 0 if up is None else 1
        bpy.context.view_layer.update()
        # Ось лезвия в модели — минус Z, топорища — плюс X.
        turned = Matrix((way, edge.cross(way) * -1, -edge)).transposed()
        if turned.determinant() < 0:
            turned.col[1] = -turned.col[1]
        hand = self.rig.pose.bones[f"mixamorig:{lead}Hand"]
        grip = hand.head.lerp(hand.tail, .7)
        figure = self.meshes()
        axe = self.axe.copy()
        axe.transform(Matrix.Translation(grip) @ turned.to_4x4() @ Matrix.Scale(.85, 4))
        for _, hold in self.goals.values():
            hold.influence = 0
        return figure + [axe]

    def bend(self, bone, spin):
        pose = self.rig.pose.bones["mixamorig:" + bone]
        base = pose.bone.matrix_local.to_quaternion()
        pose.rotation_quaternion = base.inverted() @ spin @ base

    def shoot(self, sides, down=False):
        """Снимок ряда. `sides` — сетки для каждой стороны; `down` опускает героя ногами на землю."""
        made = []
        tilt, sink = radians(PITCH), 0
        if down:
            # В прыжке под ногами есть запас: поднятые руки не должны уходить за верхний край.
            tops, ends = [], []
            for view, parts in enumerate(sides):
                low = min(v.co.z for mesh in parts for v in mesh.vertices)
                spin = Matrix.Rotation(view * pi / 4, 3, "Z")
                rows = [(v.co.z - low) * cos(tilt) + (spin @ v.co).y * sin(tilt) for mesh in parts for v in mesh.vertices]
                tops.append(max(rows) / self.dot)
                ends.append(min(rows) / self.dot)
            sink = max(0, max(tops) - (FLOOR - 2.5))
            spare = SIZE - FLOOR - 2.5 + min(ends)
            if sink > spare:
                print("INFO прыжок выше кадра на", round(sink - spare, 1))
            sink *= self.dot / cos(tilt)
        for view, parts in enumerate(sides):
            low = min(v.co.z for mesh in parts for v in mesh.vertices) if down else 0
            for mesh in parts:
                obj = bpy.data.objects.new("кадр", mesh)
                self.scene.collection.objects.link(obj)
                obj.rotation_euler.z = view * pi / 4
                obj.location = V(((view - (VIEWS - 1) / 2) * SIZE * self.dot, 0, -low - sink))
                made.append(obj)
        path = Path(tempfile.gettempdir()) / f"{self.hero}_row.png"
        self.scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True, scene=self.scene.name)
        image = bpy.data.images.load(str(path))
        dots = np.empty(len(image.pixels), np.float32)
        image.pixels.foreach_get(dots)
        bpy.data.images.remove(image)
        for mesh in {obj.data for obj in made}:
            bpy.data.meshes.remove(mesh)
        return np.rint(dots.reshape(SIZE * DENSE, SIZE * VIEWS * DENSE, 4)[::-1] * 255).astype(int)


def plain(code):
    """Ровная заливка одним цветом."""
    mat = bpy.data.materials.new(f"{code:06x}")
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    nodes.clear()
    out, glow = nodes.new("ShaderNodeOutputMaterial"), nodes.new("ShaderNodeEmission")
    glow.inputs["Color"].default_value = (*(heroine_scene.linear(code >> shift & 255) for shift in (16, 8, 0)), 1)
    mat.node_tree.links.new(glow.outputs[0], out.inputs["Surface"])
    return mat


def inks(hero):
    split = lambda code: [code >> 16, code >> 8 & 255, code & 255]
    table = [*INKS[hero], (0x0d0a25, 0x140e14, .6)]
    return np.array([split(a) for a, _, _ in table]), np.array([split(b) for _, b, _ in table]), np.array([w for *_, w in table])


def pixels(shot, detail, hero):
    """Точки листа: в каждой побеждает цвет, которого в ней больше, вокруг — контур в точку."""
    cell = DENSE // detail
    seen, goal, weight = inks(hero)
    height, width = shot.shape[0] // cell, shot.shape[1] // cell
    solid = shot[..., 3] > 127
    near = np.zeros(shot.shape[:2], int)
    near[solid] = ((shot[solid][:, None, :3] - seen) ** 2).sum(2).argmin(1)
    votes = np.zeros((height, width, len(seen)))
    ys, xs = np.nonzero(solid)
    np.add.at(votes, (ys // cell, xs // cell, near[ys, xs]), weight[near[ys, xs]])
    # Цвета, которые сливаются в один, голосуют вместе.
    codes = goal @ [65536, 256, 1]
    kinds, place = np.unique(codes, return_inverse=True)
    merged = np.zeros((height, width, len(kinds)))
    for index, kind in enumerate(place.ravel()):
        merged[..., kind] += votes[..., index]
    full = solid.reshape(height, cell, width, cell).mean((1, 3)) >= .42
    out = np.zeros((height, width, 4), np.uint8)
    code = kinds[merged.argmax(2)]
    out[..., 0], out[..., 1], out[..., 2] = code >> 16, code >> 8 & 255, code & 255
    out[~full] = 0
    out[full, 3] = 255
    side = np.zeros_like(full)
    wide = SIZE * detail
    for view in range(VIEWS):
        part = full[:, view * wide:(view + 1) * wide]
        edge = np.zeros_like(part)
        edge[1:] |= part[:-1]
        edge[:-1] |= part[1:]
        edge[:, 1:] |= part[:, :-1]
        edge[:, :-1] |= part[:, 1:]
        side[:, view * wide:(view + 1) * wide] = edge & ~part
    out[side] = (0x14, 0x0e, 0x14, 255)
    return out


def save(sheet, name):
    height, width = sheet.shape[:2]
    image = bpy.data.images.new(name, width, height, alpha=True)
    image.alpha_mode = "STRAIGHT"
    image.pixels.foreach_set((sheet[::-1].astype(np.float32) / 255).ravel())
    OUT.mkdir(exist_ok=True)
    image.filepath_raw, image.file_format = str(OUT / name), "PNG"
    image.save()


def main(hero, only=None):
    studio = Studio(hero)

    def foot(clip, count):
        def ahead(k):
            studio.still(clip, k / count)
            bones = studio.rig.pose.bones
            return bones["mixamorig:RightFoot"].head.y - bones["mixamorig:LeftFoot"].head.y
        return ahead
    shots = [("Покой", k / 8, False) for k in range(8)]
    for clip, count in (("Шаг", 16), ("Бег", 10)):
        first = strike(clip, count, foot(clip, count))
        shots += [(clip, (k / count + first) % 1, False) for k in range(count)]
    shots += [("Прыжок", part, True) for part in JUMP]
    shots += [("Топор", up, False) for up in (0, .25, .5, .75, 1, None)]
    shots += [("Приседание", part, False) for part in CROUCH]
    shots += [("Взаимодействие", part, False) for part in REACH]
    shots += [("Падение", part, False) for part in FALL]
    if hero == "bard":
        beats = bard_moves.DRAW + bard_moves.STRUM
        shots += [("Игра", k / beats, False) for k in range(beats)]
        shots += [("Слух", k / 6, False) for k in range(6)]
        shots += [("Радость", k / 8, False) for k in range(8)]
    rows = []
    for index, (clip, part, down) in enumerate(shots):
        if only and index not in only:
            continue
        if clip == "Топор":
            # Бьёт с плеча, дальнего от зрителя.
            left, right = studio.chopping(part, 1), studio.chopping(part, -1)
            sides = [left if view in (1, 2, 3) else right for view in range(VIEWS)]
        else:
            studio.still(clip, part)
            if clip == "Падение":
                parts = studio.lying()
            else:
                # Первые два кадра руки ещё тянутся к лютне.
                parts = studio.meshes(clip == "Игра" and round(part * beats) >= 2)
            sides = [parts] * VIEWS
        rows.append(studio.shoot(sides, down))
    return rows


if __name__ == "__main__":
    hero, *args = sys.argv[sys.argv.index("--") + 1:]
    rows = main(hero, {int(a) for a in args})
    if args:
        OUT = Path(tempfile.gettempdir())
    for name, detail in ((f"{hero}.png", 1), (f"{hero}_painted.png", 2)):
        save(np.concatenate([pixels(row, detail, hero) for row in rows]), ("try_" if args else "") + name)
    print("INFO", len(rows), OUT)
