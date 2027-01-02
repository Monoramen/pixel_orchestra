"""Картинки построек из сцены Blender. Запускает его тест `export_ramon_buildings`.

python buildings.py сцена масштаб — рендер в фоне и перевод в точки;
python buildings.py — только перевод готового рендера из `target/ramon-buildings/raw`.
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

from plants import oklab, palette

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = ROOT / "target/ramon-buildings"
RAW = WORK / "raw"
OUTPUT = ROOT / "assets/buildings/looks"
WORKERS, THREADS = 3, 4
# Прозрачная точка палитры.
EMPTY = "."
# Контраст, важность оттенка против светлоты и во сколько раз ближе кажутся цвета своего ряда.
CONTRAST, HUE, OWN = 1.12, 1.55, .3


def read():
    for line in (WORK / "jobs.tsv").read_text(encoding="utf8").splitlines():
        cells = line.split("\t")
        yield cells[0], tuple(map(int, cells[8].split())), cells[9]


def render(scene, scale):
    blender = os.environ.get("BLENDER") or shutil.which("blender") or (
        r"C:\Program Files\Blender Foundation\Blender 5.0\blender.exe"
    )
    # Сначала большие: так процессы закончат почти вместе.
    names = [name for name, (w, h), _ in sorted(read(), key=lambda job: -job[1][0] * job[1][1])]
    RAW.mkdir(parents=True, exist_ok=True)
    running = []
    for index in range(WORKERS):
        with open(WORK / f"blender-{index}.log", "w", encoding="utf8") as log:
            running.append(subprocess.Popen(
                [blender, "-b", "--factory-startup", scene, "--python-exit-code", "1",
                 "-P", HERE / "building_looks.py", "--", WORK / "jobs.tsv", RAW, scale,
                 str(THREADS), *names[index::WORKERS]], stdout=log, stderr=log))
    if any([process.wait() for process in running]):
        raise SystemExit(f"Blender не справился, подробности в {WORK}/blender-*.log")


def families():
    """Ряд материала: цвет, его тени, более светлые тона и те, что темнеют в те же тени."""
    pairs = (WORK / "shades.txt").read_text(encoding="utf8")
    darker = dict(zip(pairs[::2], pairs[1::2]))
    # В эти тёмные цвета уходит всё подряд: через них ряды слились бы в один.
    sinks = "zBKq"

    def lighter(symbols):
        return {light for light, dark in darker.items() if dark in symbols and dark not in sinks}

    rows = {}
    for symbol in darker:
        down = [symbol]
        for _ in range(3):
            if down[-1] in sinks:
                break
            down.append(darker[down[-1]])
        up = lighter({symbol})
        rows[symbol] = set(down) | up | lighter(up) | lighter(set(down[1:3]))
    return rows


def painted(rgb, dots, symbols, rows):
    """Ближайшие цвета палитры. Ряд материала, который стоит здесь по файлу RON, впереди прочих:
    иначе одна гладкая крыша пошла бы пятнами соседних оттенков."""
    colors = palette(symbols)
    lab = oklab(rgb)
    lab[:, 0] += (lab[:, 0] - np.median(lab[:, 0])) * (CONTRAST - 1)
    weight = np.array([1, HUE, HUE])
    away = (((lab[:, None] - oklab(colors)[None]) * weight) ** 2).sum(2)
    own = {dot: np.array([symbol in rows.get(dot, ()) for symbol in symbols]) for dot in set(dots)}
    away[np.array([own[dot] for dot in dots])] *= OWN
    return colors[away.argmin(1)]


def convert(name, size, symbols, rows):
    width, height = size
    with Image.open(RAW / f"{name}.png") as raw:
        frame = raw.convert("RGBa").resize(size, Image.Resampling.BOX).convert("RGBA")
    text = (WORK / f"dots/{name}.txt").read_text(encoding="utf8")
    dots = np.array(list(text)).reshape(height, width)
    solid = np.asarray(frame.getchannel("A")) >= 128
    # Тонкие прутья и подлокотники в модели свои, поэтому полного совпадения не ждём. Лишнее за силуэтом игра не покажет, а выбор цветов оно сбило бы.
    mask = solid & (dots != EMPTY)
    if mask.sum() * 10 < (dots != EMPTY).sum() * 7:
        raise ValueError(f"{name}: модель не совпала с файлом RON")
    # Под прозрачным лежит чёрное: без среднего цвета резкость осветлила бы края.
    rgb = np.asarray(frame.convert("RGB")).copy()
    rgb[~solid] = rgb[solid].mean(0)
    rgb = np.asarray(Image.fromarray(rgb).filter(ImageFilter.UnsharpMask(1, 70, 2)))
    out = np.zeros((height, width, 4), np.uint8)
    out[mask, :3] = painted(rgb[mask], dots[mask], symbols, rows)
    out[mask, 3] = 255
    Image.fromarray(out).save(OUTPUT / f"{name}.png", optimize=True)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8")
    sys.stderr.reconfigure(encoding="utf8")
    if len(sys.argv) > 1:
        render(*sys.argv[1:])
    OUTPUT.mkdir(parents=True, exist_ok=True)
    jobs = list(read())
    rows = families()
    for job in jobs:
        convert(*job, rows)
    print(f"Картинок: {len(jobs)}")
