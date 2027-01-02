"""Рендер построек сцены в кадрах игры. Идёт внутри Blender.

В фоне его запускает buildings.py. В открытом Blender: `render(задания, папка, масштаб)`.
Сцена пользователя не меняется: постройки стоят экземплярами коллекций во временной сцене.
"""
import sys
from math import radians, sqrt
from pathlib import Path
from typing import NamedTuple

import bpy
from mathutils import Euler, Matrix, Vector

# Насколько велик дворец: при нём подобран свет, остальным он уменьшается вместе с ними.
PALACE = 432


class Job(NamedTuple):
    name: str
    is_house: bool
    groups: str
    start: str
    shift: tuple
    base: tuple
    turn: tuple
    low: tuple
    size: tuple
    colors: str


def read(path):
    def numbers(text):
        return tuple(map(int, text.split()))
    jobs = []
    for line in Path(path).read_text(encoding="utf8").splitlines():
        name, house, groups, start, *places, colors = line.split("\t")
        jobs.append(Job(name, house == "1", groups, start, *map(numbers, places), colors))
    return jobs


def source(job):
    """Коллекции постройки и предмет в её углу."""
    if not job.is_house:
        groups = [bpy.data.collections[name] for name in job.groups.split("|")]
        # Скрытая для рендера коллекция не видна и экземпляром, а вложенные в неё видны.
        groups = [part for group in groups
                  for part in (group.children if group.hide_render else [group])]
        return groups, bpy.data.objects[job.start]
    floors, roof = job.start.split()
    for group in bpy.data.collections[job.groups].children:
        for ob in group.objects:
            if (ob.get("roof") == roof and ob.get("floors") == int(floors)
                    and tuple(ob["size"]) == job.base):
                return [group], ob
    raise ValueError(f"{job.name}: такого дома в сцене нет")


def placed(job, start):
    """Из места в сцене — туда, где постройка стоит в игре: угол в нуле, высота без сжатия."""
    corner = start.matrix_world
    if start.type != "EMPTY":
        # У отдельной вещи поворот — часть её вида: скамья со спины повёрнута к нам сама.
        corner = Matrix.Translation(corner.translation)
    corner = corner @ Matrix.Translation(job.shift)
    inner = Matrix()
    # У построек посёлка («turn») начало — угол участка, поворот уже внутри.
    if "turn" not in start:
        east, turn = job.turn
        middle = Matrix.Translation((job.base[0] / 2, job.base[1] / 2, 0))
        inner = middle @ Matrix.Rotation(radians(turn), 4, "Z") @ middle.inverted()
        if east:
            inner = inner @ Matrix.Translation((job.base[0], 0, 0)) @ Matrix.Rotation(radians(90), 4, "Z")
    return Matrix.Diagonal((1, 1, sqrt(2 / 3), 1)) @ inner @ corner.inverted()


def missing_bricks(group):
    """Стены, у которых кирпич есть только с тыла: сама стена, её лицевая кладка и середина.

    Так собрал посёлок прежний town.py: обе кладки легли на тыл одна в другую. Вторая половина
    граней, повёрнутая на пол-оборота, и есть та, что должна быть спереди.
    """
    for ob in group.objects:
        if ob.type != "MESH":
            continue
        mesh = ob.data
        names = [mat.name for mat in mesh.materials]
        core = {i for i, name in enumerate(names) if "Раствор" in name}
        bricks = {i for i, name in enumerate(names) if "Кирпич" in name}
        if not core or not bricks:
            continue
        inside = [mesh.vertices[v].co for face in mesh.polygons if face.material_index in core
                  for v in face.vertices]
        low, high = (Vector([pick(co[i] for co in inside) for i in (0, 1)]) for pick in (min, max))
        outer = [face.center.y for face in mesh.polygons if face.material_index in bricks]
        front, back = sum(y < low.y + .3 for y in outer), sum(y > high.y - .3 for y in outer)
        if front * 10 < back:
            laid = [tuple(face.vertices) for face in mesh.polygons if face.material_index not in core]
            tones = [face.material_index for face in mesh.polygons if face.material_index not in core]
            half = len(laid) // 2
            bare = bpy.data.meshes.new("Кладка • игра")
            bare.from_pydata([tuple(v.co) for v in mesh.vertices], [], laid[:half])
            for mat in mesh.materials:
                bare.materials.append(mat)
            bare.polygons.foreach_set("material_index", tones[:half])
            yield ob, bare, ((low + high) / 2).to_3d()


