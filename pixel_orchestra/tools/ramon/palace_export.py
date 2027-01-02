"""Кадр из сохранённой модели. Запуск из корня крейта: python tools/ramon/palace_export.py."""
import os
import shutil
import subprocess
import sys
from math import radians, sqrt
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SCENE = HERE / "scenes/Ramon.blend"
RAW = ROOT / "target/ramon-pilot/palace/raw.png"
OUTPUT = ROOT / "assets/buildings/palace.png"
# Границы в точках экрана относительно юго-западного угла дворца.
LEFT, BOTTOM, WIDTH, HEIGHT = -16, -240, 640, 544
SCALE = 4


def render():
    import bpy
    from mathutils import Euler, Vector

    scene = bpy.context.scene
    group = bpy.data.collections["Ramon • Дворец"]
    for child in scene.collection.children:
        child.hide_render = child != group
    base = group.objects["Дворец • начало плана"]
    base.location = (0, 0, 0)
    # В игре высота проецируется без сжатия, а план — с коэффициентом 1/2.
    base.scale.z = sqrt(2/3)
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 12
    scene.cycles.use_denoising = True
    scene.cycles.seed = 0
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.resolution_percentage = 100
    scene.render.resolution_x = WIDTH*SCALE
    scene.render.resolution_y = HEIGHT*SCALE
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.exposure = .85
    scene.world.color = (.48,.52,.62)
    camera = bpy.data.cameras.new("Дворец • игра")
    camera.type = "ORTHO"
    camera.clip_end = 2400
    camera.ortho_scale = WIDTH / sqrt(2)
    scene.camera = bpy.data.objects.new(camera.name,camera)
    scene.collection.objects.link(scene.camera)
    rotation = Euler(tuple(map(radians,(60,0,45))))
    scene.camera.rotation_euler = rotation
    scene.camera.location = rotation.to_matrix() @ Vector(
        ((LEFT+WIDTH/2)/sqrt(2),(BOTTOM+HEIGHT/2)/sqrt(2),1000))
    for name, position, power in [("Солнце",(-80,-130,180),210000),("Свет",(145,60,80),54000)]:
        light = bpy.data.lights.new(name,"AREA")
        light.energy = power*3.1**2
        light.size = 85*3.1
        obj = bpy.data.objects.new(name,light)
        scene.collection.objects.link(obj)
        obj.location = Vector(position)*3.1 + Vector((205,82,105))
        obj.rotation_euler = (Vector((205,82,105))-obj.location).to_track_quat("-Z","Y").to_euler()
    scene.render.filepath = str(RAW)
    bpy.ops.render.render(write_still=True)


def convert():
    import numpy as np
    from PIL import Image, ImageFilter
    from plants import nearest, palette

    with Image.open(RAW) as raw:
        frame = raw.convert("RGBa").resize((WIDTH,HEIGHT),Image.Resampling.BOX).convert("RGBA")
    x0,y0,x1,y1 = frame.getbbox()
    if min(x0,y0,WIDTH-x1,HEIGHT-y1) < 1:
        raise ValueError("Дворец обрезан")
    mask = np.asarray(frame.getchannel("A")) >= 128
    rgb = np.asarray(frame.convert("RGB").filter(ImageFilter.UnsharpMask(1,70,2)))
    # Группы цветов соответствуют кирпичу, каменной отделке, кровле и стеклу.
    colors = palette("kzБГДЖИЙЛПФЦёЫЬЪЁ()^~!@<JLMU0TVWXbBtS")
    out = np.zeros((HEIGHT,WIDTH,4),np.uint8)
    out[mask,:3] = nearest(rgb[mask],colors,len(colors),1.12,1.55)
    out[mask,3] = 255
    Image.fromarray(out).save(OUTPUT,optimize=True)


if __name__ == "__main__":
    if "--" in sys.argv:
        render()
    else:
        RAW.parent.mkdir(parents=True,exist_ok=True)
        blender = os.environ.get("BLENDER") or shutil.which("blender") or (
            r"C:\Program Files\Blender Foundation\Blender 5.0\blender.exe"
        )
        subprocess.run([blender,"-b","--factory-startup",SCENE,"--python-exit-code","1",
                        "-P",__file__,"--"],check=True)
        convert()