def render(jobs, folder, scale, threads=0):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    scene = bpy.data.scenes.new("Постройки • игра")
    made = []

    def put(name, data):
        ob = bpy.data.objects.new(name, data)
        scene.collection.objects.link(ob)
        made.append(ob)
        return ob

    camera = bpy.data.cameras.new("Постройки • игра")
    world = bpy.data.worlds.new("Постройки • игра")
    lights = []
    try:
        scene.render.engine = "CYCLES"
        scene.cycles.samples = 12
        scene.cycles.use_denoising = True
        scene.cycles.seed = 0
        scene.render.film_transparent = True
        scene.render.image_settings.file_format = "PNG"
        scene.render.image_settings.color_mode = "RGBA"
        scene.render.resolution_percentage = 100
        if threads:
            scene.render.threads_mode = "FIXED"
            scene.render.threads = threads
        scene.view_settings.view_transform = "Standard"
        scene.view_settings.exposure = .85
        scene.world = world
        world.color = (.48, .52, .62)
        camera.type = "ORTHO"
        camera.clip_end = 4000
        scene.camera = put("Камера • игра", camera)
        rotation = Euler((radians(60), 0, radians(45)))
        scene.camera.rotation_euler = rotation
        for name in ("Солнце", "Небо"):
            light = bpy.data.lights.new(name + " • игра", "AREA")
            lights.append((put(light.name, light), light))
        for job in jobs:
            groups, start = source(job)
            matrix = placed(job, start)
            models = []
            for group in groups:
                ob = put("Постройка • игра", None)
                ob.instance_type = "COLLECTION"
                ob.instance_collection = group
                # Сама коллекция могла быть сдвинута как образец.
                ob.matrix_world = matrix @ Matrix.Translation(group.instance_offset)
                models.append(ob)
                for wall, bare, middle in missing_bricks(group):
                    ob = put(bare.name, bare)
                    there = Matrix.Translation(middle)
                    ob.matrix_world = (matrix @ wall.matrix_world @ there
                                       @ Matrix.Rotation(radians(180), 4, "Z") @ there.inverted())
                    models.append(ob)
            (left, bottom), (width, height) = job.low, job.size
            camera.ortho_scale = max(width, height) / sqrt(2)
            scene.render.resolution_x, scene.render.resolution_y = width * scale, height * scale
            scene.camera.location = rotation.to_matrix() @ Vector(
                ((left + width / 2) / sqrt(2), (bottom + height / 2) / sqrt(2), 2000))
            # Самая мелкая вещь светится так же, как дворец: размер света идёт за размером кадра.
            size = 3.1 * max(width, height) / 608
            center = Vector((job.base[0] / 2, job.base[1] / 2, 105 * size / 3.1))
            for (ob, light), at, power in zip(
                    lights, [(-80, -130, 180), (145, 60, 80)], [210000, 54000]):
                light.energy, light.size = power * size**2, 85 * size
                ob.location = center + Vector(at) * size
                ob.rotation_euler = (center - ob.location).to_track_quat("-Z", "Y").to_euler()
            scene.render.filepath = str(folder / f"{job.name}.png")
            bpy.ops.render.render(scene=scene.name, write_still=True)
            for ob in models:
                made.remove(ob)
                mesh = ob.data
                bpy.data.objects.remove(ob)
                if mesh:
                    bpy.data.meshes.remove(mesh)
            print("OK", job.name, flush=True)
    finally:
        for ob in made:
            bpy.data.objects.remove(ob)
        for _, light in lights:
            bpy.data.lights.remove(light)
        bpy.data.cameras.remove(camera)
        bpy.data.scenes.remove(scene)
        bpy.data.worlds.remove(world)


if __name__ == "__main__" and "--" in sys.argv:
    source_file, folder, scale, threads, *names = sys.argv[sys.argv.index("--") + 1:]
    render([job for job in read(source_file) if job.name in names], folder, int(scale), int(threads))
